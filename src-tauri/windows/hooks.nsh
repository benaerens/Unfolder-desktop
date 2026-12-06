; Papercraft Unfolder — NSIS installer hook.
;
; Goal: let the user choose, with checkboxes, whether .pdo and .pap files open in
; this app when double-clicked. Tauri's `fileAssociations` registers both types
; UNCONDITIONALLY during Section Install (so macOS/Linux keep working and Windows is
; associated by default). This hook adds a checkbox page to the installer and, in the
; POSTINSTALL hook (which runs AFTER Tauri has written the associations), removes the
; association for any type the user left UNticked.
;
; Fail-safe by design: if the custom page never runs for any reason, the checkbox
; variables stay empty, nothing is removed, and the app simply stays associated with
; both types — i.e. it degrades to Tauri's default behaviour, never to a broken state.
;
; This file is `!include`d near the top of Tauri's installer.nsi, at the top level,
; so the `Page custom` directive below is appended to the wizard's page list. It can
; only rely on things defined before the include point, so it references no Tauri
; ${DEFINE}s at page-declaration time. The installer is per-user (installMode
; "currentUser"), so associations live under HKCU\Software\Classes.

!include "nsDialogs.nsh"
!include "LogicLib.nsh"

Var PcAssocPdo      ; "1" ticked, "0" unticked, "" page never shown
Var PcAssocPap
Var PcHwndPdo
Var PcHwndPap

; ---- Custom wizard page: file-association checkboxes -------------------------------
Function PcAssocPageCreate
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}

  ${NSD_CreateLabel} 0 0 100% 34u "Choose which papercraft files should open in Papercraft Unfolder when you double-click them. You can change this later in Windows at any time."
  Pop $1

  ${NSD_CreateCheckbox} 0 40u 100% 12u ".pdo  —  Pepakura models"
  Pop $PcHwndPdo
  ${NSD_SetState} $PcHwndPdo 1

  ${NSD_CreateCheckbox} 0 56u 100% 12u ".pap  —  Papercraft Unfolder projects"
  Pop $PcHwndPap
  ${NSD_SetState} $PcHwndPap 1

  nsDialogs::Show
FunctionEnd

Function PcAssocPageLeave
  ${NSD_GetState} $PcHwndPdo $PcAssocPdo
  ${NSD_GetState} $PcHwndPap $PcAssocPap
FunctionEnd

Page custom PcAssocPageCreate PcAssocPageLeave

; ---- Hooks -------------------------------------------------------------------------
!macro NSIS_HOOK_POSTINSTALL
  ; Tauri has just written the .pdo/.pap associations. Drop the ones left unticked.
  ; An empty var (page never shown) is treated as "keep", so the default is both-on.
  ${If} $PcAssocPdo == 0
    DeleteRegKey HKCU "Software\Classes\.pdo"
  ${EndIf}
  ${If} $PcAssocPap == 0
    DeleteRegKey HKCU "Software\Classes\.pap"
  ${EndIf}
  ; Tell the shell the associations changed so Explorer refreshes its icons/handlers.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
!macroend
