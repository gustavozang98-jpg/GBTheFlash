using System;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using System.Windows.Forms;
using System.Drawing;
using System.ComponentModel;
using System.Diagnostics;
using System.Reflection;
using System.Runtime.InteropServices;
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
    readonly CheckBox desktopShortcut = new CheckBox();
    readonly BackgroundWorker worker = new BackgroundWorker();
    bool busy;
    bool installWebView;
    bool createShortcut, installed;
    string selected;

    public Installer() {
        BuildUi();
        browse.Click += delegate { BrowseForGame(); };
        install.Click += delegate {
            if (installed) { Close(); return; }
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
                createShortcut=desktopShortcut.Checked;
                busy = true; browse.Enabled = install.Enabled = folder.Enabled = false;
                desktopShortcut.Enabled=false;
                status.Text = "Verificando o instalador…"; progress.Value = 0; progress.Racing = true;
                worker.RunWorkerAsync(selected);
            } catch (Exception e) { MessageBox.Show(this, e.Message); }
        };
        worker.DoWork += delegate(object sender, DoWorkEventArgs e) { Extract((string)e.Argument,Application.ExecutablePath); };
        worker.RunWorkerCompleted += delegate(object sender, RunWorkerCompletedEventArgs e) {
            busy = false; browse.Enabled = install.Enabled = folder.Enabled = true;
            if (e.Error != null) {
                progress.ResetTrack(); desktopShortcut.Enabled=true;
                status.Text="A instalação não foi concluída.";
                MessageBox.Show(this,e.Error.Message,"GBTheFlash");
            } else {
                installed=true; busy=true;
                string shortcutError=null;
                if (createShortcut) {
                    try { CreateDesktopShortcut(Path.Combine(selected,"GBTheFlash")); }
                    catch (Exception ex) { shortcutError=ex.Message; }
                }
                browse.Enabled=folder.Enabled=desktopShortcut.Enabled=false;
                install.Enabled=false; status.Text="Finalizando a instalação…";
                progress.Complete(delegate {
                    busy=false;
                    status.Text=shortcutError==null ? "Instalado e verificado. Relatório em logs." : "Instalado. Não foi possível criar o atalho.";
                    install.Text="Fechar"; install.Enabled=true;
                    if (shortcutError!=null) MessageBox.Show(this,shortcutError,"Atalho da área de trabalho");
                });
            }
        };
        FormClosing += delegate(object s, FormClosingEventArgs e) { if (busy) e.Cancel = true; };
    }

    static void CreateDesktopShortcut(string directory) {
        string desktop=Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
        CreateShortcut(directory,desktop);
    }
    static void CreateShortcut(string directory,string desktop) {
        if (String.IsNullOrEmpty(desktop) || !Directory.Exists(desktop)) throw new IOException("Área de trabalho indisponível.");
        string link=Path.Combine(desktop,"GBTheFlash.lnk");
        for (int n=2; File.Exists(link) && n<=100; n++) link=Path.Combine(desktop,"GBTheFlash ("+n+").lnk");
        if (File.Exists(link)) throw new IOException("Não foi possível escolher um nome livre para o atalho.");
        Type shellType=Type.GetTypeFromProgID("WScript.Shell",true);
        object shell=Activator.CreateInstance(shellType), shortcut=null;
        try {
            shortcut=shellType.InvokeMember("CreateShortcut",BindingFlags.InvokeMethod,null,shell,new object[] {link});
            Type t=shortcut.GetType();
            string exe=Path.Combine(directory,"GBTheFlash.exe");
            t.InvokeMember("TargetPath",BindingFlags.SetProperty,null,shortcut,new object[] {exe});
            t.InvokeMember("WorkingDirectory",BindingFlags.SetProperty,null,shortcut,new object[] {directory});
            t.InvokeMember("IconLocation",BindingFlags.SetProperty,null,shortcut,new object[] {Path.Combine(directory,"GBTheFlash.ico")});
            t.InvokeMember("Description",BindingFlags.SetProperty,null,shortcut,new object[] {"Abrir GBTheFlash"});
            t.InvokeMember("Save",BindingFlags.InvokeMethod,null,shortcut,null);
        } finally {
            if (shortcut!=null && Marshal.IsComObject(shortcut)) Marshal.FinalReleaseComObject(shortcut);
            if (Marshal.IsComObject(shell)) Marshal.FinalReleaseComObject(shell);
        }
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
    static void VerifyProfile(string directory,string profile,StringBuilder report) {
        string python=Path.Combine(directory,"bin","python","python.exe");
        string script=Path.Combine(directory,"bin","iniciar.py");
        var info=new ProcessStartInfo(python,"-I -B -X utf8 \""+script+"\" "+profile+" --verificar");
        info.WorkingDirectory=directory; info.UseShellExecute=false; info.CreateNoWindow=true;
        info.RedirectStandardOutput=true; info.RedirectStandardError=true;
        info.StandardOutputEncoding=Encoding.UTF8; info.StandardErrorEncoding=Encoding.UTF8;
        var output=new StringBuilder(); var errors=new StringBuilder();
        using (var process=new Process()) {
            process.StartInfo=info;
            process.OutputDataReceived+=delegate(object sender,DataReceivedEventArgs e) { if (e.Data!=null) lock(output) output.AppendLine(e.Data); };
            process.ErrorDataReceived+=delegate(object sender,DataReceivedEventArgs e) { if (e.Data!=null) lock(errors) errors.AppendLine(e.Data); };
            if (!process.Start()) throw new IOException("Não foi possível iniciar o verificador Python.");
            process.BeginOutputReadLine(); process.BeginErrorReadLine();
            if (!process.WaitForExit(45000)) {
                try { process.Kill(); process.WaitForExit(); } catch (InvalidOperationException) {}
                throw new IOException("A verificação de "+profile+" excedeu 45 segundos.");
            }
            process.WaitForExit();
            report.AppendLine("Perfil "+profile+" | código "+process.ExitCode);
            report.Append(output); report.Append(errors);
            if (process.ExitCode!=0) throw new IOException("A verificação de "+profile+" falhou (código "+process.ExitCode+").");
        }
    }

    static void Preflight(string directory,string parent) {
        var report=new StringBuilder();
        report.AppendLine("GBTheFlash — diagnóstico de instalação");
        report.AppendLine("Data: "+DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss"));
        report.AppendLine("Jogo: "+parent);
        report.AppendLine("Verifica arquivos e preparação dos perfis sem iniciar o jogo.");
        try {
            foreach (string name in new[] {"GBTheFlash.exe", "bindings.ini", @"bin\gbtheflash-runtime.exe", @"bin\runtime.sha256", @"bin\python\python.exe", @"bin\iniciar.py", @"bin\perfil_f10.py", @"bin\sessao_job.py", @"bin\ultrawide\uw-options.ini", @"bin\dlss-nr-compat\nvngx_dlssnr.dll"}) {
                if (!File.Exists(Path.Combine(directory,name))) throw new FileNotFoundException("Arquivo obrigatório ausente: "+name);
            }
            using (var sha=SHA256.Create()) using (var nr=File.OpenRead(Path.Combine(directory,@"bin\dlss-nr-compat\nvngx_dlssnr.dll"))) {
                string hash=BitConverter.ToString(sha.ComputeHash(nr)).Replace("-", "").ToLowerInvariant();
                if (hash!="cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed")
                    throw new IOException("A biblioteca openNR não corresponde à versão aceita pelo runtime.");
            }
            VerifyProfile(directory,"series-x",report);
            VerifyProfile(directory,"series-s",report);
            report.AppendLine("Resultado: aprovado na pré-verificação.");
            report.AppendLine("Para problemas durante o jogo, consulte também os arquivos desta pasta logs.");
            string logs=Path.Combine(directory,"logs"); Directory.CreateDirectory(logs);
            string finalReport=report.ToString().Replace(directory,Path.Combine(parent,"GBTheFlash"));
            File.WriteAllText(Path.Combine(logs,"diagnostico-instalacao.txt"),finalReport,new UTF8Encoding(false));
        } catch (Exception e) {
            report.AppendLine("Resultado: falha."); report.AppendLine(e.Message);
            string path=Path.Combine(parent,"GBTheFlash-diagnostico-"+DateTime.Now.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N").Substring(0,8)+".txt");
            try { File.WriteAllText(path,report.ToString(),new UTF8Encoding(false)); }
            catch (IOException) { throw new IOException("Falha na pré-verificação: "+e.Message,e); }
            catch (UnauthorizedAccessException) { throw new IOException("Falha na pré-verificação: "+e.Message,e); }
            throw new IOException("Falha na pré-verificação: "+e.Message+"\nRelatório: "+path,e);
        }
    }

    void Extract(string parent,string packagePath) {
        string dest = Path.GetFullPath(Path.Combine(parent, "GBTheFlash"));
        string temp = Path.GetFullPath(Path.Combine(parent, ".gbtheflash-install-" + Guid.NewGuid().ToString("N")));
        string prefix = Path.GetFullPath(parent).TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
        if (!temp.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) || Directory.Exists(dest) || File.Exists(dest)) throw new IOException("Destino indisponível.");
        bool created = false;
        try {
            using (var exe = File.OpenRead(packagePath)) {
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
            string runtimeFile=Path.Combine(temp,"bin","gbtheflash-runtime.exe");
            string expectedHash=File.ReadAllText(Path.Combine(temp,"bin","runtime.sha256"),Encoding.ASCII).Trim();
            using (var sha=SHA256.Create()) using (var runtimeStream=File.OpenRead(runtimeFile)) {
                string actualHash=BitConverter.ToString(sha.ComputeHash(runtimeStream)).Replace("-","").ToLowerInvariant();
                if (expectedHash.Length!=64 || !String.Equals(actualHash,expectedHash,StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException("O runtime do pacote não corresponde ao SHA-256 incluído.");
            }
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
            worker.ReportProgress(99, "Verificando os dois perfis…");
            Preflight(temp,parent);
            Directory.Move(temp, dest); created = false;
        } finally {
            if (created && Directory.Exists(temp) && temp.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) && Path.GetFileName(temp).StartsWith(".gbtheflash-install-", StringComparison.Ordinal)) {
                try { Directory.Delete(temp, true); } catch {}
            }
        }
    }
}
