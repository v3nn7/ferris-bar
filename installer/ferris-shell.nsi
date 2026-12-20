; FerrisShell v3 — NSIS Installer (Modern UI 2, Polish + English)
; Compile: makensis.exe ferris-shell.nsi

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!define APP_NAME        "FerrisShell"
!define APP_VERSION     "3.1.0"
!define APP_PUBLISHER   "FerrisShell"
!define SRC_DIR         ".."
!define INSTALL_SUBDIR  ".config\ferris-bar"
!define UNINST_REG_KEY  "Software\Microsoft\Windows\CurrentVersion\Uninstall\FerrisShell"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${SRC_DIR}\installer\FerrisShell-Setup-${APP_VERSION}.exe"
InstallDir "$PROFILE\${INSTALL_SUBDIR}"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
SetCompressorDictSize 64
SetDatablockOptimize on
ShowInstDetails show
ShowUninstDetails show

; Modern UI 2
!define MUI_ABORTWARNING
!define MUI_ICON "${SRC_DIR}\installer\ferris.ico"
!define MUI_UNICON "${SRC_DIR}\installer\ferris.ico"
!define MUI_WELCOMEPAGE_TITLE "Instalator ${APP_NAME} ${APP_VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Ten kreator zainstaluje ultra-lekka powloke pulpitu FerrisShell (Rust Win32 + rdzen ferris_core.dll) wraz z zestawem natywnych aplikacji:$\r$\n$\r$\n- Ferris Files, Settings, Task Manager, Desktop, Secondary Bar$\r$\n- Launcher, Quick Settings, Alt+Tab, Schowek (Win+V), Zrzut (PrtSc)$\r$\n- Kalendarz, Powiadomienia, Siec, Audio, Pogoda, Uruchom (Win+R)$\r$\n- Notatnik, Przegladarka zdjec, Kalkulator, Menu zasilania, Shell"
!define MUI_FINISHPAGE_RUN "$INSTDIR\ferris-bar.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Uruchom ${APP_NAME} teraz"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${SRC_DIR}\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Polish"
!insertmacro MUI_LANGUAGE "English"

; ============================================================================
; Sections
; ============================================================================
Section "!${APP_NAME} Core (wymagane)" SecCore
  SectionIn RO
  SetOutPath "$INSTDIR"

  ; Stop running instances cleanly before overwriting
  nsExec::ExecToLog 'taskkill /F /IM ferris-watchdog.exe'
  nsExec::ExecToLog 'taskkill /F /IM ferris-secbar.exe'
  nsExec::ExecToLog 'taskkill /F /IM ferris-desktop.exe'
  nsExec::ExecToLog 'taskkill /F /IM ferris-bar.exe'
  nsExec::ExecToLog 'taskkill /F /IM FerrisBar.exe'

  ; Native Rust Suite
  File "${SRC_DIR}\ferris-bar.exe"
  File "${SRC_DIR}\ferris_core.dll"
  File "${SRC_DIR}\ferris-desktop.exe"
  File "${SRC_DIR}\ferris-secbar.exe"
  File "${SRC_DIR}\ferris-watchdog.exe"
  File "${SRC_DIR}\ferris-launcher.exe"
  File "${SRC_DIR}\ferris-files.exe"
  File "${SRC_DIR}\ferris-settings.exe"
  File "${SRC_DIR}\ferris-taskmgr.exe"
  File "${SRC_DIR}\ferris-quicksettings.exe"
  File "${SRC_DIR}\ferris-alttab.exe"
  File "${SRC_DIR}\ferris-clip-ui.exe"
  File "${SRC_DIR}\ferris-audio.exe"
  File "${SRC_DIR}\ferris-network.exe"
  File "${SRC_DIR}\ferris-weather.exe"
  File "${SRC_DIR}\ferris-calendar.exe"
  File "${SRC_DIR}\ferris-notifs.exe"
  File "${SRC_DIR}\ferris-shot.exe"
  File "${SRC_DIR}\ferris-power.exe"
  File "${SRC_DIR}\ferris-run.exe"
  File "${SRC_DIR}\ferris-calc.exe"
  File "${SRC_DIR}\ferris-note.exe"
  File "${SRC_DIR}\ferris-view.exe"
  File "${SRC_DIR}\ferris-sh.exe"
  File /nonfatal "${SRC_DIR}\ferrisfetch.exe"
  File /nonfatal "${SRC_DIR}\tokferris.exe"
  File /nonfatal "${SRC_DIR}\ferris-copy.exe"
  File /nonfatal "${SRC_DIR}\ferris-props.exe"
  File /nonfatal "${SRC_DIR}\ferris-picker.exe"
  File /nonfatal "${SRC_DIR}\ferris-elevate.exe"
  File /nonfatal "${SRC_DIR}\ferris-hash.exe"
  File /nonfatal "${SRC_DIR}\ferris-zip.exe"
  File /nonfatal "${SRC_DIR}\ferris-du.exe"
  File /nonfatal "${SRC_DIR}\ferris-find.exe"
  File /nonfatal "${SRC_DIR}\ferris-bench.exe"

  ; Include new native tools
  File /nonfatal "${SRC_DIR}\ferris-openwith.exe"
  File /nonfatal "${SRC_DIR}\ferris-picker-hook.exe"
  File /nonfatal "${SRC_DIR}\ferris-play.exe"
  ; Assets & helper scripts
  File /nonfatal "${SRC_DIR}\ferris.png"
  File "${SRC_DIR}\LICENSE"
  File /nonfatal "${SRC_DIR}\config.ini"
  File /nonfatal "${SRC_DIR}\lang.ini"
  File /nonfatal "${SRC_DIR}\disable-ms-telemetry.ps1"
  File /nonfatal "${SRC_DIR}\set-default-shell.ps1"
  File /nonfatal "${SRC_DIR}\restore-taskbar.ps1"
  File /nonfatal "${SRC_DIR}\backup-ferris.ps1"
  File /nonfatal "${SRC_DIR}\ferris-profile.ps1"
  File /nonfatal "${SRC_DIR}\README.md"
  File /nonfatal "${SRC_DIR}\UNDO.md"

  ; Start Menu shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Ferris Files.lnk" "$INSTDIR\ferris-files.exe"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Ustawienia FerrisShell.lnk" "$INSTDIR\ferris-settings.exe"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Menedzer zadan.lnk" "$INSTDIR\ferris-taskmgr.exe"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Ferris Shell.lnk" "$INSTDIR\ferris-sh.exe"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Ferris Note.lnk" "$INSTDIR\ferris-note.exe"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Ferris View.lnk" "$INSTDIR\ferris-view.exe"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Ferris Calc.lnk" "$INSTDIR\ferris-calc.exe"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Odinstaluj ${APP_NAME}.lnk" "$INSTDIR\uninstall.exe"

  ; Uninstaller & Add/Remove Programs
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "${UNINST_REG_KEY}" "DisplayName" "${APP_NAME} ${APP_VERSION}"
  WriteRegStr HKLM "${UNINST_REG_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "${UNINST_REG_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKLM "${UNINST_REG_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_REG_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${UNINST_REG_KEY}" "DisplayIcon" "$INSTDIR\ferris-settings.exe"
  WriteRegDWORD HKLM "${UNINST_REG_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_REG_KEY}" "NoRepair" 1
SectionEnd

Section "Autostart jako Administrator (Harmonogram zadan)" SecAutostart
  ${If} ${FileExists} "$INSTDIR\ferris-bar.exe"
    nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -Command "Register-ScheduledTask -TaskName FerrisBar -Action (New-ScheduledTaskAction -Execute \"$INSTDIR\ferris-bar.exe\") -Trigger (New-ScheduledTaskTrigger -AtLogOn) -Principal (New-ScheduledTaskPrincipal -UserId $$env:USERNAME -RunLevel Highest) -Force"'
  ${Else}
    nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -Command "Register-ScheduledTask -TaskName FerrisBar -Action (New-ScheduledTaskAction -Execute \"$INSTDIR\FerrisBar.exe\") -Trigger (New-ScheduledTaskTrigger -AtLogOn) -Principal (New-ScheduledTaskPrincipal -UserId $$env:USERNAME -RunLevel Highest) -Force"'
  ${EndIf}
SectionEnd

Section /o "Ustaw jako domyslna powloke (HKCU Winlogon\Shell)" SecDefaultShell
  ${If} ${FileExists} "$INSTDIR\ferris-bar.exe"
    WriteRegStr HKCU "Software\Microsoft\Windows NT\CurrentVersion\Winlogon" "Shell" '"$INSTDIR\ferris-bar.exe"'
  ${Else}
    WriteRegStr HKCU "Software\Microsoft\Windows NT\CurrentVersion\Winlogon" "Shell" '"$INSTDIR\FerrisBar.exe"'
  ${EndIf}
SectionEnd

Section /o "Ogranicz telemetrie Microsoftu (odwracalne)" SecPrivacy
  nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\disable-ms-telemetry.ps1" -Apply'
SectionEnd

Section "Zamien skojarzenia i przypiete apki na Ferris (Rust)" SecReplacePins
  ; Per-user HKCU associations: text/code -> ferris-note.exe, images -> ferris-view.exe
  WriteRegStr HKCU "Software\Classes\FerrisShell.Note\shell\open\command" "" '"$INSTDIR\ferris-note.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\FerrisShell.Note\DefaultIcon" "" "C:\Windows\System32\notepad.exe,0"
  WriteRegStr HKCU "Software\Classes\FerrisShell.View\shell\open\command" "" '"$INSTDIR\ferris-view.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\FerrisShell.View\DefaultIcon" "" "C:\Windows\System32\imageres.dll,67"

  WriteRegStr HKCU "Software\Classes\.txt\OpenWithProgids" "FerrisShell.Note" ""
  WriteRegStr HKCU "Software\Classes\.md\OpenWithProgids" "FerrisShell.Note" ""
  WriteRegStr HKCU "Software\Classes\.rs\OpenWithProgids" "FerrisShell.Note" ""
  WriteRegStr HKCU "Software\Classes\.log\OpenWithProgids" "FerrisShell.Note" ""
  WriteRegStr HKCU "Software\Classes\.json\OpenWithProgids" "FerrisShell.Note" ""
  WriteRegStr HKCU "Software\Classes\.toml\OpenWithProgids" "FerrisShell.Note" ""
  WriteRegStr HKCU "Software\Classes\.ini\OpenWithProgids" "FerrisShell.Note" ""
  WriteRegStr HKCU "Software\Classes\.ps1\OpenWithProgids" "FerrisShell.Note" ""

  WriteRegStr HKCU "Software\Classes\.png\OpenWithProgids" "FerrisShell.View" ""
  WriteRegStr HKCU "Software\Classes\.jpg\OpenWithProgids" "FerrisShell.View" ""
  WriteRegStr HKCU "Software\Classes\.jpeg\OpenWithProgids" "FerrisShell.View" ""
  WriteRegStr HKCU "Software\Classes\.bmp\OpenWithProgids" "FerrisShell.View" ""
  WriteRegStr HKCU "Software\Classes\.gif\OpenWithProgids" "FerrisShell.View" ""
  WriteRegStr HKCU "Software\Classes\.tiff\OpenWithProgids" "FerrisShell.View" ""

  ; Replace pinned Explorer taskbar shortcut with Ferris Files (keeping original Explorer icon)
  CreateShortCut "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\Ferris Files.lnk" "$INSTDIR\ferris-files.exe" "" "C:\Windows\explorer.exe" 0
  ${If} ${FileExists} "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\File Explorer.lnk"
    Rename "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\File Explorer.lnk" "$INSTDIR\File Explorer.lnk.bak"
  ${EndIf}
SectionEnd

; ============================================================================
; Uninstaller (safe restoration of Windows explorer.exe!)
; ============================================================================
Section "Uninstall"
  nsExec::ExecToLog 'taskkill /F /IM ferris-watchdog.exe'
  nsExec::ExecToLog 'taskkill /F /IM ferris-secbar.exe'
  nsExec::ExecToLog 'taskkill /F /IM ferris-desktop.exe'
  nsExec::ExecToLog 'taskkill /F /IM ferris-bar.exe'
  nsExec::ExecToLog 'taskkill /F /IM FerrisBar.exe'

  ; Always restore default Windows shell on uninstall
  DeleteRegValue HKCU "Software\Microsoft\Windows NT\CurrentVersion\Winlogon" "Shell"
  nsExec::ExecToLog 'schtasks /Delete /TN FerrisBar /F'

  ; Restore backed-up Explorer taskbar pin & remove HKCU ProgIDs
  ${If} ${FileExists} "$INSTDIR\File Explorer.lnk.bak"
    Rename "$INSTDIR\File Explorer.lnk.bak" "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\File Explorer.lnk"
  ${EndIf}
  Delete "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\Ferris Files.lnk"
  DeleteRegKey HKCU "Software\Classes\FerrisShell.Note"
  DeleteRegKey HKCU "Software\Classes\FerrisShell.View"

  ; Remove shortcuts
  RMDir /r "$SMPROGRAMS\${APP_NAME}"
  DeleteRegKey HKLM "${UNINST_REG_KEY}"

  ; Remove installed binaries (leave user backup archives untouched)
  Delete "$INSTDIR\*.exe"
  Delete "$INSTDIR\*.dll"
  Delete "$INSTDIR\*.ps1"
  Delete "$INSTDIR\*.png"
  Delete "$INSTDIR\*.md"
  RMDir "$INSTDIR"

  ; Bring back Windows Explorer cleanly
  Exec "explorer.exe"
SectionEnd
