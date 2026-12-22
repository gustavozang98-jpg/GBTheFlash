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
    static readonly Image RunCycle = LoadRunCycle();
    static Image LoadRunCycle() {
        using (var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("GBTheFlash.RunCycle.png")) {
            if (stream==null) throw new InvalidOperationException("Animação do velocista ausente.");
            using (var image=Image.FromStream(stream)) return new Bitmap(image);
        }
    }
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
    internal static void DrawRunner(Graphics g, RectangleF area, int frame, float brightness, float opacity) {
        int w=RunCycle.Width/2, h=RunCycle.Height/2;
        var source=new Rectangle((frame%2)*w,(frame/2)*h,w,h);
        using (var attributes=new ImageAttributes()) {
            var matrix=new ColorMatrix();
            matrix.Matrix40=matrix.Matrix41=matrix.Matrix42=brightness;
            matrix.Matrix33=Math.Max(0f,Math.Min(1f,opacity));
            attributes.SetColorMatrix(matrix);
            g.InterpolationMode=InterpolationMode.HighQualityBicubic;
            g.DrawImage(RunCycle,Rectangle.Round(area),source.X,source.Y,source.Width,source.Height,GraphicsUnit.Pixel,attributes);
        }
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
    readonly System.Diagnostics.Stopwatch clock=System.Diagnostics.Stopwatch.StartNew();
    System.Diagnostics.Stopwatch ending;
    Action completed;
    float displayed;
    int value;
    bool finished;
    public int Value { get { return value; } set { this.value=Math.Max(0,Math.Min(100,value)); Invalidate(); } }
    public bool Racing;
    public SpeedTrack() {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
        timer.Interval=30;
        timer.Tick += delegate {
            if (Racing) {
                displayed += (value-displayed)*0.22f;
                Invalidate();
            }
            if (ending!=null) {
                Invalidate();
                if (ending.ElapsedMilliseconds>=1050) {
                    ending=null; finished=true;
                    var callback=completed; completed=null;
                    Invalidate(); if (callback!=null) callback();
                }
            }
        };
        timer.Start();
    }
    internal void Complete(Action callback) {
        Racing=false; value=100; displayed=100; finished=false;
        completed=callback; ending=System.Diagnostics.Stopwatch.StartNew(); Invalidate();
    }
    internal void ResetTrack() {
        Racing=false; value=0; displayed=0; finished=false; ending=null; completed=null; Invalidate();
    }
    protected override void Dispose(bool disposing) { if (disposing) timer.Dispose(); base.Dispose(disposing); }
    static PointF P(float x,float y) { return new PointF(x,y); }
    static float Ease(float t) { t=Math.Max(0,Math.Min(1,t)); return t*t*(3-2*t); }
    void Trail(Graphics g,float x,float y,float strength,float phase) {
        if (strength<=0) return;
        int alpha=(int)(255*Math.Min(1,strength));
        float wave=(float)Math.Sin(phase*1.7f)*5;
        var a=P(x-145,y-32+wave); var b=P(x-100,y-46);
        var c=P(x-80,y-20-wave); var d=P(x-20,y-58);
        using (var glow=new Pen(Color.FromArgb(alpha/4,255,27,48),10))
        using (var red=new Pen(Color.FromArgb(alpha,255,49,65),2.7f))
        using (var core=new Pen(Color.FromArgb(alpha,255,201,105),1.15f)) {
            g.DrawBezier(glow,a,b,c,d); g.DrawBezier(red,a,b,c,d);
            g.DrawBezier(core,P(x-115,y-16),P(x-85,y-27+wave),P(x-60,y-17),P(x-24,y-35));
            var fork=new PointF[] {P(x-76,y-40),P(x-91,y-52-wave),P(x-104,y-51),P(x-120,y-65+wave)};
            g.DrawLines(red,fork);
        }
        for (int i=0;i<9;i++) {
            float t=(i*0.117f+phase*0.13f)%1;
            float sx=x-26-t*110, sy=y-22-t*28+(float)Math.Sin(i*8.3+phase)*12;
            float size=1+2*(1-t);
            using (var bsh=new SolidBrush(Color.FromArgb((int)(alpha*(1-t)*0.9f),255,184,90)))
                g.FillEllipse(bsh,sx,sy,size,size);
        }
    }
    static void Flare(Graphics g,float x,float y,float amount) {
        if (amount<=0.01f) return;
        float radius=12+42*amount;
        using (var path=new GraphicsPath()) {
            path.AddEllipse(x-radius,y-radius,radius*2,radius*2);
            using (var brush=new PathGradientBrush(path)) {
                brush.CenterColor=Color.FromArgb((int)(235*amount),255,246,210);
                brush.SurroundColors=new Color[] {Color.FromArgb(0,255,48,40)};
                g.FillPath(brush,path);
            }
        }
        using (var pen=new Pen(Color.FromArgb((int)(180*amount),255,214,145),1.4f)) {
            g.DrawLine(pen,x-30*amount,y,x+30*amount,y);
            g.DrawLine(pen,x,y-20*amount,x,y+20*amount);
            var state=g.Save(); g.TranslateTransform(x,y); g.RotateTransform(-22);
            g.DrawEllipse(pen,-14-18*amount,-5-13*amount,28+36*amount,10+26*amount);
            using (var ring=new Pen(Color.FromArgb((int)(105*amount),255,65,52),2))
                g.DrawEllipse(ring,-20-23*amount,-8-16*amount,40+46*amount,16+32*amount);
            g.Restore(state);
        }
    }
    void Success(Graphics g,float opacity) {
        int a=(int)(255*Ease(opacity));
        using (var pen=new Pen(Color.FromArgb(a,255,193,87),2.4f)) {
            pen.StartCap=pen.EndCap=LineCap.Round;
            float x=Width/2f-91, y=Height/2f;
            g.DrawEllipse(pen,x-12,y-12,24,24);
            g.DrawLines(pen,new PointF[] {P(x-6,y),P(x-1,y+5),P(x+7,y-5)});
        }
        using (var font=new Font("Segoe UI",13,FontStyle.Bold))
        using (var brush=new SolidBrush(Color.FromArgb(a,255,244,225)))
            g.DrawString("GBTheFlash instalado",font,brush,Width/2f-69,Height/2f-13);
    }
    protected override void OnPaint(PaintEventArgs e) {
        var g=e.Graphics; g.SmoothingMode=SmoothingMode.AntiAlias; g.Clear(FlashSkin.Background);
        var r=new RectangleF(1,1,Width-3,Height-3);
        using (var p=FlashSkin.Round(r,11))
        using (var b=new SolidBrush(FlashSkin.Panel))
        using (var pen=new Pen(FlashSkin.Border)) { g.FillPath(b,p); g.DrawPath(pen,p); }
        float left=20, right=Width-22, y=Height-18;
        float marker=left+62+(right-left-124)*displayed/100f;
        using (var pen=new Pen(Color.FromArgb(84,40,52),4)) {
            pen.StartCap=pen.EndCap=LineCap.Round; g.DrawLine(pen,left,y,right,y);
        }
        if (value>0) using (var pen=new Pen(FlashSkin.Red,4)) {
            pen.StartCap=pen.EndCap=LineCap.Round; g.DrawLine(pen,left,y,value==100 ? right : marker,y);
        }
        var saved=g.Save(); g.SetClip(new RectangleF(8,4,Width-16,Height-8));
        float phase=(float)(clock.ElapsedMilliseconds%100000)/1000f;
        if (finished) Success(g,1);
        else {
            float t=ending==null ? 0 : Math.Min(1,ending.ElapsedMilliseconds/1050f);
            float dash=Ease(t/0.38f), vanish=Ease((t-0.20f)/0.27f);
            float scale=1-vanish;
            float x=marker+(right-marker)*dash;
            float flare=t==0 ? 0 : Math.Max(0,1-Math.Abs(t-0.37f)/0.18f);
            float trail=(Racing || ending!=null) ? (1-Ease((t-0.38f)/0.25f)) : 0;
            Trail(g,x,y,trail,phase*(1+dash*3));
            if (scale>0.01f) {
                float sw=132*scale, sh=99*scale;
                int frame=(Racing || ending!=null) ? (int)(clock.ElapsedMilliseconds/85)%4 : 0;
                float bob=Racing ? (float)Math.Sin(phase*32)*1.5f : 0;
                if (Racing || ending!=null) {
                    FlashSkin.DrawRunner(g,new RectangleF(x-sw*0.5f-32*scale,y-sh+4+bob,sw,sh),frame,0,0.06f*scale);
                    FlashSkin.DrawRunner(g,new RectangleF(x-sw*0.5f-15*scale,y-sh+4+bob,sw,sh),frame,0,0.13f*scale);
                }
                FlashSkin.DrawRunner(g,new RectangleF(x-sw*0.5f,y-sh+4+bob,sw,sh),
                    frame,flare*0.38f,1-vanish*0.35f);
            }
            Flare(g,x,y-46,flare);
            if (t>0.55f) Success(g,(t-0.55f)/0.30f);
        }
        g.Restore(saved);
    }
}
