# Mesa's software renderers for the CI machines, which have no graphics card (never shipped, never used on a user's PC).
# Usage: get-mesa.ps1 -To <folder>. Prints the folder with opengl32.dll (llvmpipe) and lvp_icd.x86_64.json (lavapipe).
param([string]$To = 'C:\mesa')
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
$ver = '26.3.3'; $sha = ''      # from the first download, compared with the digest GitHub shows
$name = "mesa3d-$ver-release-msvc.7z"; $f = Join-Path $env:RUNNER_TEMP $name
Invoke-WebRequest "https://github.com/pal1000/mesa-dist-win/releases/download/$ver/$name" -OutFile $f
$have = (Get-FileHash $f -Algorithm SHA256).Hash.ToLower()
if (-not $sha) { Write-Host "NOT PINNED YET: $name sha256 $have"; $d = ((Invoke-RestMethod "https://api.github.com/repos/pal1000/mesa-dist-win/releases/tags/$ver").assets | Where-Object name -eq $name).digest; Write-Host "digest from GitHub: $d"; if ($d -ne "sha256:$have") { throw 'the download does not match the digest from GitHub' } }
elseif ($have -ne $sha) { throw "checksum of $name is $have, expected $sha" }
7z x $f "-o$To" -y | Out-Null; "$To\x64"
