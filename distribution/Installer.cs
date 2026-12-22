using System;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using System.Windows.Forms;
using System.Drawing;
using System.ComponentModel;

internal static class Program {
    [STAThread] static void Main() {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new Installer());
    }
}

internal sealed class Installer : Form {
    static readonly byte[] Magic = Encoding.ASCII.GetBytes("GBTFSETUP0000001");
    readonly TextBox folder = new TextBox();
    readonly Button browse = new Button(), install = new Button();
    readonly Label status = new Label();
    readonly ProgressBar progress = new ProgressBar();
    readonly BackgroundWorker worker = new BackgroundWorker();
    bool busy;
    string selected;

    public Installer() {
        Text = "GBTheFlash — Instalação";
        ClientSize = new Size(610, 245);
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false; StartPosition = FormStartPosition.CenterScreen;
        BackColor = Color.FromArgb(27, 15, 21); ForeColor = Color.White;
        var title = new Label { Text = "GBTheFlash  ⚡", Font = new Font("Segoe UI", 22, FontStyle.Bold), ForeColor = Color.FromArgb(255, 184, 68), Location = new Point(22, 14), AutoSize = true };
        var hint = new Label { Text = "Selecione a pasta do GTA que contém game_scarlett_master.exe.", Location = new Point(24, 63), AutoSize = true };
        folder.Location = new Point(25, 94); folder.Size = new Size(465, 25);
        browse.Text = "Procurar"; browse.Location = new Point(500, 92); browse.Size = new Size(85, 29);
        install.Text = "Instalar"; install.Location = new Point(490, 196); install.Size = new Size(95, 32);
        status.Location = new Point(25, 157); status.Size = new Size(560, 32); status.Text = "O port será instalado em uma subpasta chamada GBTheFlash.";
        progress.Location = new Point(25, 130); progress.Size = new Size(560, 17);
        Controls.AddRange(new Control[] { title, hint, folder, browse, install, status, progress });
        browse.Click += delegate {
            using (var dlg = new FolderBrowserDialog()) {
                dlg.Description = "Selecione a pasta do GTA";
                if (dlg.ShowDialog(this) == DialogResult.OK) folder.Text = dlg.SelectedPath;
            }
        };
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
                if (MessageBox.Show(this, "Instalar em " + dest + "?", "GBTheFlash", MessageBoxButtons.OKCancel) != DialogResult.OK) return;
                busy = true; browse.Enabled = install.Enabled = folder.Enabled = false;
                status.Text = "Verificando o instalador…"; progress.Style = ProgressBarStyle.Marquee;
                worker.RunWorkerAsync(selected);
            } catch (Exception e) { MessageBox.Show(this, e.Message); }
        };
        worker.DoWork += delegate(object sender, DoWorkEventArgs e) { Extract((string)e.Argument); };
        worker.RunWorkerCompleted += delegate(object sender, RunWorkerCompletedEventArgs e) {
            busy = false; browse.Enabled = install.Enabled = folder.Enabled = true;
            progress.Style = ProgressBarStyle.Blocks;
            if (e.Error != null) { progress.Value = 0; status.Text = "A instalação não foi concluída."; MessageBox.Show(this, e.Error.Message, "GBTheFlash"); }
            else { progress.Value = 100; status.Text = "Instalação concluída. Abra GBTheFlash.exe na pasta instalada."; MessageBox.Show(this, status.Text, "GBTheFlash"); }
        };
        FormClosing += delegate(object s, FormClosingEventArgs e) { if (busy) e.Cancel = true; };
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
    static void Extract(string parent) {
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
                exe.Position = start;
                Directory.CreateDirectory(temp); created = true;
                string root = temp.TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
                using (var zip = new ZipArchive(new Slice(exe, size), ZipArchiveMode.Read)) {
                    foreach (var entry in zip.Entries) {
                        string name = entry.FullName.Replace('/', Path.DirectorySeparatorChar);
                        string path = Path.GetFullPath(Path.Combine(temp, name));
                        if (!path.StartsWith(root, StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException("Caminho inválido no pacote.");
                        if ((entry.ExternalAttributes >> 16 & 0xF000) == 0xA000) throw new InvalidDataException("Links não são permitidos.");
                        if (entry.FullName.EndsWith("/")) { Directory.CreateDirectory(path); continue; }
                        Directory.CreateDirectory(Path.GetDirectoryName(path));
                        using (var input = entry.Open()) using (var output = new FileStream(path, FileMode.CreateNew, FileAccess.Write, FileShare.None)) input.CopyTo(output);
                    }
                }
            }
            if (!File.Exists(Path.Combine(temp, "GBTheFlash.exe")) || !File.Exists(Path.Combine(temp, "bin", "gbtheflash-runtime.exe"))) throw new InvalidDataException("Pacote incompleto.");
            File.WriteAllText(Path.Combine(temp, "caminho-gta.txt"), Path.Combine(parent, "game_scarlett_master.exe") + Environment.NewLine, new UTF8Encoding(false));
            Directory.Move(temp, dest); created = false;
        } finally {
            if (created && Directory.Exists(temp) && temp.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) && Path.GetFileName(temp).StartsWith(".gbtheflash-install-", StringComparison.Ordinal)) {
                try { Directory.Delete(temp, true); } catch {}
            }
        }
    }
}
