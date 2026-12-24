# Installs the built setup on a clean Windows machine and checks everything the installer promises. CI only (it creates a
# fake Cortex in the user's folders). Usage: installer-test.ps1 -Setup <setup.exe> -Out <folder> [-StandIn] [-Mesa <folder>]
param([string]$Setup, [string]$Out, [switch]$StandIn, [string]$Mesa)
$ErrorActionPreference = 'Stop'; $root = Split-Path $PSScriptRoot; New-Item -ItemType Directory -Force $Out | Out-Null
$script:bad = 0; $script:lines = @()
function Check($name, $ok, $detail = '') { $s = if ($ok) { 'ok  ' } else { $script:bad++; 'FAIL' }; $l = "$s $name$(if ($detail -ne '') { "  ($detail)" })"; $script:lines += $l; Write-Output $l }
$inst = "$env:LOCALAPPDATA\Programs\rustyCortex"; $exe = "$inst\rustycortex.exe"; $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\de.faraz.rustycortex'
$desk = [Environment]::GetFolderPath('Desktop'); $menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"; $data = "$env:USERPROFILE\RustyCortex"
$version = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '\[workspace\.package\]\s*version = "([^"]+)"').Groups[1].Value

# --- a fake Cortex that must not change: data, program folder, shortcuts, registry, running process
$oldKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\fake-cortex-for-test'
New-Item -ItemType Directory -Force "$env:USERPROFILE\Cortex\Vorlagen\Test", "$env:USERPROFILE\Cortex\.electron", "$env:LOCALAPPDATA\Programs\Cortex" | Out-Null
'{"theme":"light","edFont":14,"recent":[]}' | Set-Content "$env:USERPROFILE\Cortex\settings.json"; "Beispielwort" | Set-Content "$env:USERPROFILE\Cortex\dictionary.txt"
'x' | Set-Content "$env:USERPROFILE\Cortex\Vorlagen\Test\a.tex"; '{}' | Set-Content "$env:USERPROFILE\Cortex\.electron\window.json"
Copy-Item "$env:SystemRoot\System32\PING.EXE" "$env:LOCALAPPDATA\Programs\Cortex\Cortex.exe"
$ws = New-Object -ComObject WScript.Shell
foreach ($l in "$desk\Cortex.lnk", "$menu\Cortex.lnk") { $s = $ws.CreateShortcut($l); $s.TargetPath = "$env:LOCALAPPDATA\Programs\Cortex\Cortex.exe"; $s.Save() }
New-Item $oldKey -Force | Out-Null; Set-ItemProperty $oldKey DisplayName 'Cortex'; Set-ItemProperty $oldKey InstallLocation "$env:LOCALAPPDATA\Programs\Cortex"
$oldProc = Start-Process "$env:LOCALAPPDATA\Programs\Cortex\Cortex.exe" -ArgumentList '-n', '3000', '127.0.0.1' -PassThru -WindowStyle Hidden
function OldState {
  $f = Get-ChildItem -Recurse -File -Force "$env:USERPROFILE\Cortex", "$env:LOCALAPPDATA\Programs\Cortex", "$desk\Cortex.lnk", "$menu\Cortex.lnk" | Sort-Object FullName | ForEach-Object { "$($_.FullName) $($_.LastWriteTimeUtc.Ticks) $((Get-FileHash $_.FullName).Hash)" }
  $k = (Get-Item $oldKey).Property | Sort-Object | ForEach-Object { "$_=$((Get-ItemProperty $oldKey).$_)" }
  $a = foreach ($e in '.tex', '.bib', '.pdf', '.cls', '.sty') { "$e $((cmd /c "assoc $e 2>nul") -join '') $(Test-Path "HKCU:\Software\Classes\$e")" }
  ($f + $k + $a) -join "`n"
}
$before = OldState

function Run($file, $a) { $t = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $file -ArgumentList $a -PassThru -Wait; [pscustomobject]@{Code = $p.ExitCode; Sec = [math]::Round($t.Elapsed.TotalSeconds, 1)} }
function MainWindow($sec) { for ($i = 0; $i -lt $sec * 5; $i++) { $p = Get-Process rustycortex -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1; if ($p) { return $p }; Start-Sleep -Milliseconds 200 }; $null }
function LinkId($l) { $sh = New-Object -ComObject Shell.Application; $sh.NameSpace((Split-Path $l)).ParseName((Split-Path $l -Leaf)).ExtendedProperty('System.AppUserModel.ID') }

(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1      # only the app on the screenshots

# --- first installation
$r = Run $Setup '/S'; Check 'silent installation' ($r.Code -eq 0) "exit $($r.Code), $($r.Sec) s"
foreach ($f in 'rustycortex.exe', 'pdfium.dll', 'LICENSES.txt', 'Uninstall.exe') { Check "installed $f" (Test-Path "$inst\$f") }
$k = Get-ItemProperty $key -ErrorAction SilentlyContinue
Check 'uninstall entry' ($k.DisplayName -eq 'rustyCortex' -and $k.DisplayVersion -eq $version -and $k.InstallLocation -eq $inst) "$($k.DisplayName) $($k.DisplayVersion), $($k.EstimatedSize) kB"
Check 'nothing in HKLM' (-not (Get-ChildItem 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall' | Where-Object { $_.GetValue('DisplayName') -like '*rustyCortex*' }))
foreach ($l in "$desk\rustyCortex.lnk", "$menu\rustyCortex.lnk") {
  $ok = Test-Path $l; Check "shortcut $l" ($ok -and $ws.CreateShortcut($l).TargetPath -eq $exe)
  if ($ok) { $id = LinkId $l; Check '  app id on it' ($id -eq 'de.faraz.rustycortex') $id }
}
$v = (Get-Item $exe).VersionInfo; if (-not $StandIn) { Check 'version in the exe' ($v.ProductName -eq 'rustyCortex') "$($v.ProductName) $($v.FileVersion)" }
$dump = Get-ChildItem 'C:\Program Files*\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
if ($dump) { $dl = (& $dump.FullName /nologo /dependents $exe | Select-String '\.dll').Line.Trim(); Check 'no VC runtime needed' (-not ($dl -match 'vcruntime|msvcp')) ($dl -join ' ') }

# --- the installed app starts (from its shortcut), shows a window and keeps running
Start-Process "$menu\rustyCortex.lnk"; $p = MainWindow 40; Check 'installed app starts and shows its window' ($null -ne $p) "$($p.MainWindowTitle)"
Start-Sleep 5; & "$PSScriptRoot\shot.ps1" "$Out\installed-start.png"
Check 'still running after 5 s' ($p -and -not (Get-Process -Id $p.Id -ErrorAction SilentlyContinue).HasExited)
if (-not $StandIn) {
  Check 'own data folder' (Test-Path $data)
  Start-Process $exe; Start-Sleep 4; $n = @(Get-Process rustycortex -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 }).Count; Check 'second start keeps one window' ($n -eq 1) "$n windows"
}

# --- update over the running app; the user deleted the desktop icon before
Remove-Item "$desk\rustyCortex.lnk"
$r = Run $Setup '/S'; Check 'update while the app runs' ($r.Code -eq 0) "exit $($r.Code), $($r.Sec) s"
Check 'app was closed for it' (-not (Get-Process rustycortex -ErrorAction SilentlyContinue))
Check 'deleted desktop icon stays deleted' (-not (Test-Path "$desk\rustyCortex.lnk")); Check 'start menu shortcut is there' (Test-Path "$menu\rustyCortex.lnk")
Start-Process $exe; Check 'app starts after the update' ($null -ne (MainWindow 40)); Start-Sleep 2
$script:lines | Set-Content "$Out\installer-test.txt"

# --- e2e scripts of the app run with the installed exe
if (-not $StandIn -and (Test-Path "$PSScriptRoot\e2e.py")) {
  Get-Process rustycortex -ErrorAction SilentlyContinue | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 3
  $env:PYTHONIOENCODING = 'utf-8'
  # everything before this ran with the renderer Windows offers without a graphics card (WARP). It needs about 1.5 s of processor
  # time for one picture, so the functions are tested with Mesa's lavapipe
  if ($Mesa) { $env:WGPU_BACKEND = 'vulkan'; $env:VK_DRIVER_FILES = "$Mesa\lvp_icd.x86_64.json"; $env:VK_ICD_FILENAMES = $env:VK_DRIVER_FILES }
  python "$PSScriptRoot\e2e.py" --exe $exe --shots "$Out\e2e" --slow 3 2>&1 | Tee-Object "$Out\e2e.txt"; Check 'e2e scripts with the installed app' ($LASTEXITCODE -eq 0) ((Get-Content "$Out\e2e.txt" | Select-String '^FAIL|passed' | ForEach-Object Line) -join '; ')
}

# --- real key presses with the German layout (the scripts above put events into the app and never touch the Windows keyboard)
$kt = "$PSScriptRoot\..\dist\rusty-bench.exe"
if ($StandIn -or (Test-Path "$PSScriptRoot\..\crates\app\src\ed.rs")) { $l = 'NOT TESTED: real keys with the German layout (the app still has the stand-in editor)'; Write-Output $l; $script:lines += $l }
elseif (-not (Test-Path $kt)) { Check 'real keys, German layout' $false 'rusty-bench.exe is missing' }
else {
  Get-Process rustycortex -ErrorAction SilentlyContinue | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 3
  (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2; [Console]::OutputEncoding = [Text.Encoding]::UTF8
  & $kt --yes --keyboard-test --shots --app new --new $exe --out "$Out\keyboard" 2>&1 | Tee-Object "$Out\keyboard.txt"; $code = $LASTEXITCODE
  Get-ChildItem "$Out\keyboard" -Filter *.bmp | ForEach-Object { python -c "import sys;from PIL import Image;Image.open(sys.argv[1]).convert('RGB').save(sys.argv[1][:-4]+'.png')" $_.FullName; Remove-Item $_.FullName }
  Check 'real keys, German layout, clipboard, saved file' ($code -eq 0) ((Get-Content "$Out\keyboard.txt" | Select-String '^FAIL' | ForEach-Object Line) -join '; ')
}

# --- uninstall: user data stays, everything of the program goes
New-Item -ItemType Directory -Force "$data\Vorlagen" | Out-Null; 'keep' | Set-Content "$data\Vorlagen\keep.txt"
Get-Process rustycortex -ErrorAction SilentlyContinue | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 3
$user = { (Get-ChildItem -Recurse -File -Force $data | Sort-Object FullName | ForEach-Object { "$($_.FullName) $((Get-FileHash $_.FullName).Hash)" }) -join "`n" }
$ub = & $user
Start-Process "$inst\Uninstall.exe" '/S' -Wait; for ($i = 0; $i -lt 60 -and (Test-Path $inst); $i++) { Start-Sleep -Milliseconds 500 }
Check 'program folder removed' (-not (Test-Path $inst)) ((Get-ChildItem $inst -ErrorAction SilentlyContinue).Name -join ' ')
Check 'shortcuts removed' (-not (Test-Path "$menu\rustyCortex.lnk") -and -not (Test-Path "$desk\rustyCortex.lnk")); Check 'uninstall entry removed' (-not (Test-Path $key))
Check 'user data unchanged by uninstalling' ((& $user) -eq $ub)
Check 'Cortex: files, shortcuts, registry, file types unchanged' ((OldState) -eq $before); Check 'Cortex: process still runs' (-not $oldProc.HasExited)
Stop-Process -Id $oldProc.Id -Force; Remove-Item $oldKey
$script:lines | Set-Content "$Out\installer-test.txt"
Write-Output "$($script:bad) failed"; if ($script:bad) { exit 1 }

exit 0
