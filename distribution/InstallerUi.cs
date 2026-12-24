using System;
using System.ComponentModel;
using System.Drawing;
using System.IO;
using System.Windows.Forms;
using System.Runtime.InteropServices;

internal sealed partial class Installer : Form {
    [DllImport("dwmapi.dll")]
    static extern int DwmSetWindowAttribute(IntPtr hwnd, int attribute, ref int value, int size);
    static Label Caption(string text, int x, int y, int width, int height, float size, Color color, FontStyle style) {
        return new Label { Text=text, Location=new Point(x,y), Size=new Size(width,height),
            Font=new Font("Segoe UI",size,style), ForeColor=color, BackColor=FlashSkin.Background,
            TextAlign=ContentAlignment.MiddleLeft };
    }
    void BuildUi() {
        Text="GBTheFlash — Instalação";
        try { Icon=System.Drawing.Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch (ArgumentException) {}
        AutoScaleDimensions=new SizeF(96,96); AutoScaleMode=AutoScaleMode.Dpi;
        ClientSize=new Size(740, 632);
        FormBorderStyle=FormBorderStyle.FixedSingle; MaximizeBox=false; StartPosition=FormStartPosition.CenterScreen;
        BackColor=FlashSkin.Background; ForeColor=Color.White;
        Font=new Font("Segoe UI",10);
        var banner=new FlashBanner { Location=new Point(24,20), Size=new Size(692,190) };
        var step=Caption("01   LOCAL DO JOGO",26,224,680,24,10,FlashSkin.Gold,FontStyle.Bold);
        var hint=Caption("Selecione a pasta que contém game_scarlett_master.exe.",26,249,680,25,10,FlashSkin.Muted,FontStyle.Regular);
        folder.Location=new Point(27,282); folder.Size=new Size(554,29);
        folder.BackColor=FlashSkin.Panel; folder.ForeColor=Color.White; folder.BorderStyle=BorderStyle.FixedSingle;
        browse.Text="Procurar"; browse.Location=new Point(594,278); browse.Size=new Size(121,37);
        var second=Caption("02   INSTALAÇÃO",26,330,680,24,10,FlashSkin.Gold,FontStyle.Bold);
        progress.Location=new Point(24,360); progress.Size=new Size(692,120);
        status.Location=new Point(26,486); status.Size=new Size(690,30);
        status.ForeColor=FlashSkin.Muted; status.Text="O GBTheFlash será instalado em uma subpasta própria.";
        desktopShortcut.Text="Criar atalho na área de trabalho";
        desktopShortcut.AutoSize=true; desktopShortcut.Location=new Point(27,531);
        desktopShortcut.ForeColor=Color.White; desktopShortcut.BackColor=FlashSkin.Background;
        desktopShortcut.Checked=false;
        install.Text="Instalar"; install.Primary=true; install.Location=new Point(556,577); install.Size=new Size(160,38);
        Controls.AddRange(new Control[] {banner,step,hint,folder,browse,second,progress,status,desktopShortcut,install});
        Shown += delegate {
            try { int dark=1; DwmSetWindowAttribute(Handle,20,ref dark,sizeof(int)); } catch (DllNotFoundException) {} catch (EntryPointNotFoundException) {}
        };
        worker.WorkerReportsProgress=true;
        worker.ProgressChanged += delegate(object sender, ProgressChangedEventArgs e) {
            progress.Value=e.ProgressPercentage;
            if (e.UserState is string) status.Text=(string)e.UserState;
        };
    }
    void BrowseForGame() {
        using (var dlg=new OpenFileDialog()) {
            dlg.Title="Selecione game_scarlett_master.exe";
            dlg.Filter="Executável do GTA|game_scarlett_master.exe";
            dlg.CheckFileExists=true; dlg.Multiselect=false;
            if (Directory.Exists(folder.Text)) dlg.InitialDirectory=folder.Text;
            if (dlg.ShowDialog(this)==DialogResult.OK) folder.Text=Path.GetDirectoryName(dlg.FileName);
        }
    }
}
