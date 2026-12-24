# Installs a small TeX Live for the CI (Windows) into C:\texlive\2026: pdflatex, biber, synctex, mylatexformat and the
# packages used by the test projects and templates. The folder is cached by the workflow; the cache key is the hash of this file.
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
$dir = 'C:\texlive\2026'; $bin = "$dir\bin\windows"
if (-not (Test-Path "$bin\biber.exe")) {
  $tmp = Join-Path $env:RUNNER_TEMP 'tl'; New-Item -ItemType Directory -Force $tmp | Out-Null
  @"
selected_scheme scheme-basic
TEXDIR C:/texlive/2026
TEXMFLOCAL C:/texlive/texmf-local
TEXMFSYSCONFIG C:/texlive/2026/texmf-config
TEXMFSYSVAR C:/texlive/2026/texmf-var
instopt_adjustpath 0
instopt_adjustrepo 1
instopt_letter 0
tlpdbopt_autobackup 0
tlpdbopt_desktop_integration 0
tlpdbopt_file_assocs 0
tlpdbopt_install_docfiles 0
tlpdbopt_install_srcfiles 0
"@ | Set-Content -Encoding ascii "$tmp\tl.profile"
  $pk = 'latexmk mylatexformat biber biblatex logreq csquotes siunitx l3packages booktabs cleveref caption xurl wrapfig titlesec pgf setspace rotating ragged2e everysel pdfpages pdflscape eso-pic was ncctools listings hyphenat gensymb float fancyhdr etoolbox enumitem changepage adjustbox collectbox xkeyval acronym bigfoot suffix relsize tocloft multirow colortbl xcolor cm-super lm babel-german babel-english hyphen-german hyphen-english dehyph siunitx translations units ifoddpage varwidth microtype datetime2 footmisc placeins textcase makecell xstring biblatex-ieee palatino synctex'.Split(' ') | Select-Object -Unique
  foreach ($mirror in 'https://mirror.ctan.org/systems/texlive/tlnet', 'https://ctan.math.illinois.edu/systems/texlive/tlnet', 'https://mirrors.mit.edu/CTAN/systems/texlive/tlnet') {
    try {
      Remove-Item -Recurse -Force $dir, "$tmp\x" -ErrorAction SilentlyContinue
      # one fixed mirror for the whole installation (mirror.ctan.org sends every request to another one)
      $r = Invoke-WebRequest "$mirror/install-tl.zip" -OutFile "$tmp\tl.zip" -PassThru; $repo = ($r.BaseResponse.RequestMessage.RequestUri.AbsoluteUri -replace '/install-tl\.zip$', '')
      Write-Output "TeX Live from $repo"
      Expand-Archive "$tmp\tl.zip" "$tmp\x" -Force; $inst = (Get-ChildItem "$tmp\x" -Directory)[0].FullName
      $null | & "$inst\install-tl-windows.bat" -no-gui -profile "$tmp\tl.profile" -repository $repo | Select-Object -Last 5
      $null | & "$bin\tlmgr.bat" --repository $repo install @pk | Select-String -NotMatch 'install: |already present' | Select-Object -Last 15
      if (Test-Path "$bin\biber.exe") { break }
    } catch { Write-Output "mirror $mirror failed: $_" }
  }
}
& "$bin\pdflatex.exe" --version | Select-Object -First 1; & "$bin\biber.exe" --version;  "$bin\biber.exe" --version; if (-not (Test-Path "$bin\synctex.exe")) { throw "synctex is missing" }; & "$bin\kpsewhich.exe" mylatexformat.ltx siunitx.sty biblatex.sty
if ($LASTEXITCODE) { throw 'TeX Live is incomplete' }
if ($env:GITHUB_PATH) { $bin | Out-File -Append -Encoding utf8 $env:GITHUB_PATH }
