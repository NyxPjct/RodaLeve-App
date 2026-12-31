; O programa se chamava RodaLeve até a 0.6.0, com outra pasta e outros atalhos. Os ajustes da pessoa ficam em
; ${BUNDLEID}, que não mudou.
Var OldDir

; Onde a pessoa tinha um atalho para o velho, passa a ter um para o novo.
!macro SwapShortcut folder name
  !insertmacro IsShortcutTarget "${folder}\RodaLeve.lnk" "$OldDir\RodaLeve.exe"
  Pop $0
  ${If} $0 = 1
    ${If} "${name}" != "RodaLeve"
      Delete "${folder}\RodaLeve.lnk"
    ${EndIf}
    CreateShortcut "${folder}\${name}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "${folder}\${name}.lnk"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $OldDir HKCU "${WINDOWSUNINSTKEY}\RodaLeve" "UninstallString"
  ${If} $OldDir != ""
    ; Sem as aspas em volta.
    StrCpy $OldDir $OldDir -1 1
    ${GetParent} $OldDir $OldDir
    !insertmacro CheckIfAppIsRunning "$OldDir\RodaLeve.exe" "RodaLeve"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; A versão anterior pode ter sido fechada no meio de um jogo: solta o que ficou segurado.
  ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --solta 0 "$LOCALAPPDATA\${BUNDLEID}\jogos"'
  ${If} $OldDir != ""
    !insertmacro SwapShortcut "$SMPROGRAMS" "${PRODUCTNAME}"
    !insertmacro SwapShortcut "$DESKTOP" "${PRODUCTNAME}"
    ; Apagado ou com outro nome, ele sairia da barra de tarefas.
    !insertmacro SwapShortcut "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar" "RodaLeve"
    ; O programa também arruma isto quando abre, mas a pessoa pode reiniciar o PC antes.
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RodaLeve"
    ${If} $0 == '"$OldDir\RodaLeve.exe" --vigia'
      WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RodaLeve" '"$INSTDIR\${MAINBINARYNAME}.exe" --vigia'
    ${EndIf}
    Delete "$OldDir\RodaLeve.exe"
    ${If} $OldDir != $INSTDIR
      Delete "$OldDir\WebView2Loader.dll"
      Delete "$OldDir\uninstall.exe"
      RMDir "$OldDir"
    ${EndIf}
    DeleteRegKey HKCU "${WINDOWSUNINSTKEY}\RodaLeve"
    DeleteRegKey HKCU "${MANUKEY}\RodaLeve"
  ${EndIf}
!macroend

; Sem o programa não há mais como desfazer, então é agora.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
    MessageBox MB_YESNO|MB_ICONQUESTION "Voltar o Windows e os jogos ao que eram antes do ${PRODUCTNAME}?$\n$\nEscolha Não só se for instalar outra versão dele agora." /SD IDYES IDNO undo_done
    undo:
    ClearErrors
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --desfaz' $0
    IfErrors undo_done
    IntCmp $0 0 undo_done
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Nem tudo voltou ao que era. Se algum jogo estiver aberto, feche e tente de novo." /SD IDCANCEL IDRETRY undo
    undo_done:
  ${EndIf}
!macroend

; O vigia abre com o Windows. Sem o programa, este registro não serve para nada.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RodaLeve"
  ${EndIf}
!macroend
