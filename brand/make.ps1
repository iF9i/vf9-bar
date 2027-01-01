# Makes the logo masks, the program icon and the renamed fonts from brand\vf9-logo.png and the upstream fonts.
# Run once from anywhere; safe to run again.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$res = "$PSScriptRoot\..\crates\shell\res"
$logo = [Drawing.Bitmap]::new("$PSScriptRoot\vf9-logo.png")

# bounding box of the visible part
$x0 = $logo.Width; $y0 = $logo.Height; $x1 = 0; $y1 = 0
for ($y = 0; $y -lt $logo.Height; $y += 2) { for ($x = 0; $x -lt $logo.Width; $x += 2) {
    if ($logo.GetPixel($x, $y).A -gt 16) { if ($x -lt $x0) { $x0 = $x }; if ($x -gt $x1) { $x1 = $x }; if ($y -lt $y0) { $y0 = $y }; if ($y -gt $y1) { $y1 = $y } } } }
$crop = [Drawing.RectangleF]::new($x0, $y0, $x1 - $x0 + 2, $y1 - $y0 + 2)

function Fit([int]$side) {
    $b = [Drawing.Bitmap]::new($side, $side, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($b)
    $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'
    $k = [Math]::Min($side / $crop.Width, $side / $crop.Height)
    $w = $crop.Width * $k; $h = $crop.Height * $k
    $g.DrawImage($logo, [Drawing.RectangleF]::new(($side - $w) / 2, ($side - $h) / 2, $w, $h), $crop, 'Pixel')
    $g.Dispose(); $b
}

# coverage mask, 128 x 128, one byte a pixel
$m = Fit 128
$mask = [byte[]]::new(16384)
for ($y = 0; $y -lt 128; $y++) { for ($x = 0; $x -lt 128; $x++) { $mask[$y * 128 + $x] = $m.GetPixel($x, $y).A } }
[IO.File]::WriteAllBytes("$res\mark.a8", $mask)

# For dark looks: the navy parts turn nearly white, the bright ones stay blue.
function Lighten($b) {
    for ($y = 0; $y -lt $b.Height; $y++) { for ($x = 0; $x -lt $b.Width; $x++) {
        $c = $b.GetPixel($x, $y); if (!$c.A) { continue }
        $t = [Math]::Max(0, [Math]::Min(1, (0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B - 16) / 124))
        $b.SetPixel($x, $y, [Drawing.Color]::FromArgb($c.A, [int](225 - 185 * $t), [int](240 - 90 * $t), 255)) } }
    $b
}

# icons with PNG frames
$sizes = 16, 24, 32, 48, 64, 256
function Save-Icon([string]$to, [bool]$light) {
$pngs = foreach ($s in $sizes) { $b = Fit $s; if ($light) { $b = Lighten $b }; $ms = [IO.MemoryStream]::new(); $b.Save($ms, [Drawing.Imaging.ImageFormat]::Png); , $ms.ToArray() }
$out = [IO.MemoryStream]::new(); $w = [IO.BinaryWriter]::new($out)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $side = [byte]($sizes[$i] % 256)
    $w.Write($side); $w.Write($side); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$pngs[$i].Length); $w.Write([uint32]$offset)
    $offset += $pngs[$i].Length
}
foreach ($p in $pngs) { $w.Write($p) }
[IO.File]::WriteAllBytes("$res\$to", $out.ToArray())
}
Save-Icon 'vf9bar.ico' $false
Save-Icon 'vf9bar-dark.ico' $true

# fonts: the names inside are replaced by ones of the same length, so no table moves
$latin = [Text.Encoding]::GetEncoding(28591)
function Wide([string]$s) { $latin.GetString([Text.Encoding]::BigEndianUnicode.GetBytes($s)) }
foreach ($f in Get-ChildItem "$res\fonts\BlackBird*.ttf") {
    $t = $latin.GetString([IO.File]::ReadAllBytes($f.FullName))
    foreach ($pair in @(@('BlackBird ', 'VF9 Brand '), @('BlackBird', 'VF9TypeUI'))) {
        $t = $t.Replace((Wide $pair[0]), (Wide $pair[1])).Replace($pair[0], $pair[1])
    }
    [IO.File]::WriteAllBytes("$res\fonts\$($f.Name -replace '^BlackBird', 'VF9Brand')", $latin.GetBytes($t))
    Remove-Item $f.FullName
}
"mask $((Get-Item "$res\mark.a8").Length) bytes, icon $((Get-Item "$res\vf9bar.ico").Length) bytes"
