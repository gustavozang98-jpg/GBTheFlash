using System;
using System.Drawing;
using System.Drawing.Drawing2D;

// Original vector artwork for the installer banner, drawn in a 260 x 140 coordinate space.
internal static class FlashHero {
    static PointF P(float x,float y) { return new PointF(x,y); }
    static readonly Color Ink=Color.FromArgb(88,5,25), Gold=Color.FromArgb(255,193,75);
    static void Fill(Graphics g, Color light, Color shade, params PointF[] points) {
        using (var path=new GraphicsPath()) {
            path.AddPolygon(points);
            var bounds=path.GetBounds();
            using (var brush=new LinearGradientBrush(bounds,light,shade,65f))
            using (var pen=new Pen(Ink,1.6f)) {
                pen.LineJoin=LineJoin.Round; g.FillPath(brush,path); g.DrawPath(pen,path);
            }
        }
    }
    static void Line(Graphics g, Color color, float width, params PointF[] points) {
        using (var pen=new Pen(color,width)) {
            pen.LineJoin=LineJoin.Round; pen.StartCap=pen.EndCap=LineCap.Round; g.DrawLines(pen,points);
        }
    }
    static void Electric(Graphics g, params PointF[] points) {
        Line(g,Color.FromArgb(45,255,22,54),9,points);
        Line(g,Color.FromArgb(170,244,22,50),4,points);
        Line(g,Color.FromArgb(255,103,83),1.25f,points);
    }
    internal static void Draw(Graphics g, RectangleF area) {
        var save=g.Save();
        float scale=Math.Min(area.Width/260f,area.Height/140f);
        g.TranslateTransform(area.X+(area.Width-260*scale)/2,area.Y+(area.Height-140*scale)/2);
        g.ScaleTransform(scale,scale);
        g.SetClip(new RectangleF(0,0,260,140),CombineMode.Intersect);
        // Screen-printed dots and diagonal motion lines sit behind the figure.
        for (int y=10;y<135;y+=6) for (int x=13;x<250;x+=6) {
            float strength=(float)Math.Max(0,1-Math.Abs(y-75)/70.0)*Math.Max(0,(x-15)/240f);
            using (var b=new SolidBrush(Color.FromArgb((int)(45*strength),255,54,74)))
                g.FillEllipse(b,x,y,2.1f,2.1f);
        }
        for (int i=0;i<8;i++) {
            float y=26+i*13;
            Line(g,Color.FromArgb(45+i*3,255,43,63),1,P(4+i*5,y+13),P(55+i*6,y-3));
        }
        Electric(g,P(5,91),P(42,83),P(35,77),P(72,70),P(64,62),P(108,52),P(104,46),P(135,42));
        Electric(g,P(19,112),P(58,101),P(52,96),P(87,88),P(83,84),P(112,76));
        Line(g,Color.FromArgb(180,255,165,63),1.2f,P(42,69),P(79,61),P(73,57),P(109,48));
        Color scarlet=Color.FromArgb(255,49,62), red=Color.FromArgb(170,5,34), shadow=Color.FromArgb(91,6,32);
        // Rear leg and boot, with a long extended stride.
        Fill(g,red,shadow,P(120,67),P(135,73),P(120,86),P(99,96),P(90,91),P(103,78));
        Fill(g,red,shadow,P(100,87),P(107,95),P(89,105),P(69,111),P(62,105),P(82,96));
        Fill(g,Gold,Color.FromArgb(190,74,25),P(70,103),P(76,109),P(64,114),P(52,113),P(53,110),P(62,105));
        Line(g,Color.FromArgb(255,95,78),1.8f,P(109,78),P(100,86),P(92,89));
        // Far arm reaching back.
        Fill(g,red,shadow,P(152,38),P(147,48),P(133,57),P(121,52),P(123,45),P(135,46),P(144,37));
        Fill(g,red,shadow,P(123,45),P(120,52),P(108,44),P(107,39),P(112,35),P(119,40));
        Fill(g,scarlet,red,P(110,37),P(114,40),P(111,46),P(104,42),P(103,38),P(106,35));
        // Leading thigh, knee, shin and gold boot.
        Fill(g,scarlet,red,P(123,65),P(138,64),P(155,73),P(164,82),P(158,90),P(147,88),P(130,81),P(118,75));
        Fill(g,scarlet,red,P(154,81),P(164,85),P(157,97),P(143,110),P(134,108),P(139,97),P(147,87));
        Fill(g,Gold,Color.FromArgb(210,83,23),P(139,100),P(150,104),P(145,111),P(159,115),P(157,119),P(133,117),P(130,113));
        Line(g,Color.FromArgb(255,111,82),1.6f,P(136,72),P(149,78),P(154,82));
        // Torso and the bright piping on the fitted suit.
        Fill(g,scarlet,red,P(146,35),P(157,31),P(168,37),P(169,46),P(159,54),P(146,63),P(138,75),P(128,79),P(116,72),P(123,61),P(133,48));
        Fill(g,Color.FromArgb(255,90,79),scarlet,P(144,39),P(155,35),P(161,38),P(149,45),P(138,57),P(132,58));
        Fill(g,Gold,Color.FromArgb(207,90,28),P(118,68),P(132,72),P(141,69),P(137,76),P(130,80),P(116,74));
        Line(g,Color.FromArgb(255,112,91),1.6f,P(132,62),P(139,51),P(147,45));
        // Near shoulder and forearm with an angular glove.
        Fill(g,scarlet,red,P(158,36),P(166,37),P(176,48),P(175,54),P(168,57),P(161,49),P(154,44));
        Fill(g,scarlet,red,P(169,51),P(175,48),P(184,38),P(189,40),P(186,49),P(177,59),P(171,59));
        Fill(g,Gold,Color.FromArgb(200,76,30),P(181,41),P(185,36),P(191,40),P(187,46));
        Fill(g,scarlet,red,P(185,36),P(187,30),P(193,29),P(198,33),P(198,39),P(191,43),P(186,41));
        // Neck, helmet, face plane and lightning ear fin.
        Fill(g,red,shadow,P(158,35),P(166,27),P(175,29),P(174,37),P(168,42));
        Fill(g,scarlet,red,P(164,21),P(169,14),P(179,12),P(187,16),P(191,23),P(187,31),P(178,35),P(169,31));
        Fill(g,Color.FromArgb(255,205,149),Color.FromArgb(205,106,70),P(180,23),P(190,22),P(188,28),P(190,30),P(184,35),P(178,33),P(176,28));
        Line(g,Color.FromArgb(255,110,92),1.8f,P(168,20),P(173,16),P(180,15),P(184,18));
        Line(g,Ink,1.7f,P(180,24),P(186,24));
        Fill(g,Gold,Color.FromArgb(210,86,27),P(168,23),P(157,16),P(161,25),P(167,29),P(171,26));
        // Chest badge and engraved bolt.
        using (var b=new SolidBrush(Color.FromArgb(255,244,211))) g.FillEllipse(b,151,42,10,10);
        FlashSkin.Bolt(g,153,43,.12f,Color.FromArgb(213,20,42));
        g.Restore(save);
    }
}
