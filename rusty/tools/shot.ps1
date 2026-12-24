# Saves a screenshot of the whole screen: shot.ps1 <file.png>
param([string]$File)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [System.Windows.Forms.SystemInformation]::VirtualScreen
$i = New-Object System.Drawing.Bitmap $b.Width, $b.Height; $g = [System.Drawing.Graphics]::FromImage($i)
$g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $i.Save($File, [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $i.Dispose()
