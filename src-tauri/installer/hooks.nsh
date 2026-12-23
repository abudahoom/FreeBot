; Keep all chats unless the interactive uninstaller checkbox is checked.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode != 1
  ${AndIf} $PassiveMode != 1
  ${AndIfNot} ${Silent}
  ${AndIf} $DeleteAppDataCheckboxState = 1
    Push $0
    System::Call 'kernel32::GetFileAttributesW(w "$APPDATA\FreeBot") i .r0'
    IntOp $0 $0 & 0x400
    ${If} $0 = 0
      Delete "$APPDATA\FreeBot\freebot.db"
      Delete "$APPDATA\FreeBot\freebot.db-wal"
      Delete "$APPDATA\FreeBot\freebot.db-shm"
      Delete "$APPDATA\FreeBot\freebot.db-journal"
      RMDir "$APPDATA\FreeBot"
    ${EndIf}
    Pop $0
  ${EndIf}
!macroend
