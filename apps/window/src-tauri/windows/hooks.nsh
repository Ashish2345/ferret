; Ferret installer hooks (Tauri NSIS).
; The app adds these Windows switches itself when the user turns them on (Settings →
; Windows). Uninstalling takes them away again, but an update (which runs the
; uninstaller with /UPDATE) keeps them.

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Ferret"
    DeleteRegKey HKCU "Software\Classes\Directory\shell\Ferret"
    DeleteRegKey HKCU "Software\Classes\Directory\Background\shell\Ferret"
    DeleteRegKey HKCU "Software\Classes\Drive\shell\Ferret"
    Delete "$DESKTOP\Ferret.lnk"
    Delete "$APPDATA\Microsoft\Windows\Start Menu\Programs\Ferret.lnk"
  ${EndIf}
!macroend

; "Delete the application data" also removes Ferret's index, undo log and settings,
; which live in %LOCALAPPDATA%\Ferret rather than under the bundle id.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RMDir /r "$LOCALAPPDATA\Ferret"
  ${EndIf}
!macroend
