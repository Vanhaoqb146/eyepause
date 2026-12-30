!macro NSIS_HOOK_POSTINSTALL
  ; Older uninstallers removed the Run value even during an update.
  ClearErrors
  ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --restore-autostart'
  ${If} ${Errors}
    DetailPrint "EyePause could not restore Windows startup. Check the setting in EyePause."
    ClearErrors
  ${EndIf}
!macroend
