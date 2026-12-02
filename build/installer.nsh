; Cortex – additions to the electron-builder NSIS installer (package.json → build.nsis.include).
;
; Updating over an existing installation must not change the user's shortcuts:
; - Taskbar pin / Start menu: electron-builder keeps them ("keepShortcuts": the old uninstaller is run with
;   --keep-shortcuts, so it does not call WinShell::UninstShortcut, which would unpin Cortex) as long as the
;   installer thinks it may keep them. With allowToChangeInstallationDirectory that is only the case for silent
;   updates started by the app (--updated); a manually started Setup.exe would unpin Cortex and recreate the
;   desktop icon. That is why package.json no longer sets allowToChangeInstallationDirectory.
; - Desktop icon: if Cortex was already installed and the user had deleted its desktop icon, the installer must not
;   bring it back. customInit remembers the state before anything is touched, customInstall removes an icon that
;   only this run created. A first installation still gets its desktop icon.
; Most updates do not run the installer at all (app updates, see electron/appupdate.js).

!macro customInit
  Var /GLOBAL cxHadInstall
  Var /GLOBAL cxHadDesktopLink
  Push $0
  StrCpy $cxHadInstall "0"
  StrCpy $cxHadDesktopLink "0"
  ReadRegStr $0 SHELL_CONTEXT "${INSTALL_REGISTRY_KEY}" InstallLocation
  ${if} $0 != ""
    StrCpy $cxHadInstall "1"
  ${endIf}
  ReadRegStr $0 SHELL_CONTEXT "${INSTALL_REGISTRY_KEY}" ShortcutName
  ${if} $0 == ""
    StrCpy $0 "${SHORTCUT_NAME}"
  ${endIf}
  ${if} ${FileExists} "$DESKTOP\$0.lnk"
    StrCpy $cxHadDesktopLink "1"
  ${endIf}
  Pop $0
!macroend

!macro customInstall
  ${if} $cxHadInstall == "1"
  ${andIf} $cxHadDesktopLink == "0"
  ${andIf} ${FileExists} "$newDesktopLink"
    ; only delete the file: WinShell::UninstShortcut would also unpin the app from the taskbar
    Delete "$newDesktopLink"
    System::Call 'Shell32::SHChangeNotify(i 0x8000000, i 0, i 0, i 0)'
  ${endIf}
!macroend
