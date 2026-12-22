using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Forms;

internal static class FlashSkin {
    internal static readonly Color Background = Color.FromArgb(14, 9, 11);
    internal static readonly Color Panel = Color.FromArgb(31, 19, 24);
    internal static readonly Color Border = Color.FromArgb(83, 43, 52);
    internal static readonly Color Muted = Color.FromArgb(192, 167, 168);
    internal static readonly Color Gold = Color.FromArgb(255, 193, 87);
    internal static readonly Color Red = Color.FromArgb(232, 20, 46);
    static readonly Image Mark = LoadMark();
    static readonly Bitmap GoldHighlight = MakeGold();
    static readonly Image Speedster = LoadArtwork();
    static Image LoadArtwork() {
        using (var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("GBTheFlash.Speedster.png")) {
            if (stream==null) throw new InvalidOperationException("Arte do launcher ausente.");
            using (var image=Image.FromStream(stream)) {
                var bitmap=new Bitmap(image.Width,image.Height,PixelFormat.Format32bppArgb);
                using (var g=Graphics.FromImage(bitmap)) g.DrawImage(image,0,0,image.Width,image.Height);
                var data=bitmap.LockBits(new Rectangle(0,0,bitmap.Width,bitmap.Height),ImageLockMode.ReadWrite,PixelFormat.Format32bppArgb);
                try {
                    int length=data.Stride*bitmap.Height;
                    var pixels=new byte[length]; Marshal.Copy(data.Scan0,pixels,0,length);
                    for (int y=0;y<bitmap.Height;y++) for (int x=0;x<bitmap.Width;x++) {
                        float t=Math.Min(1f,x/(bitmap.Width*0.30f)); t=t*t*(3-2*t);
                        pixels[y*data.Stride+x*4+3]=(byte)(255*t);
                    }
                    Marshal.Copy(pixels,0,data.Scan0,length);
                } finally { bitmap.UnlockBits(data); }
                return bitmap;
            }
        }
    }
    static Bitmap MakeGold() {
        var source=new Bitmap(Mark);
        var result=new Bitmap(source.Width,source.Height,PixelFormat.Format32bppArgb);
        for (int y=0;y<source.Height;y++) for (int x=0;x<source.Width;x++) {
            var c=source.GetPixel(x,y);
            int strength=Math.Max(0,Math.Min(255,(c.G-c.B)*3));
            result.SetPixel(x,y,Color.FromArgb(c.A*strength/255,255,244,190));
        }
        source.Dispose(); return result;
    }
    internal static void DrawArtwork(Graphics g, RectangleF area) {
        var saved=g.Save(); g.SetClip(area,CombineMode.Intersect);
        float h=Math.Min(area.Height,area.Width*Speedster.Height/Speedster.Width);
        float w=h*Speedster.Width/Speedster.Height;
        g.InterpolationMode=InterpolationMode.HighQualityBicubic;
        g.DrawImage(Speedster,new RectangleF(area.Right-w,area.Y+(area.Height-h)/2,w,h));
        g.Restore(saved);
    }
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
            int tick=Environment.TickCount & Int32.MaxValue;
            float progress=(tick%4800)/1250f;
            if (progress<1f) {
                float center=-110+progress*1020;
                for (int i=0;i<12;i++) {
                    float left=center-58+i*10;
                    float opacity=(float)Math.Sin((i+0.5)*Math.PI/12)*0.85f;
                    var band=g.Save();
                    using (var shape=new GraphicsPath()) {
                        shape.AddPolygon(new PointF[] {new PointF(left+32,0),new PointF(left+42,0),
                            new PointF(left+10,160),new PointF(left,160)});
                        g.SetClip(shape,CombineMode.Intersect);
                    }
                    using (var attributes=new ImageAttributes()) {
                        var matrix=new ColorMatrix(); matrix.Matrix33=opacity;
                        attributes.SetColorMatrix(matrix);
                        g.DrawImage(GoldHighlight,new Rectangle(-260,0,1050,160),0,0,1050,160,GraphicsUnit.Pixel,attributes);
                    }
                    g.Restore(band);
                }
            }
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
    readonly Timer animation=new Timer();
    public FlashBanner() {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
        animation.Interval=70; animation.Tick += delegate { if (Visible) Invalidate(); }; animation.Start();
    }
    protected override void Dispose(bool disposing) { if (disposing) animation.Dispose(); base.Dispose(disposing); }
    protected override void OnPaint(PaintEventArgs e) {
        var g=e.Graphics; g.SmoothingMode=SmoothingMode.AntiAlias;
        g.Clear(FlashSkin.Background);
        var r=new RectangleF(1,1,Width-3,Height-3);
        using (var p=FlashSkin.Round(r,13))
        using (var b=new LinearGradientBrush(r,Color.FromArgb(76,13,29),Color.FromArgb(25,14,19),12f))
        using (var pen=new Pen(FlashSkin.Border,1)) {
            g.FillPath(b,p); g.DrawPath(pen,p);
            var saved=g.Save(); g.SetClip(p);
            g.ScaleTransform(Width/692f,Height/190f);
            FlashSkin.DrawArtwork(g,new RectangleF(300,1,390,186));
            FlashSkin.DrawMark(g,new RectangleF(18,35,310,70));
            using (var f=new Font("Segoe UI",9,FontStyle.Bold))
            using (var textBrush=new SolidBrush(FlashSkin.Muted))
                g.DrawString("INSTALAÇÃO  /  WINDOWS",f,textBrush,new PointF(27,122));
            g.Restore(saved);
        }
    }
}

internal sealed class SpeedTrack : Control {
    readonly Timer timer = new Timer();
    float phase;
    int value;
    public int Value { get { return value; } set { this.value=Math.Max(0,Math.Min(100,value)); Invalidate(); } }
    public bool Racing = true;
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
    static void Shape(Graphics g, Color fill, Color edge, params PointF[] points) {
        using (var b=new SolidBrush(fill))
        using (var p=new Pen(edge,1.5f)) {
            p.LineJoin=LineJoin.Round; g.FillPolygon(b,points); g.DrawPolygon(p,points);
        }
    }
    static void Boot(Graphics g, PointF ankle, Color red) {
        Shape(g,red,Color.FromArgb(95,4,26),P(ankle.X-4,ankle.Y-5),P(ankle.X+4,ankle.Y-4),
            P(ankle.X+12,ankle.Y+1),P(ankle.X+11,ankle.Y+4),P(ankle.X-5,ankle.Y+4));
        Stroke(g,P(ankle.X-4,ankle.Y+4),P(ankle.X+10,ankle.Y+4),2,FlashSkin.Gold);
    }
    void Runner(Graphics g,float x,float y) {
        var saved=g.Save(); g.TranslateTransform(x,y); g.ScaleTransform(1.15f,1.15f);
        float s=(float)Math.Sin(phase), c=(float)Math.Cos(phase);
        var dark=Color.FromArgb(157,9,35); var suit=Color.FromArgb(244,32,55);
        var edge=Color.FromArgb(91,4,25); var bright=Color.FromArgb(255,71,73);
        PointF hip=P(34,44), shoulder=P(48,25);
        PointF knee2=P(35-19*s,56+3*c), ankle2=P(27-25*s,72+5*c);
        PointF elbow2=P(35-12*s,36), hand2=P(24-10*s,27);
        Limb(g,hip,knee2,10,dark); Limb(g,knee2,ankle2,8,dark); Boot(g,ankle2,dark);
        Limb(g,shoulder,elbow2,8,dark); Limb(g,elbow2,hand2,6,dark);
        PointF knee1=P(35+19*s,56-3*c), ankle1=P(27+25*s,72-5*c);
        Limb(g,hip,knee1,11,suit); Limb(g,knee1,ankle1,8,suit); Boot(g,ankle1,suit);
        Shape(g,suit,edge,P(28,42),P(36,32),P(43,22),P(53,20),P(57,26),P(49,33),P(42,46),P(34,49));
        Shape(g,bright,suit,P(43,24),P(51,22),P(48,28),P(36,39));
        Shape(g,FlashSkin.Gold,edge,P(29,41),P(43,43),P(41,47),P(30,46));
        PointF elbow1=P(54+11*s,36), hand1=P(65+9*s,27);
        Limb(g,shoulder,elbow1,8,suit); Limb(g,elbow1,hand1,6,suit);
        using (var b=new SolidBrush(suit)) g.FillEllipse(b,hand1.X-3,hand1.Y-3,7,7);
        Shape(g,suit,edge,P(43,8),P(48,3),P(56,2),P(62,6),P(64,13),P(60,19),P(52,22),P(46,17));
        Shape(g,Color.FromArgb(255,192,132),edge,P(56,11),P(64,11),P(62,17),P(57,20),P(53,17));
        Stroke(g,P(56,10),P(61,10),1.5f,Color.FromArgb(64,4,24));
        Shape(g,FlashSkin.Gold,edge,P(46,10),P(39,6),P(42,13),P(47,15));
        FlashSkin.Bolt(g,36,5,0.24f,FlashSkin.Gold);
        using (var b=new SolidBrush(Color.White)) g.FillEllipse(b,45,26,9,9);
        FlashSkin.Bolt(g,47,27,0.11f,FlashSkin.Red);
        g.Restore(saved);
    }
    protected override void OnPaint(PaintEventArgs e) {
        var g=e.Graphics; g.SmoothingMode=SmoothingMode.AntiAlias; g.Clear(FlashSkin.Background);
        var r=new RectangleF(1,1,Width-3,Height-3);
        using (var p=FlashSkin.Round(r,11))
        using (var b=new SolidBrush(FlashSkin.Panel))
        using (var pen=new Pen(FlashSkin.Border)) { g.FillPath(b,p); g.DrawPath(pen,p); }
        float left=20, right=Width-22, y=Height-18;
        float marker=left+90+(right-left-155)*value/100f;
        using (var pen=new Pen(Color.FromArgb(84,40,52),4)) {
            pen.StartCap=pen.EndCap=LineCap.Round; g.DrawLine(pen,left,y,right,y);
        }
        if (value>0) using (var pen=new Pen(FlashSkin.Red,4)) {
            pen.StartCap=pen.EndCap=LineCap.Round; g.DrawLine(pen,left,y,value==100 ? right : marker+12,y);
        }
        var saved=g.Save(); g.SetClip(new RectangleF(8,4,Width-16,Height-8));
        if (Racing || value>0) {
            float flicker=(float)Math.Sin(phase)*3;
            var bolt=new PointF[] {P(marker-98-flicker,y-29),P(marker-68,y-29),P(marker-76,y-41),
                P(marker-49,y-41),P(marker-57,y-53),P(marker-24,y-53)};
            using (var glow=new Pen(Color.FromArgb(75,255,20,48),7))
            using (var pen=new Pen(Color.FromArgb(255,61,75),2.7f)) {
                g.DrawLines(glow,bolt); g.DrawLines(pen,bolt);
                g.DrawLine(pen,marker-76,y-15,marker-43,y-15);
            }
        }
        Runner(g,marker-35,y-92);
        g.Restore(saved);
    }
}
