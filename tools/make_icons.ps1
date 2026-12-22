Add-Type -AssemblyName System.Drawing
function New-Cover([string]$path, [int]$bg, [int]$fg, [string]$title, [int]$titleSize, [string]$sub, [int]$subSize) {
  $w = 600; $h = 900
  $bmp = New-Object System.Drawing.Bitmap($w, $h)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.Clear([System.Drawing.Color]::FromArgb($bg, $bg, $bg))
  $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb($fg, $fg, $fg), 16)
  $g.DrawRectangle($pen, 12, 12, $w - 24, $h - 24)
  $fontBig = New-Object System.Drawing.Font("SimHei", [single]$titleSize, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
  $fontSub = New-Object System.Drawing.Font("SimHei", [single]$subSize, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
  $brush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb($fg, $fg, $fg))
  $sf = New-Object System.Drawing.StringFormat
  $sf.Alignment = [System.Drawing.StringAlignment]::Center
  $sf.LineAlignment = [System.Drawing.StringAlignment]::Center
  $r1 = New-Object System.Drawing.RectangleF(0, 120, $w, 340)
  $g.DrawString($title, $fontBig, $brush, $r1, $sf)
  $r2 = New-Object System.Drawing.RectangleF(0, 470, $w, 280)
  $g.DrawString($sub, $fontSub, $brush, $r2, $sf)
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
  Write-Output ("wrote " + $path)
}
$root = "D:\deepseek\legado-kindle"
New-Cover "$root\dist\ssh\icon-on.png" 20 250 "SSH" 190 "开 2222" 110
New-Cover "$root\dist\ssh\icon-off.png" 250 20 "SSH" 190 "关" 150
New-Cover "$root\legado-kindle-rs\deploy\ssh\icon-on.png" 20 250 "SSH" 190 "开 2222" 110
New-Cover "$root\legado-kindle-rs\deploy\ssh\icon-off.png" 250 20 "SSH" 190 "关" 150
# 书库主图标由 legado-kindle-logo-cover.png 生成，不再由本脚本重绘
Get-ChildItem "$root\dist\ssh\icon-*.png" | Select-Object FullName,Length | Format-Table -AutoSize
