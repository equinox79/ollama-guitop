# Larry の絵を 1 枚の一覧から切り出して、ラリーモード用の画像を作る: pwsh assets/make-larry.ps1
# 背景は透過にする。明るい画面用は白い縁つき、暗い画面用は白を落とした版（-dark）を作る
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Private.Windows.GdiPlus, System.Collections, System.Runtime -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;

public static class Sticker
{
    public static Bitmap Make(Bitmap src, int rim)
    {
        int w = src.Width, h = src.Height;
        var rect = new Rectangle(0, 0, w, h);
        var data = src.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var px = new int[w * h];
        Marshal.Copy(data.Scan0, px, 0, px.Length);
        src.UnlockBits(data);

        // 端からつながる白を背景として抜く
        var bg = new bool[w * h];
        var todo = new Stack<int>();
        Action<int> visit = i => { if (!bg[i] && Light(px[i])) { bg[i] = true; todo.Push(i); } };
        for (int x = 0; x < w; x++) { visit(x); visit((h - 1) * w + x); }
        for (int y = 0; y < h; y++) { visit(y * w); visit(y * w + w - 1); }
        while (todo.Count > 0)
        {
            int i = todo.Pop(), x = i % w, y = i / w;
            if (x > 0) visit(i - 1);
            if (x < w - 1) visit(i + 1);
            if (y > 0) visit(i - w);
            if (y < h - 1) visit(i + w);
        }

        var res = new int[w * h];
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++)
            {
                int i = y * w + x;
                if (!bg[i]) { res[i] = px[i] | unchecked((int)0xff000000); continue; }
                bool near = false;
                for (int dy = -rim; dy <= rim && !near; dy++)
                    for (int dx = -rim; dx <= rim && !near; dx++)
                    {
                        int nx = x + dx, ny = y + dy;
                        if (nx >= 0 && ny >= 0 && nx < w && ny < h && dx * dx + dy * dy <= rim * rim && !bg[ny * w + nx]) near = true;
                    }
                res[i] = near ? unchecked((int)0xfff4f4f2) : 0;
            }

        var outBmp = new Bitmap(w, h, PixelFormat.Format32bppArgb);
        var o = outBmp.LockBits(rect, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(res, 0, o.Scan0, res.Length);
        outBmp.UnlockBits(o);
        return outBmp;
    }

    // 暗い画面用。紙の白を青みの灰色に落とす（乗算ふう）。縁なしの Make の結果を渡す。
    // 本体から離れた黒い線（zzz や草など）は、沈まないように明るい線にする
    public static Bitmap Dark(Bitmap src)
    {
        int w = src.Width, h = src.Height;
        var rect = new Rectangle(0, 0, w, h);
        var data = src.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var px = new int[w * h];
        Marshal.Copy(data.Scan0, px, 0, px.Length);
        src.UnlockBits(data);

        var res = new int[w * h];
        var seen = new bool[w * h];
        var todo = new Stack<int>();
        var part = new List<int>();
        for (int start = 0; start < w * h; start++)
        {
            if (seen[start] || px[start] == 0) continue;
            part.Clear();
            double sum = 0;
            seen[start] = true;
            todo.Push(start);
            while (todo.Count > 0)
            {
                int i = todo.Pop(), x = i % w, y = i / w;
                part.Add(i);
                sum += Luma(px[i]);
                for (int dy = -1; dy <= 1; dy++)
                    for (int dx = -1; dx <= 1; dx++)
                    {
                        int nx = x + dx, ny = y + dy, n = ny * w + nx;
                        if (nx >= 0 && ny >= 0 && nx < w && ny < h && !seen[n] && px[n] != 0) { seen[n] = true; todo.Push(n); }
                    }
            }
            bool loose = sum / part.Count < 0.55;
            foreach (int i in part)
            {
                double l = Luma(px[i]);
                res[i] = loose
                    ? Argb((int)(255 * Math.Min(1.0, (1 - l) * 1.4)), 196, 202, 218)
                    : Argb(255, (int)(29 + 147 * l), (int)(32 + 150 * l), (int)(41 + 157 * l));
            }
        }

        var outBmp = new Bitmap(w, h, PixelFormat.Format32bppArgb);
        var o = outBmp.LockBits(rect, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(res, 0, o.Scan0, res.Length);
        outBmp.UnlockBits(o);
        return outBmp;
    }

    static double Luma(int c) { return (((c >> 16) & 255) + ((c >> 8) & 255) + (c & 255)) / 765.0; }

    static int Argb(int a, int r, int g, int b) { return (a << 24) | (r << 16) | (g << 8) | b; }

    static bool Light(int c) { return ((c >> 16) & 255) > 232 && ((c >> 8) & 255) > 232 && (c & 255) > 232; }
}
'@

$dir = Join-Path $PSScriptRoot 'larry'
New-Item -ItemType Directory -Force $dir | Out-Null

# 名前 = 一覧の番号, x, y, 右端, 下端（下の英語の見出しは入れない）
$poses = [ordered]@{
    watching   = 2, 175, 75, 612, 712
    idle       = 2, 1415, 850, 1878, 1362
    memory     = 2, 1380, 35, 1845, 690
    generating = 1, 135, 95, 645, 705
    pulling    = 1, 755, 70, 1295, 705
    offline    = 1, 1345, 340, 1915, 698
    hot        = 1, 130, 850, 650, 1368
    unloading  = 1, 745, 850, 1295, 1372
    loading    = 1, 1420, 850, 1900, 1368
}
foreach ($name in $poses.Keys) {
    $n, $x0, $y0, $x1, $y1 = $poses[$name]
    $sheet = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot "larry-sheet-$n.jpg"))
    $w = $x1 - $x0; $h = $y1 - $y0
    $crop = [System.Drawing.Bitmap]::new($w, $h, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($crop)
    $g.DrawImage($sheet, [System.Drawing.Rectangle]::new(0, 0, $w, $h), [System.Drawing.Rectangle]::new($x0, $y0, $w, $h), [System.Drawing.GraphicsUnit]::Pixel)
    if ($name -eq 'loading') {
        # 絵の中の「72%」は消す。読み込みの進み具合は取得できない
        $g.FillRectangle([System.Drawing.Brushes]::White, 1731 - $x0, 1040 - $y0, 89, 46)
        foreach ($i in 0..2) { $g.FillEllipse([System.Drawing.Brushes]::Black, 1745 - $x0 + $i * 27, 1058 - $y0, 11, 11) }
    }
    $g.Dispose()
    $sticker = [Sticker]::Make($crop, 5)
    $flat = [Sticker]::Make($crop, 0)
    $dark = [Sticker]::Dark($flat)
    # 画面で使う大きさに縮める。明るい画面用は白い縁つき、暗い画面用は -dark
    $scale = 480 / [Math]::Max($w, $h)
    foreach ($v in @(@($sticker, "$name.png"), @($dark, "$name-dark.png"))) {
        $small = [System.Drawing.Bitmap]::new([int]($w * $scale), [int]($h * $scale))
        $g = [System.Drawing.Graphics]::FromImage($small)
        $g.InterpolationMode = 'HighQualityBicubic'
        $g.PixelOffsetMode = 'HighQuality'
        $g.DrawImage($v[0], 0, 0, $small.Width, $small.Height)
        $g.Dispose()
        $small.Save((Join-Path $dir $v[1]))
        $small.Dispose()
    }
    $dark.Dispose(); $flat.Dispose(); $sticker.Dispose(); $crop.Dispose(); $sheet.Dispose()
}
'done'
