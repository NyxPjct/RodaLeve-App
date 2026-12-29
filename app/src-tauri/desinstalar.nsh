; O vigia abre com o Windows. Sem o programa, este registro não serve para nada.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RodaLeve"
  ${EndIf}
!macroend
