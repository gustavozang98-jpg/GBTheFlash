using System;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using System.Windows.Forms;
using System.Drawing;
using System.ComponentModel;
using System.Diagnostics;
using Microsoft.Win32;

internal static class Program {
    [STAThread] static void Main() {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new Installer());
    }
}

internal sealed partial class Installer : Form {
    static readonly byte[] Magic = Encoding.ASCII.GetBytes("GBTFSETUP0000001");
    readonly TextBox folder = new TextBox();
    readonly FlashButton browse = new FlashButton(), install = new FlashButton();
    readonly Label status = new Label();
    readonly SpeedTrack progress = new SpeedTrack();
    readonly BackgroundWorker worker = new BackgroundWorker();
    bool busy;
    bool installWebView;
    string selected;

    public Installer() {
        BuildUi();
        browse.Click += delegate { BrowseForGame(); };
        install.Click += delegate {
            try {
                selected = Path.GetFullPath(folder.Text.Trim().Trim('"'));
                if (!File.Exists(Path.Combine(selected, "game_scarlett_master.exe"))) {
                    MessageBox.Show(this, "A pasta precisa conter game_scarlett_master.exe."); return;
                }
                var dest = Path.Combine(selected, "GBTheFlash");
                if (Directory.Exists(dest) || File.Exists(dest)) {
                    MessageBox.Show(this, "A pasta GBTheFlash já existe. Escolha outra pasta ou mova a instalação existente antes de continuar."); return;
                }
                installWebView = !WebViewInstalled();
                string prompt = "Instalar em " + dest + "?";
                if (installWebView) prompt += "\n\nO Microsoft WebView2 Runtime também será instalado offline para abrir o launcher.";
                if (MessageBox.Show(this, prompt, "GBTheFlash", MessageBoxButtons.OKCancel, MessageBoxIcon.Information) != DialogResult.OK) return;
                busy = true; browse.Enabled = install.Enabled = folder.Enabled = false;
                status.Text = "Verificando o instalador…"; progress.Value = 0; progress.Racing = true;
                worker.RunWorkerAsync(selected);
            } catch (Exception e) { MessageBox.Show(this, e.Message); }
        };
        worker.DoWork += delegate(object sender, DoWorkEventArgs e) { Extract((string)e.Argument); };
        worker.RunWorkerCompleted += delegate(object sender, RunWorkerCompletedEventArgs e) {
            busy = false; browse.Enabled = install.Enabled = folder.Enabled = true;
            progress.Racing = false; progress.Invalidate();
            if (e.Error != null) { progress.Value = 0; status.Text = "A instalação não foi concluída."; MessageBox.Show(this, e.Error.Message, "GBTheFlash"); }
            else { progress.Value = 100; status.Text = "Instalação concluída. Abra GBTheFlash.exe na pasta instalada."; MessageBox.Show(this, status.Text, "GBTheFlash"); }
        };
        FormClosing += delegate(object s, FormClosingEventArgs e) { if (busy) e.Cancel = true; };
    }

    static bool WebViewInstalled() {
        const string key = @"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
        foreach (var hive in new[] { RegistryHive.LocalMachine, RegistryHive.CurrentUser }) {
            try {
                using (var root = RegistryKey.OpenBaseKey(hive, RegistryView.Registry32))
                using (var client = root.OpenSubKey(key)) {
                    Version version;
                    if (client != null && Version.TryParse(client.GetValue("pv") as string, out version) && version > new Version(0, 0, 0, 0)) return true;
                }
            } catch (System.Security.SecurityException) {} catch (UnauthorizedAccessException) {}
        }
        return false;
    }

    static bool Equal(byte[] a, byte[] b) {
        if (a.Length != b.Length) return false;
        int x = 0; for (int i = 0; i < a.Length; i++) x |= a[i] ^ b[i]; return x == 0;
    }
    sealed class Slice : Stream {
        readonly Stream source; readonly long start, length; long position;
        public Slice(Stream source, long length) { this.source = source; this.start = source.Position; this.length = length; }
        public override int Read(byte[] b, int o, int n) {
            source.Position = start + position;
            int r = source.Read(b, o, (int)Math.Min(n, length - position)); position += r; return r;
        }
        public override bool CanRead { get { return true; } }
        public override bool CanSeek { get { return true; } }
        public override bool CanWrite { get { return false; } }
        public override long Length { get { return length; } }
        public override long Position { get { return position; } set { if (value < 0 || value > length) throw new IOException("Posição inválida."); position = value; } }
        public override void Flush() {}
        public override long Seek(long o, SeekOrigin s) {
            Position = s == SeekOrigin.Begin ? o : s == SeekOrigin.Current ? position + o : length + o; return position;
        }
        public override void SetLength(long n) { throw new NotSupportedException(); }
        public override void Write(byte[] b, int o, int n) { throw new NotSupportedException(); }
    }
    void Extract(string parent) {
        string dest = Path.GetFullPath(Path.Combine(parent, "GBTheFlash"));
        string temp = Path.GetFullPath(Path.Combine(parent, ".gbtheflash-install-" + Guid.NewGuid().ToString("N")));
        string prefix = Path.GetFullPath(parent).TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
        if (!temp.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) || Directory.Exists(dest) || File.Exists(dest)) throw new IOException("Destino indisponível.");
        bool created = false;
        try {
            using (var exe = File.OpenRead(Application.ExecutablePath)) {
                int trailer = 16 + 8 + 32;
                if (exe.Length < trailer) throw new InvalidDataException("Instalador incompleto.");
                exe.Position = exe.Length - trailer;
                var reader = new BinaryReader(exe);
                if (!Equal(reader.ReadBytes(16), Magic)) throw new InvalidDataException("Assinatura do pacote ausente.");
                long size = reader.ReadInt64(); byte[] expected = reader.ReadBytes(32);
                if (size <= 0 || size > exe.Length - trailer) throw new InvalidDataException("Tamanho inválido.");
                long start = exe.Length - trailer - size;
                exe.Position = start;
                using (var sha = SHA256.Create()) {
                    if (!Equal(sha.ComputeHash(new Slice(exe, size)), expected)) throw new InvalidDataException("O pacote está corrompido.");
                }
                worker.ReportProgress(10, "Pacote verificado. Preparando a extração…");
                exe.Position = start;
                Directory.CreateDirectory(temp); created = true;
                string root = temp.TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
                using (var zip = new ZipArchive(new Slice(exe, size), ZipArchiveMode.Read)) {
                    long total = 0, done = 0;
                    foreach (var item in zip.Entries) total += item.Length;
                    int lastPercent = 10;
                    foreach (var entry in zip.Entries) {
                        string name = entry.FullName.Replace('/', Path.DirectorySeparatorChar);
                        string path = Path.GetFullPath(Path.Combine(temp, name));
                        if (!path.StartsWith(root, StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException("Caminho inválido no pacote.");
                        if ((entry.ExternalAttributes >> 16 & 0xF000) == 0xA000) throw new InvalidDataException("Links não são permitidos.");
                        if (entry.FullName.EndsWith("/")) { Directory.CreateDirectory(path); continue; }
                        Directory.CreateDirectory(Path.GetDirectoryName(path));
                        using (var input = entry.Open()) using (var output = new FileStream(path, FileMode.CreateNew, FileAccess.Write, FileShare.None)) {
                            byte[] buffer = new byte[131072]; int count;
                            while ((count = input.Read(buffer, 0, buffer.Length)) > 0) {
                                output.Write(buffer, 0, count); done += count;
                                int percent = 10 + (int)(88.0 * done / Math.Max(1L, total));
                                if (percent > lastPercent) {
                                    lastPercent = percent;
                                    worker.ReportProgress(percent, "Extraindo arquivos… " + percent + "%");
                                }
                            }
                        }
                    }
                }
            }
            if (!File.Exists(Path.Combine(temp, "GBTheFlash.exe")) || !File.Exists(Path.Combine(temp, "bin", "gbtheflash-runtime.exe"))) throw new InvalidDataException("Pacote incompleto.");
            if (!WebViewInstalled()) {
                if (!installWebView) throw new IOException("O WebView2 deixou de estar disponível. Execute a instalação novamente.");
                string prerequisite = Path.Combine(temp, "prerequisitos", "MicrosoftEdgeWebView2RuntimeInstallerX64.exe");
                if (!File.Exists(prerequisite)) throw new FileNotFoundException("O pacote offline do WebView2 está ausente.");
                worker.ReportProgress(99, "Instalando o WebView2 offline…");
                var start = new ProcessStartInfo(prerequisite, "/silent /install");
                start.UseShellExecute = true;
                using (var process = Process.Start(start)) {
                    if (process == null) throw new IOException("Não foi possível iniciar a instalação do WebView2.");
                    process.WaitForExit();
                    if (process.ExitCode != 0) throw new IOException("O instalador do WebView2 retornou o código " + process.ExitCode + ".");
                }
                if (!WebViewInstalled()) throw new IOException("O WebView2 ainda não foi detectado. Reinicie o Windows se solicitado e tente novamente.");
            }
            File.WriteAllText(Path.Combine(temp, "caminho-gta.txt"), Path.Combine(parent, "game_scarlett_master.exe") + Environment.NewLine, new UTF8Encoding(false));
            Directory.Move(temp, dest); created = false;
        } finally {
            if (created && Directory.Exists(temp) && temp.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) && Path.GetFileName(temp).StartsWith(".gbtheflash-install-", StringComparison.Ordinal)) {
                try { Directory.Delete(temp, true); } catch {}
            }
        }
    }
}
