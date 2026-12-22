!macro NSIS_HOOK_PREINSTALL
  ; Подоконник: сначала закрываем по-хорошему — служба возвращает панель задач Windows и обои.
  ; Если сразу убить (taskkill /F), панель Windows остаётся спрятанной до перезагрузки.
  IfFileExists "$INSTDIR\slu-service.exe" 0 podokonnik_soft_stop_done
    DetailPrint 'Exec: slu-service.exe stop'
    nsExec::Exec '"$INSTDIR\slu-service.exe" stop'
    Pop $0
    Sleep 2000
  podokonnik_soft_stop_done:

  StrCpy $1 "taskkill.exe /F /T /IM slu-service.exe"
  DetailPrint 'Exec: $1'
  nsExec::Exec $1
  Pop $0

  StrCpy $1 "taskkill.exe /F /T /IM seelen-ui.exe"
  DetailPrint 'Exec: $1'
  nsExec::Exec $1
  Pop $0

  ; Подоконник: процессы (и их окна WebView2) гаснут не мгновенно. Если сразу удалить static, пока они
  ; держат файлы, папка остаётся «на удалении» и новые файлы в неё не пишутся — программа потом
  ; ругается на целостность файлов. Ждём и удаляем ещё раз, если что-то осталось.
  Sleep 2500

  ; Clean static folder to remove assets from previous versions
  DetailPrint 'Cleaning static folder from previous installation...'
  RMDir /r "$INSTDIR\static"
  IfFileExists "$INSTDIR\static\*.*" 0 podokonnik_static_clean
    Sleep 3000
    RMDir /r "$INSTDIR\static"
  podokonnik_static_clean:
  Sleep 500

  DetailPrint 'Cleaning webview2 runtime from previous installation...'
  RMDir /r "$INSTDIR\runtime"

  File /a "${__FILEDIR__}\..\..\sluhk.dll"
  ; Подоконник: помощник сброса — возвращает курсоры, значки и тему панели, которые ставил Подоконник 5.x
  File /a "${__FILEDIR__}\..\..\podokonnik-restore.exe"
  File /a "${__FILEDIR__}\..\..\SHA256SUMS"
  File /a "${__FILEDIR__}\..\..\SHA256SUMS.sig"

  ; Include PDB file only for nightly builds
  ${StrLoc} $0 "${VERSION}" "nightly" ">"
  ${If} $0 != ""
    File /a "${__FILEDIR__}\..\..\seelen_ui.pdb"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Install the service
  DetailPrint 'Exec: slu-service.exe install'
  nsExec::Exec '"$INSTDIR\slu-service.exe" install'
  Pop $0
  ; Refresh file associations icons
  !insertmacro UPDATEFILEASSOC
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Gracefully stop the service
  DetailPrint 'Exec: slu-service.exe stop'
  nsExec::Exec '"$INSTDIR\slu-service.exe" stop'
  Pop $0
  ; Remove the service
  DetailPrint 'Exec: slu-service.exe uninstall'
  nsExec::Exec '"$INSTDIR\slu-service.exe" uninstall'
  Pop $0
  ; Подоконник: добиваем всё, что осталось, — иначе служба через минуту снова запускала программу,
  ; а занятые файлы не удалялись («удалил, а через 5 минут опять появился»)
  Sleep 1500
  nsExec::Exec "taskkill.exe /F /T /IM slu-service.exe"
  Pop $0
  nsExec::Exec "taskkill.exe /F /T /IM seelen-ui.exe"
  Pop $0
  Sleep 1500
  ; Подоконник 6.1.4: служба и программа закрыты. Если штатная панель задач Windows осталась спрятанной
  ; (служба не была запущена, не успела вернуть панель или её закрыли силой) — возвращаем её здесь,
  ; иначе после удаления Windows оставалась без панели задач
  DetailPrint 'Podokonnik: restoring the Windows taskbar'
  nsExec::Exec '"$INSTDIR\slu-service.exe" restore-taskbar'
  Pop $0
  ; Подоконник 6.1.4: вернуть цвет выделения Windows (если меняли в «Окнах»)
  IfFileExists "$INSTDIR\seelen-ui.exe" 0 +2
    ExecWait '"$INSTDIR\seelen-ui.exe" --pk-restore-colors'
  ; Подоконник: при удалении вернуть Windows как было — курсоры, тему панели задач и «Пуска», значки
  IfFileExists "$INSTDIR\podokonnik-restore.exe" 0 podokonnik_restore_done
    DetailPrint 'Podokonnik: restoring cursors, taskbar theme and icons'
    ExecWait '"$INSTDIR\podokonnik-restore.exe" --restore-cursors'
    ExecWait '"$INSTDIR\podokonnik-restore.exe" --restore-theme'
    ExecWait '"$INSTDIR\podokonnik-restore.exe" --restore-icons'
  podokonnik_restore_done:
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\sluhk.dll"
  Delete "$INSTDIR\podokonnik-restore.exe"
  Delete "$INSTDIR\SHA256SUMS"
  Delete "$INSTDIR\SHA256SUMS.sig"
  Delete "$INSTDIR\seelen_ui.pdb"

  ; Refresh file associations icons
  !insertmacro UPDATEFILEASSOC
!macroend