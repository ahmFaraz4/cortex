; rustyCortex – installer (per user, no administrator rights). Built by tools/make-dist.py:
;   makensis -DVERSION=0.1.0 -DSTAGE=<folder with the files> -DOUT=<setup.exe> -DFILES=<generated files.nsh> rustycortex.nsi
; It is a separate app next to Cortex: own folder, shortcuts, uninstall entry and app id. It never looks at Cortex' files,
; shortcuts, registry entries or processes, and registers no file types.
; Command line: /S = silent, /D=<folder> = other folder (last argument). Exit codes: 0 ok, 1 cancelled, 2 failed, 3 rustyCortex still runs.
Unicode true
!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!include x64.nsh
!include WinVer.nsh
!include Win\COM.nsh
!include Win\Propkey.nsh

!define APP "rustyCortex"
!define EXE "rustycortex.exe"
!define APPID "de.faraz.rustycortex"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPID}"

Name "${APP}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${APP}"
InstallDirRegKey HKCU "${UNKEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
ManifestSupportedOS Win10
BrandingText "${APP} ${VERSION}"
ShowInstDetails nevershow
ShowUninstDetails nevershow
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Faraz Ahmad"

!define MUI_ICON "rustycortex.ico"
!define MUI_UNICON "rustycortex.ico"
!define MUI_WELCOMEPAGE_TITLE "${APP} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "This installs ${APP}, the native Rust version of Cortex, for the current user.$\r$\n$\r$\nIt is a separate app: an installed Cortex stays as it is, and both can be used side by side. Settings and build files are kept in the folder RustyCortex in your user folder."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${APP}"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var HadInstall
Var HadDesktopLink

; Closes a rustyCortex that runs from the folder to be changed: asks its windows to close (the app then saves as usual)
; and waits. It is never killed, so no unsaved text can be lost.
!macro CloseApp un
Function ${un}CloseApp
  Push $0
  Push $1
  ${If} ${FileExists} "$INSTDIR\${EXE}"
    retry:
    StrCpy $1 0
    ${Do}
      ClearErrors
      FileOpen $0 "$INSTDIR\${EXE}" a      ; fails while the program runs
      ${IfNot} ${Errors}
        FileClose $0
        ${ExitDo}
      ${EndIf}
      ${If} $1 = 0
      ${OrIf} $1 = 40
        nsExec::Exec '"$SYSDIR\taskkill.exe" /IM ${EXE}'
        Pop $0
      ${EndIf}
      ${If} $1 >= 80                         ; 20 s
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${APP} is still running. Please close it, then choose Retry." /SD IDCANCEL IDRETRY retry
        SetErrorLevel 3
        Abort "${APP} is still running."
      ${EndIf}
      IntOp $1 $1 + 1
      Sleep 250
    ${Loop}
  ${EndIf}
  Pop $1
  Pop $0
FunctionEnd
!macroend
!insertmacro CloseApp ""
!insertmacro CloseApp "un."

; Writes the app id into a shortcut, so that the running window, a taskbar pin and the shortcut belong together
; (and never to Cortex, which has its own id).
!macro SetAppId LINK
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '("${LINK}", ${STGM_READWRITE})'
      ${IUnknown::QueryInterface} $0 '("${IID_IPropertyStore}",.r2)'
      ${If} $2 P<> 0
        System::Call '*(&w260 "${APPID}")p.r5'
        System::Call '*${SYSSTRUCT_PROPERTYKEY}(${PKEY_AppUserModel_ID})p.r3'
        System::Call '*(&i2 31, &i2 0, &i2 0, &i2 0, p r5, p 0)p.r4'      ; PROPVARIANT, VT_LPWSTR
        ${IPropertyStore::SetValue} $2 '($3,$4)'
        ${IPropertyStore::Commit} $2 ""
        System::Free $3
        System::Free $4
        System::Free $5
        ${IUnknown::Release} $2 ""
        ${IPersistFile::Save} $1 '("${LINK}",1)'
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "${APP} needs 64-bit Windows 10 or 11." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  ; Remembered before anything changes: if the user deleted the desktop icon of an installed version, it stays deleted.
  StrCpy $HadInstall 0
  StrCpy $HadDesktopLink 0
  ReadRegStr $0 HKCU "${UNKEY}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\${EXE}"
    StrCpy $HadInstall 1
  ${EndIf}
  ${If} ${FileExists} "$DESKTOP\${APP}.lnk"
    StrCpy $HadDesktopLink 1
  ${EndIf}
FunctionEnd

!include "${FILES}"      ; macros InstallFiles and DeleteFiles, one line per file

Section "Install"
  Call CloseApp
  !insertmacro DeleteFiles
  ClearErrors
  !insertmacro InstallFiles
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  ${If} ${Errors}
    SetErrorLevel 2
    Abort "The files could not be written."
  ${EndIf}

  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\${EXE}" 0 SW_SHOWNORMAL "" "LaTeX editor with live PDF"
  !insertmacro SetAppId "$SMPROGRAMS\${APP}.lnk"
  ${If} $HadInstall = 0
  ${OrIf} $HadDesktopLink = 1
    CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\${EXE}" 0 SW_SHOWNORMAL "" "LaTeX editor with live PDF"
    !insertmacro SetAppId "$DESKTOP\${APP}.lnk"
  ${EndIf}

  WriteRegStr HKCU "${UNKEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\${EXE},0"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "Faraz Ahmad"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNKEY}" "EstimatedSize" $0
  System::Call 'Shell32::SHChangeNotify(i 0x8000000, i 0, i 0, i 0)'
SectionEnd

; Settings, dictionary, templates and projects in the folder RustyCortex of the user stay.
Section "Uninstall"
  Call un.CloseApp
  !insertmacro DeleteFiles
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKCU "${UNKEY}"
  System::Call 'Shell32::SHChangeNotify(i 0x8000000, i 0, i 0, i 0)'
SectionEnd
