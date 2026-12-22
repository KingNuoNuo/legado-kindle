Add-Type -AssemblyName System.Drawing
$w = 600; $h = 900
$bmp = New-Object System.Drawing.Bitmap($w, $h)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.Clear([System.Drawing.Color]::FromArgb(20, 20, 20))
$pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(250, 250, 250), 16)
$g.DrawRectangle($pen, 12, 12, $w - 24, $h - 24)
$fontBig = New-Object System.Drawing.Font("SimHei", [single]190, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
$fontSub = New-Object System.Drawing.Font("SimHei", [single]150, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
$brush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(250, 250, 250))
$sf = New-Object System.Drawing.StringFormat
$sf.Alignment = [System.Drawing.StringAlignment]::Center
$sf.LineAlignment = [System.Drawing.StringAlignment]::Center
$r1 = New-Object System.Drawing.RectangleF(0, 120, $w, 340)
$g.DrawString("SSH", $fontBig, $brush, $r1, $sf)
$r2 = New-Object System.Drawing.RectangleF(0, 470, $w, 280)
$g.DrawString("开关", $fontSub, $brush, $r2, $sf)
foreach ($p in @("D:\deepseek\legado-kindle\dist\ssh\icon-ssh.png", "D:\deepseek\legado-kindle\legado-kindle-rs\deploy\ssh\icon-ssh.png")) {
  $bmp.Save($p, [System.Drawing.Imaging.ImageFormat]::Png)
  Write-Output ("wrote " + $p)
}
$g.Dispose(); $bmp.Dispose()
