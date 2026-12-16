$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$path = Join-Path $PSScriptRoot '..\assets'
$master = [Drawing.Bitmap]::FromFile((Join-Path $path 'Jarvis.png'))
$sizes = 16,20,24,32,40,48,64,96,128,256
$out = [IO.BinaryWriter]::new([IO.File]::Create((Join-Path $path 'Jarvis.ico')))
try {
    $out.Write([uint16]0)
    $out.Write([uint16]1)
    $out.Write([uint16]$sizes.Length)
    $pos = 6 + 16*$sizes.Length
    $data = [IO.MemoryStream]::new()
    foreach($n in $sizes) {
        $img = [Drawing.Bitmap]::new($n,$n)
        $g = [Drawing.Graphics]::FromImage($img)
        $g.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.DrawImage($master,0,0,$n,$n)
        $g.Dispose()
        $png = [IO.MemoryStream]::new()
        $img.Save($png,[Drawing.Imaging.ImageFormat]::Png)
        $out.Write([byte]($n%256)); $out.Write([byte]($n%256))
        $out.Write([uint16]0); $out.Write([uint16]1); $out.Write([uint16]32)
        $out.Write([uint32]$png.Length); $out.Write([uint32]$pos)
        $png.WriteTo($data)
        $pos += $png.Length
        $img.Dispose(); $png.Dispose()
    }
    $out.Write($data.ToArray())
    $data.Dispose()
} finally {
    $out.Dispose()
    $master.Dispose()
}
