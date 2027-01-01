; O programa se chamava RodaLeve até a 0.6.0, e Smoth RunVoice na 0.7.0, com outras pastas e outros atalhos. Os
; ajustes da pessoa ficam em ${BUNDLEID}, que não mudou.
Var OldRoda
Var OldSmoth

; O instalador segue a língua do Windows, a mesma que o programa usa na primeira vez.
!macro Say where pt en
  ${If} $LANGUAGE = 1046
    StrCpy ${where} "${pt}"
  ${Else}
    StrCpy ${where} "${en}"
  ${EndIf}
!macroend

!macro FindOld where name
  ReadRegStr ${where} HKCU "${WINDOWSUNINSTKEY}\${name}" "UninstallString"
  ${If} ${where} != ""
    ; Sem as aspas em volta.
    StrCpy ${where} ${where} -1 1
    ${GetParent} ${where} ${where}
  ${EndIf}
!macroend

; Os programas velhos mexiam no Windows e nos jogos, e só eles sabem desfazer.
!macro UndoOld where exe name
  ${If} ${where} != ""
  ${AndIf} ${FileExists} "${where}\${exe}"
    !insertmacro CheckIfAppIsRunning "${where}\${exe}" "${name}"
    !insertmacro Say $0 "Desfazendo o Modo Monstro..." "Undoing Modo Monstro..."
    DetailPrint $0
    ClearErrors
    ExecWait '"${where}\${exe}" --desfaz' $0
    ${If} ${Errors}
      StrCpy $0 1
    ${EndIf}
    ${If} $0 = 0
      ${IfNot} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\voz.json"
        Rename "$LOCALAPPDATA\${BUNDLEID}\jogos\voz.json" "$LOCALAPPDATA\${BUNDLEID}\voz.json"
      ${EndIf}
      RMDir /r "$LOCALAPPDATA\${BUNDLEID}\jogos"
    ${Else}
      ; Um jogo aberto não deixa. O SmoothVoicer guarda o velho e tenta de novo depois.
      CreateDirectory "$LOCALAPPDATA\${BUNDLEID}"
      CopyFiles /SILENT "${where}\${exe}" "$LOCALAPPDATA\${BUNDLEID}\antigo.exe"
    ${EndIf}
  ${EndIf}
!macroend

; Onde a pessoa tinha um atalho para um programa velho, passa a ter um para este.
!macro SwapShortcut folder old new where exe
  ${If} ${where} != ""
    !insertmacro IsShortcutTarget "${folder}\${old}.lnk" "${where}\${exe}"
    Pop $0
    ${If} $0 = 1
      ${If} "${new}" != "${old}"
        Delete "${folder}\${old}.lnk"
      ${EndIf}
      CreateShortcut "${folder}\${new}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      !insertmacro SetLnkAppUserModelId "${folder}\${new}.lnk"
    ${EndIf}
  ${EndIf}
!macroend

!macro RemoveOld where exe name
  ${If} ${where} != ""
    ; O segundo programa do velho ainda pode estar terminando.
    StrCpy $1 0
    ${Do}
      ClearErrors
      Delete "${where}\${exe}"
      ${IfNot} ${Errors}
        ${ExitDo}
      ${EndIf}
      Sleep 500
      IntOp $1 $1 + 1
    ${LoopUntil} $1 = 20
    ${If} ${where} != $INSTDIR
      Delete "${where}\WebView2Loader.dll"
      Delete "${where}\uninstall.exe"
      RMDir "${where}"
    ${EndIf}
    DeleteRegKey HKCU "${WINDOWSUNINSTKEY}\${name}"
    DeleteRegKey HKCU "${MANUKEY}\${name}"
  ${EndIf}
  ; O que abria o velho com o Windows.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${name}"
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro FindOld $OldRoda "RodaLeve"
  !insertmacro FindOld $OldSmoth "Smoth RunVoice"
  ; O segundo sabe desfazer o que o primeiro fez.
  ${If} $OldSmoth != ""
    !insertmacro UndoOld $OldSmoth "SmothRunVoice.exe" "Smoth RunVoice"
  ${Else}
    !insertmacro UndoOld $OldRoda "RodaLeve.exe" "RodaLeve"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; A versão anterior pode ter sido fechada com a voz ligada: devolve o microfone de verdade.
  ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --devolve 0 "$LOCALAPPDATA\${BUNDLEID}"'

  !insertmacro SwapShortcut "$SMPROGRAMS" "RodaLeve" "${PRODUCTNAME}" $OldRoda "RodaLeve.exe"
  !insertmacro SwapShortcut "$DESKTOP" "RodaLeve" "${PRODUCTNAME}" $OldRoda "RodaLeve.exe"
  !insertmacro SwapShortcut "$SMPROGRAMS" "Smoth RunVoice" "${PRODUCTNAME}" $OldSmoth "SmothRunVoice.exe"
  !insertmacro SwapShortcut "$DESKTOP" "Smoth RunVoice" "${PRODUCTNAME}" $OldSmoth "SmothRunVoice.exe"
  ; Apagado ou com outro nome, o atalho sairia da barra de tarefas. Quem veio da 0.6.0 para a 0.7.0 tem o primeiro
  ; nome indo para o segundo programa.
  !define TASKBAR "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
  !insertmacro SwapShortcut "${TASKBAR}" "RodaLeve" "RodaLeve" $OldRoda "RodaLeve.exe"
  !insertmacro SwapShortcut "${TASKBAR}" "RodaLeve" "RodaLeve" $OldSmoth "SmothRunVoice.exe"
  !insertmacro SwapShortcut "${TASKBAR}" "Smoth RunVoice" "Smoth RunVoice" $OldSmoth "SmothRunVoice.exe"

  !insertmacro RemoveOld $OldRoda "RodaLeve.exe" "RodaLeve"
  !insertmacro RemoveOld $OldSmoth "SmothRunVoice.exe" "Smoth RunVoice"
!macroend

; Sem o programa, o microfone virtual não fala com ninguém: o de verdade tem que voltar agora.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
    undo:
    ClearErrors
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --desfaz' $0
    IfErrors undo_done
    IntCmp $0 0 undo_done
    !insertmacro Say $0 "Nem tudo voltou ao que era. Se algum jogo estiver aberto, feche e tente de novo." "Not everything is back to how it was. If a game is open, close it and try again."
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION $0 /SD IDCANCEL IDRETRY undo
    undo_done:
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
  ${EndIf}
!macroend
