using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Reflection;
using System.Windows.Forms;

internal static class FlashSkin {
    internal static readonly Color Background = Color.FromArgb(14, 9, 11);
    internal static readonly Color Panel = Color.FromArgb(31, 19, 24);
    internal static readonly Color Border = Color.FromArgb(83, 43, 52);
    internal static readonly Color Muted = Color.FromArgb(192, 167, 168);
    internal static readonly Color Gold = Color.FromArgb(255, 193, 87);
    internal static readonly Color Red = Color.FromArgb(232, 20, 46);
    static readonly Image Mark = LoadMark();
    static Image LoadMark() {
        using (var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("GBTheFlash.Mark.png")) {
            if (stream==null) throw new InvalidOperationException("Marca visual ausente.");
            using (var image=Image.FromStream(stream)) return new Bitmap(image);
        }
    }
    internal static void DrawMark(Graphics g, RectangleF area) {
        float scale=Math.Min(area.Width/790f,area.Height/160f);
        float x=area.X+(area.Width-790*scale)/2, y=area.Y+(area.Height-160*scale)/2;
        var state=g.Save(); g.TranslateTransform(x,y); g.ScaleTransform(scale,scale);
        using (var clip=new GraphicsPath()) {
            clip.AddPolygon(new PointF[] {new PointF(30,0),new PointF(790,0),new PointF(790,160),
                new PointF(8,160),new PointF(8,135),new PointF(6,120),new PointF(9,100),
                new PointF(13,80),new PointF(17,65),new PointF(21,50),new PointF(25,35)});
            g.SetClip(clip,CombineMode.Intersect);
            g.InterpolationMode=InterpolationMode.HighQualityBicubic;
            g.DrawImage(Mark,new RectangleF(-260,0,1050,160));
        }
        g.Restore(state);
    }
    internal static GraphicsPath Round(RectangleF r, float radius) {
        var p = new GraphicsPath();
        float d = Math.Min(radius * 2, Math.Min(r.Width, r.Height));
        if (d <= 0) return p;
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right-d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right-d, r.Bottom-d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom-d, d, d, 90, 90);
        p.CloseFigure(); return p;
    }
    internal static void Bolt(Graphics g, float x, float y, float scale, Color color) {
        var points = new PointF[] { new PointF(20,0), new PointF(2,28), new PointF(15,28),
            new PointF(8,52), new PointF(34,19), new PointF(21,19), new PointF(29,0) };
        var state = g.Save(); g.TranslateTransform(x,y); g.ScaleTransform(scale,scale);
        using (var b = new SolidBrush(color)) g.FillPolygon(b,points);
        g.Restore(state);
    }
}

internal sealed class FlashButton : Button {
    internal bool Primary;
    bool hover;
    public FlashButton() {
        FlatStyle = FlatStyle.Flat; FlatAppearance.BorderSize = 0;
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
        Cursor = Cursors.Hand; Font = new Font("Segoe UI", 10, FontStyle.Bold);
        MouseEnter += delegate { hover = true; Invalidate(); };
        MouseLeave += delegate { hover = false; Invalidate(); };
    }
    protected override void OnPaint(PaintEventArgs e) {
        var g = e.Graphics; g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(FlashSkin.Background);
        var r = new RectangleF(1,1,Width-3,Height-3);
        using (var p = FlashSkin.Round(r,8))
        using (var fill = new LinearGradientBrush(r,
            Primary ? (hover ? Color.FromArgb(255,75,83) : Color.FromArgb(255,52,65)) : Color.FromArgb(50,30,37),
            Primary ? Color.FromArgb(174,0,25) : Color.FromArgb(34,21,26),90f))
        using (var pen = new Pen(Primary ? FlashSkin.Red : FlashSkin.Border,1)) {
            g.FillPath(fill,p); g.DrawPath(pen,p);
        }
        TextRenderer.DrawText(g,Text,Font,ClientRectangle,Enabled ? Color.White : FlashSkin.Muted,
            TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
        if (Focused && ShowFocusCues) {
            var f = Rectangle.Inflate(ClientRectangle,-5,-5);
            ControlPaint.DrawFocusRectangle(g,f,Color.White,Color.Transparent);
        }
    }
}

internal sealed class FlashBanner : Control {
    public FlashBanner() {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
    }
    protected override void OnPaint(PaintEventArgs e) {
        var g=e.Graphics; g.SmoothingMode=SmoothingMode.AntiAlias;
        g.Clear(FlashSkin.Background);
        var r=new RectangleF(1,1,Width-3,Height-3);
        using (var p=FlashSkin.Round(r,13))
        using (var b=new LinearGradientBrush(r,Color.FromArgb(76,13,29),Color.FromArgb(25,14,19),12f))
        using (var pen=new Pen(FlashSkin.Border,1)) {
            g.FillPath(b,p); g.DrawPath(pen,p);
            var saved=g.Save(); g.SetClip(p);
            using (var line=new Pen(Color.FromArgb(80,210,17,48),2)) {
                for (int x=Width-230;x<Width+80;x+=25) g.DrawLine(line,x,Height,x+85,0);
            }
            g.Restore(saved);
        }
        FlashSkin.DrawMark(g,new RectangleF(23,5,390,72));
        using (var f=new Font("Segoe UI",9,FontStyle.Bold))
            TextRenderer.DrawText(g,"INSTALAÇÃO  /  WINDOWS",f,new Point(27,75),FlashSkin.Muted,TextFormatFlags.NoPadding);
    }
}

internal sealed class SpeedTrack : Control {
    readonly Timer timer = new Timer();
    float phase;
    int value;
    public int Value { get { return value; } set { this.value=Math.Max(0,Math.Min(100,value)); Invalidate(); } }
    public bool Racing;
    public SpeedTrack() {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
        timer.Interval=32;
        timer.Tick += delegate { phase=(phase+0.24f)%(float)(Math.PI*2); if (Racing) Invalidate(); };
        timer.Start();
    }
    protected override void Dispose(bool disposing) { if (disposing) timer.Dispose(); base.Dispose(disposing); }
    static void Stroke(Graphics g, PointF a, PointF b, float width, Color color) {
        using (var p=new Pen(color,width)) {
            p.StartCap=LineCap.Round; p.EndCap=LineCap.Round; p.LineJoin=LineJoin.Round; g.DrawLine(p,a,b);
        }
    }
    static void Limb(Graphics g, PointF a, PointF b, float width, Color color) {
        Stroke(g,a,b,width+3,Color.FromArgb(79,5,21)); Stroke(g,a,b,width,color);
    }
    static PointF P(float x,float y) { return new PointF(x,y); }
    void Runner(Graphics g,float x,float y) {
        var saved=g.Save(); g.TranslateTransform(x,y);
        float s=(float)Math.Sin(phase), c=(float)Math.Cos(phase);
        var dark=Color.FromArgb(157,9,35); var suit=Color.FromArgb(244,32,55);
        // Paired arms and legs alternate around the shoulders and hips.
        PointF hip=P(30,39), shoulder=P(39,20);
        PointF knee1=P(30+13*s,52), foot1=P(26+18*s,64-5*c);
        PointF knee2=P(30-13*s,52), foot2=P(26-18*s,64+5*c);
        Limb(g,hip,knee2,8,dark); Limb(g,knee2,foot2,7,dark);
        Limb(g,shoulder,P(27-9*s,30),6,dark);
        Limb(g,P(27-9*s,30),P(34-12*s,23),5,dark);
        Limb(g,hip,knee1,8,suit); Limb(g,knee1,foot1,7,suit);
        Stroke(g,foot1,P(foot1.X+6,foot1.Y),5,FlashSkin.Gold);
        Limb(g,hip,shoulder,16,suit);
        Limb(g,shoulder,P(42+9*s,31),6,suit);
        Limb(g,P(42+9*s,31),P(51+8*s,24),5,suit);
        using (var b=new SolidBrush(suit)) g.FillEllipse(b,32,2,17,19);
        using (var p=new Pen(Color.FromArgb(106,4,25),1.5f)) g.DrawEllipse(p,32,2,17,19);
        using (var b=new SolidBrush(Color.FromArgb(255,192,132))) g.FillEllipse(b,42,12,7,8);
        FlashSkin.Bolt(g,28,5,0.23f,FlashSkin.Gold);
        using (var b=new SolidBrush(Color.White)) g.FillEllipse(b,30,23,8,8);
        FlashSkin.Bolt(g,32,24,0.10f,FlashSkin.Red);
        g.Restore(saved);
    }
    protected override void OnPaint(PaintEventArgs e) {
        var g=e.Graphics; g.SmoothingMode=SmoothingMode.AntiAlias; g.Clear(FlashSkin.Background);
        var r=new RectangleF(1,1,Width-3,Height-3);
        using (var p=FlashSkin.Round(r,11))
        using (var b=new SolidBrush(FlashSkin.Panel))
        using (var pen=new Pen(FlashSkin.Border)) { g.FillPath(b,p); g.DrawPath(pen,p); }
        float left=20, right=Width-22, y=Height-18;
        float marker=left+24+(right-left-48)*value/100f;
        using (var pen=new Pen(Color.FromArgb(84,40,52),4)) {
            pen.StartCap=pen.EndCap=LineCap.Round; g.DrawLine(pen,left,y,right,y);
        }
        if (value>0) using (var pen=new Pen(FlashSkin.Red,4)) {
            pen.StartCap=pen.EndCap=LineCap.Round; g.DrawLine(pen,left,y,marker,y);
        }
        var saved=g.Save(); g.SetClip(new RectangleF(8,4,Width-16,Height-8));
        if (Racing || value>0) {
            using (var pen=new Pen(Color.FromArgb(235,41,65),2.4f)) {
                g.DrawLines(pen,new PointF[] {P(marker-66,y-13),P(marker-46,y-13),P(marker-51,y-22),
                    P(marker-30,y-22),P(marker-37,y-32),P(marker-13,y-32)});
                g.DrawLine(pen,marker-53,y-5,marker-29,y-5);
            }
        }
        Runner(g,marker-23,y-66);
        g.Restore(saved);
    }
}
