; A versão anterior pode ter sido fechada no meio de um jogo: solta o que ficou segurado.
!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --solta 0 "$LOCALAPPDATA\${BUNDLEID}\jogos"'
!macroend

; Sem o programa não há mais como desfazer, então é agora.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
    MessageBox MB_YESNO|MB_ICONQUESTION "Voltar o Windows e os jogos ao que eram antes do RodaLeve?$\n$\nEscolha Não só se for instalar outra versão dele agora." /SD IDYES IDNO rodaleve_pronto
    rodaleve_desfaz:
    ClearErrors
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --desfaz' $0
    IfErrors rodaleve_pronto
    IntCmp $0 0 rodaleve_pronto
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Nem tudo voltou ao que era. Se algum jogo estiver aberto, feche e tente de novo." /SD IDCANCEL IDRETRY rodaleve_desfaz
    rodaleve_pronto:
  ${EndIf}
!macroend

; O vigia abre com o Windows. Sem o programa, este registro não serve para nada.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RodaLeve"
  ${EndIf}
!macroend
