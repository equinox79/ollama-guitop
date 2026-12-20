# icon-source.png / logo-source.png から、アプリと紹介ページで使う画像を作る
#   pwsh assets/make-icons.ps1
Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$img = Join-Path $root 'docs/img'
New-Item -ItemType Directory -Force $img | Out-Null

$icon = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot 'icon-source.png'))
$logo = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot 'logo-source.png'))

function New-Canvas([int]$size) {
    $b = [System.Drawing.Bitmap]::new($size, $size, 'Format32bppArgb')
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.SmoothingMode = 'AntiAlias'
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    return $b, $g
}

function New-RoundRect([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $p.AddArc($x, $y, 2 * $r, 2 * $r, 180, 90)
    $p.AddArc($x + $w - 2 * $r, $y, 2 * $r, 2 * $r, 270, 90)
    $p.AddArc($x + $w - 2 * $r, $y + $h - 2 * $r, 2 * $r, 2 * $r, 0, 90)
    $p.AddArc($x, $y + $h - 2 * $r, 2 * $r, 2 * $r, 90, 90)
    $p.CloseFigure()
    return $p
}

# 切り抜いた絵を形の中に敷く。形の外は透明（アンチエイリアスが効くようにブラシで塗る）
function Save-Masked($source, [System.Drawing.RectangleF]$from, [int]$size, $path, $file) {
    $scaled, $sg = New-Canvas $size
    $sg.Clear([System.Drawing.Color]::White)
    $sg.DrawImage($source, [System.Drawing.RectangleF]::new(0, 0, $size, $size), $from, 'Pixel')
    $out, $g = New-Canvas $size
    $brush = [System.Drawing.TextureBrush]::new($scaled)
    $g.FillPath($brush, $path)
    $out.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
    $brush.Dispose(); $g.Dispose(); $sg.Dispose(); $scaled.Dispose(); $out.Dispose()
}

# 黄色の角丸を切り出す（角の外は透明）。色が付いているので、小さいサイズもそのまま縮める
$frame = [System.Drawing.RectangleF]::new(101, 101, 822, 822)
foreach ($n in 16, 32, 48, 64, 128, 256) {
    Save-Masked $icon $frame $n (New-RoundRect 0 0 $n $n ($n * 0.19)) (Join-Path $PSScriptRoot "icon-$n.png")
}
# トレイ用は、復号せずに読めるよう RGBA の並びにする
$small = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot 'icon-32.png'))
$rgba = [byte[]]::new(32 * 32 * 4)
for ($y = 0; $y -lt 32; $y++) {
    for ($x = 0; $x -lt 32; $x++) {
        $c = $small.GetPixel($x, $y); $i = ($y * 32 + $x) * 4
        $rgba[$i] = $c.R; $rgba[$i + 1] = $c.G; $rgba[$i + 2] = $c.B; $rgba[$i + 3] = $c.A
    }
}
$small.Dispose()
[System.IO.File]::WriteAllBytes((Join-Path $PSScriptRoot 'tray-32.rgba'), $rgba)

# Windows の exe 用 .ico（中身は PNG のまま並べる）
$sizes = 16, 32, 48, 64, 128, 256
$data = $sizes | ForEach-Object { , [System.IO.File]::ReadAllBytes((Join-Path $PSScriptRoot "icon-$_.png")) }
$ms = [System.IO.MemoryStream]::new(); $w = [System.IO.BinaryWriter]::new($ms)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $dim = [byte]($sizes[$i] % 256)
    $w.Write($dim); $w.Write($dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$data[$i].Length); $w.Write([uint32]$offset)
    $offset += $data[$i].Length
}
foreach ($d in $data) { $w.Write($d) }
[System.IO.File]::WriteAllBytes((Join-Path $PSScriptRoot 'icon.ico'), $ms.ToArray())

# 紹介ページ用: 丸いロゴ、アイコン、見張り台の絵
$circle = [System.Drawing.Drawing2D.GraphicsPath]::new()
$circle.AddEllipse(0, 0, 512, 512)
Save-Masked $logo ([System.Drawing.RectangleF]::new(80, 80, 866, 866)) 512 $circle (Join-Path $img 'logo.png')
Copy-Item (Join-Path $PSScriptRoot 'icon-256.png') (Join-Path $img 'icon.png') -Force

$art = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot 'llama-watchtower.jpg'))
$towerW = 780; $towerH = 1128
$tower = [System.Drawing.Bitmap]::new($towerW, $towerH)
$g = [System.Drawing.Graphics]::FromImage($tower)
$g.InterpolationMode = 'HighQualityBicubic'
$g.Clear([System.Drawing.Color]::White)
$g.DrawImage($art, [System.Drawing.Rectangle]::new(0, 0, $towerW, $towerH), [System.Drawing.Rectangle]::new(460, 230, 1140, 1650), 'Pixel')
$jpeg = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
$quality = [System.Drawing.Imaging.EncoderParameters]::new(1)
$quality.Param[0] = [System.Drawing.Imaging.EncoderParameter]::new([System.Drawing.Imaging.Encoder]::Quality, [long]85)
$tower.Save((Join-Path $img 'watchtower.jpg'), $jpeg, $quality)
$g.Dispose(); $tower.Dispose(); $art.Dispose(); $icon.Dispose(); $logo.Dispose()
"done"
