# Mesa's software renderers for the CI machines, which have no graphics card (never shipped, never used on a user's PC).
# Usage: get-mesa.ps1 [-To <folder>] prints the folder with opengl32.dll (llvmpipe) and lvp_icd.x86_64.json (lavapipe).
# A program uses lavapipe with WGPU_BACKEND=vulkan and VK_DRIVER_FILES=<folder>\lvp_icd.x86_64.json.
param([string]$To = 'C:\mesa')
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
$ver = '26.3.3'; $sha = '13e1eac06eae95235d9fc539479e76249aae620073db2a9f3724c25a4d92f48c'      # equal to the digest GitHub shows for it
$name = "mesa3d-$ver-release-msvc.7z"; $f = Join-Path $env:RUNNER_TEMP $name
Invoke-WebRequest "https://github.com/pal1000/mesa-dist-win/releases/download/$ver/$name" -OutFile $f
$have = (Get-FileHash $f -Algorithm SHA256).Hash.ToLower()
if ($have -ne $sha) { throw "checksum of $name is $have, expected $sha" }
7z x $f "-o$To" -y | Out-Null; "$To\x64"
