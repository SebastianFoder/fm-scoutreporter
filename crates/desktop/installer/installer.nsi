; Scout Reporter for Windows (native): the NSIS installer. Per user, no admin.
;
; Built by build.ps1 (see README.md), which passes the version and the files as defines. It also
; takes over an Electron install of Scout Reporter in place, so the Electron app's Update button
; lands on the native app: same folder (from the registry), same exe name, the same uninstall entry
; rewritten, the same shortcuts, and the user data folder (%APPDATA%\Scout Reporter) never touched.
;
; Command line, as the updaters pass it (any order, unknown arguments are ignored):
;   /S            no wizard
;   --updated     an update: keep the shortcuts as they are (a deleted desktop shortcut stays deleted)
;   --force-run   start the app when done
;   /D=<folder>   install there (last argument, no quotes), else the existing install, else the default
;
; The TEST variant (build.ps1 -Test) overrides the GUID, names, folders and the app's user data
; folder, so tests never touch the real install.

Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!include WordFunc.nsh

; From build.ps1.
!ifndef VERSION | VERSION_NUMERIC | APP_EXE_SRC | ROOT | OUT_FILE | WIZARD_BMP
  !error "Build with build.ps1 (it passes VERSION, VERSION_NUMERIC, APP_EXE_SRC, ROOT, OUT_FILE and WIZARD_BMP)."
!endif

; electron-builder's names for the Electron install (UUIDv5 of the appId, see README.md).
!define REAL_GUID "e79eedab-bbdb-5b85-acf3-cafd45bedd4b"
!define /ifndef APP_GUID "${REAL_GUID}"
!define /ifndef APP_ID "com.sebastianfoder.scoutreporter"
!define /ifndef PRODUCT_NAME "Scout Reporter"
!define /ifndef SHORTCUT_NAME "Scout Reporter"
!define /ifndef INSTALL_FOLDER_NAME "Scout Reporter"
; Where electron-builder kept a copy of the last Electron installer (about 330 MB).
!define /ifndef UPDATER_CACHE "$LOCALAPPDATA\@scoutreporterdesktop-updater"
; How long an update waits for the old app to close before ending it.
!define /ifndef WAIT_SECONDS 30

!define APP_EXE "Scout Reporter.exe"
!define UNINSTALL_EXE "Uninstall Scout Reporter.exe"
!define PUBLISHER "Sebastian Foder"
!define DESCRIPTION "Scout Reporter for Windows: scouting reports from your Football Manager save."
!define INSTALL_KEY "Software\${APP_GUID}"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_GUID}"

!ifdef TEST
  ; The test variant starts the app with its own data folder and must never meet the real install.
  !if "${APP_GUID}" == "${REAL_GUID}"
    !error "The TEST variant needs its own APP_GUID."
  !endif
  !ifndef TEST_USER_DATA | INSTALL_PARENT
    !error "The TEST variant needs TEST_USER_DATA and INSTALL_PARENT."
  !endif
  !define APP_ARGS '--user-data-dir="${TEST_USER_DATA}"'
!else
  !define APP_ARGS ""
!endif

Name "${PRODUCT_NAME}"
OutFile "${OUT_FILE}"
BrandingText "${PRODUCT_NAME} ${VERSION}"
ShowInstDetails nevershow
ShowUninstDetails nevershow

VIProductVersion "${VERSION_NUMERIC}"
VIAddVersionKey "ProductName" "${PRODUCT_NAME}"
VIAddVersionKey "FileDescription" "${PRODUCT_NAME} Setup"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "MIT licence"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!define MUI_ICON "${ROOT}\apps\desktop\build\icon.ico"
!define MUI_UNICON "${ROOT}\apps\desktop\build\icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${WIZARD_BMP}"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "${WIZARD_BMP}"
!define MUI_ABORTWARNING

Var Updated
Var ForceRun
Var NoDesktopShortcut
Var KeepShortcuts
Var OldShortcutName

; Pages. An update (--updated) skips the folder page, as electron-builder's did.
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfUpdated
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE DirectoryLeave
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfForceRun
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Start ${PRODUCT_NAME}"
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchApp
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

; ---------------------------------------------------------------------------------------------
; Shared by the installer and the uninstaller (NSIS wants "un." copies of functions).

!macro SHARED UN
  ; $R9 = 1 when $R7 contains $R8 (any case), else 0.
  Function ${UN}Contains
    Push $0
    Push $1
    Push $2
    StrLen $0 $R8
    StrCpy $1 0
    StrCpy $R9 0
    ${Do}
      StrCpy $2 $R7 $0 $1
      ${If} $2 == ""
        ${Break}
      ${EndIf}
      ${If} $2 == $R8
        StrCpy $R9 1
        ${Break}
      ${EndIf}
      IntOp $1 $1 + 1
    ${Loop}
    Pop $2
    Pop $1
    Pop $0
  FunctionEnd

  ; $R9 = 1 when the command line has the argument $R8 (a whole word, any case), else 0.
  Function ${UN}HasArg
    ${GetParameters} $R7
    StrCpy $R7 " $R7 "
    StrCpy $R8 " $R8 "
    Call ${UN}Contains
  FunctionEnd

  ; Processes whose exe is inside $INSTDIR: $R0 gets how many. With $R1 = 1 they are ended.
  ; Only this folder's processes: nothing else is looked at by name.
  Function ${UN}ProcsInDir
    Push $0
    Push $1
    Push $2
    Push $3
    Push $4
    Push $5
    Push $6
    Push $7
    Push $8
    Push $9
    StrCpy $R0 0
    GetFullPathName $5 "$INSTDIR"
    ${If} $5 == ""
      StrCpy $5 "$INSTDIR"
    ${EndIf}
    StrCpy $5 "$5\"
    StrLen $6 $5
    System::Call 'kernel32::GetCurrentProcessId() i .r9'
    System::Alloc 32768
    Pop $0
    System::Call 'kernel32::K32EnumProcesses(p r0, i 32768, *i 0 r1) i .r2'
    ${If} $2 <> 0
      IntOp $1 $1 / 4
      StrCpy $3 0
      ${DoWhile} $3 < $1
        IntOp $4 $3 * 4
        IntOp $4 $0 + $4
        System::Call '*$4(i .r7)'
        ${If} $7 <> 0
        ${AndIf} $7 <> $9
          ; PROCESS_QUERY_LIMITED_INFORMATION
          System::Call 'kernel32::OpenProcess(i 0x1000, i 0, i r7) p .r8'
          ${If} $8 <> 0
            System::Call 'kernel32::QueryFullProcessImageNameW(p r8, i 0, w .r2, *i ${NSIS_MAX_STRLEN}) i .r4'
            System::Call 'kernel32::CloseHandle(p r8)'
            ${If} $4 <> 0
              StrCpy $2 $2 $6
              ; StrCmp ignores case, as Windows paths do.
              ${If} $2 == $5
                IntOp $R0 $R0 + 1
                ${If} $R1 = 1
                  ; PROCESS_TERMINATE | SYNCHRONIZE
                  System::Call 'kernel32::OpenProcess(i 0x100001, i 0, i r7) p .r8'
                  ${If} $8 <> 0
                    System::Call 'kernel32::TerminateProcess(p r8, i 1)'
                    System::Call 'kernel32::WaitForSingleObject(p r8, i 5000)'
                    System::Call 'kernel32::CloseHandle(p r8)'
                  ${EndIf}
                ${EndIf}
              ${EndIf}
            ${EndIf}
          ${EndIf}
        ${EndIf}
        IntOp $3 $3 + 1
      ${Loop}
    ${EndIf}
    System::Free $0
    Pop $9
    Pop $8
    Pop $7
    Pop $6
    Pop $5
    Pop $4
    Pop $3
    Pop $2
    Pop $1
    Pop $0
  FunctionEnd

  ; Make sure nothing runs from $INSTDIR. An update's app closes by itself right after starting
  ; the installer (with its helper processes): wait for it, then end what is left. A wizard run
  ; asks first.
  Function ${UN}CloseApp
    Push $0
    StrCpy $R1 0
    Call ${UN}ProcsInDir
    ${If} $R0 > 0
      ${If} ${Silent}
      ${OrIf} $Updated == 1
        DetailPrint "Waiting for ${PRODUCT_NAME} to close"
        StrCpy $0 0
        ${DoWhile} $R0 > 0
          ${If} $0 >= ${WAIT_SECONDS}
            ${Break}
          ${EndIf}
          Sleep 1000
          Call ${UN}ProcsInDir
          IntOp $0 $0 + 1
        ${Loop}
      ${Else}
        MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "${PRODUCT_NAME} is running. Select OK to close it and continue, or Cancel to stop." IDOK close
        SetErrorLevel 2
        Quit
        close:
      ${EndIf}
    ${EndIf}
    StrCpy $0 0
    ${DoWhile} $R0 > 0
      ${If} $0 >= 3
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${PRODUCT_NAME} could not be closed. Close it, then select Retry." /SD IDCANCEL IDRETRY retry
        SetErrorLevel 2
        Quit
        retry:
        StrCpy $0 0
      ${EndIf}
      DetailPrint "Closing ${PRODUCT_NAME}"
      StrCpy $R1 1
      Call ${UN}ProcsInDir
      Sleep 500
      StrCpy $R1 0
      Call ${UN}ProcsInDir
      IntOp $0 $0 + 1
    ${Loop}
    Pop $0
  FunctionEnd
!macroend

!insertmacro SHARED ""
!insertmacro SHARED "un."

; ---------------------------------------------------------------------------------------------
; Installer

!define CLSID_ShellLink "{00021401-0000-0000-C000-000000000046}"
!define IID_IShellLinkW "{000214F9-0000-0000-C000-000000000046}"
!define IID_IPersistFile "{0000010b-0000-0000-C000-000000000046}"
!define IID_IPropertyStore "{886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99}"
; PKEY_AppUserModel_ID is this format id with property id 5.
!define FMTID_AppUserModel "{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}"

; Set the AppUserModelID of the shortcut $R0 to APP_ID, as electron-builder's WinShell::SetLnkAUMI,
; so the running app groups with the shortcut and its taskbar pin.
Function SetLnkAUMI
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  System::Call 'ole32::CoCreateInstance(g "${CLSID_ShellLink}", p 0, i 1, g "${IID_IShellLinkW}", *p .r0) i .r1'
  ${If} $1 = 0
    ; IUnknown::QueryInterface
    System::Call '$0->0(g "${IID_IPersistFile}", *p .r2) i .r1'
    ${If} $1 = 0
      ; IPersistFile::Load(file, STGM_READWRITE)
      System::Call '$2->5(w R0, i 2) i .r1'
      ${If} $1 = 0
        System::Call '$0->0(g "${IID_IPropertyStore}", *p .r3) i .r1'
        ${If} $1 = 0
          System::Call 'shlwapi::SHStrDupW(w "${APP_ID}", *p .r4) i'
          ; PROPERTYKEY, and a PROPVARIANT of type VT_LPWSTR (31)
          System::Call '*(&g16 "${FMTID_AppUserModel}", i 5) p .r5'
          System::Call '*(&i2 31, &i2 0, &i2 0, &i2 0, p r4, p 0) p .r6'
          ; IPropertyStore::SetValue, then Commit, then IPersistFile::Save(NULL, TRUE)
          System::Call '$3->6(p r5, p r6) i .r1'
          ${If} $1 = 0
            System::Call '$3->7() i .r1'
            System::Call '$2->6(p 0, i 1) i .r1'
          ${EndIf}
          ${If} $1 <> 0
            DetailPrint "Could not set the shortcut's app id ($1)"
          ${EndIf}
          System::Free $5
          System::Free $6
          System::Call 'ole32::CoTaskMemFree(p r4)'
          System::Call '$3->2()'
        ${EndIf}
      ${EndIf}
      System::Call '$2->2()'
    ${EndIf}
    System::Call '$0->2()'
  ${EndIf}
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

; Shortcut $R0 to the app.
Function CreateAppShortcut
  CreateShortCut "$R0" "$INSTDIR\${APP_EXE}" '${APP_ARGS}' "$INSTDIR\${APP_EXE}" 0 "" "" "${DESCRIPTION}"
  ClearErrors
  Call SetLnkAUMI
FunctionEnd

; Start the app, not elevated: when Setup itself was elevated through UAC ("Run as administrator"),
; Explorer starts it, as the signed-in user. (Without UAC there is nothing to drop.)
Function LaunchApp
  SetOutPath "$INSTDIR"
  StrCpy $3 0
  System::Call 'kernel32::GetCurrentProcess() p .r1'
  ; TOKEN_QUERY; TokenElevationType (18) is 2 (full) for an elevated UAC token.
  System::Call 'advapi32::OpenProcessToken(p r1, i 8, *p .r2) i .r0'
  ${If} $0 <> 0
    System::Call 'advapi32::GetTokenInformation(p r2, i 18, *i .r3, i 4, *i .r4) i'
    System::Call 'kernel32::CloseHandle(p r2)'
  ${EndIf}
  ${If} $3 = 2
    Exec '"$WINDIR\explorer.exe" "$INSTDIR\${APP_EXE}"'
  ${Else}
    Exec '"$INSTDIR\${APP_EXE}" ${APP_ARGS}'
  ${EndIf}
FunctionEnd

Function SkipIfUpdated
  ${If} $Updated == 1
    Abort
  ${EndIf}
FunctionEnd

Function SkipIfForceRun
  ${If} $ForceRun == 1
    Abort
  ${EndIf}
FunctionEnd

; A chosen folder that is not an install and not named after the app gets the app's folder in it
; (as electron-builder did), so Setup never fills or empties a general folder.
Function DirectoryLeave
  ${GetFileName} "$INSTDIR" $R7
  StrCpy $R8 "${INSTALL_FOLDER_NAME}"
  Call Contains
  ${If} $R9 == 0
  ${AndIfNot} ${FileExists} "$INSTDIR\${APP_EXE}"
    StrCpy $INSTDIR "$INSTDIR\${INSTALL_FOLDER_NAME}"
  ${EndIf}
FunctionEnd

!define FOLDERID_UserProgramFiles "{5CD7AEE2-2219-4A67-B85D-6C9CE15660CB}"

Function .onInit
  SetShellVarContext current

  System::Call 'kernel32::CreateMutexW(p 0, i 1, w "ScoutReporterSetup.${APP_GUID}") p .r0 ?e'
  Pop $1
  ${If} $1 = 183
    MessageBox MB_OK|MB_ICONEXCLAMATION "${PRODUCT_NAME} Setup is already running." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}

  StrCpy $R8 "--updated"
  Call HasArg
  StrCpy $Updated $R9
  StrCpy $R8 "--force-run"
  Call HasArg
  StrCpy $ForceRun $R9
  StrCpy $R8 "--no-desktop-shortcut"
  Call HasArg
  StrCpy $NoDesktopShortcut $R9

  ; /D=<folder> sets $INSTDIR before this runs; otherwise the existing install, else the default.
  ${If} $INSTDIR == ""
    ReadRegStr $INSTDIR HKCU "${INSTALL_KEY}" InstallLocation
  ${EndIf}
  ${If} $INSTDIR == ""
    ; An install without the folder value: the uninstaller's folder.
    ReadRegStr $0 HKCU "${UNINSTALL_KEY}" UninstallString
    ${If} $0 != ""
      StrCpy $1 $0 1
      ${If} $1 == '"'
        StrCpy $0 $0 "" 1
        ${WordFind} $0 '"' "+1" $0
      ${EndIf}
      ${GetParent} $0 $INSTDIR
    ${EndIf}
  ${EndIf}
  ${If} $INSTDIR == ""
    !ifdef INSTALL_PARENT
      StrCpy $INSTDIR "${INSTALL_PARENT}\${INSTALL_FOLDER_NAME}"
    !else
      ; The per-user programs folder (normally %LOCALAPPDATA%\Programs), as electron-builder.
      StrCpy $0 "$LOCALAPPDATA\Programs"
      System::Call 'shell32::SHGetKnownFolderPath(g "${FOLDERID_UserProgramFiles}", i 0x8000, p 0, *p .r2) i .r1'
      ${If} $1 = 0
        System::Call 'kernel32::lstrcpynW(w .r0, p r2, i ${NSIS_MAX_STRLEN}) p'
      ${EndIf}
      ${If} $2 <> 0
        System::Call 'ole32::CoTaskMemFree(p r2)'
      ${EndIf}
      StrCpy $INSTDIR "$0\${INSTALL_FOLDER_NAME}"
    !endif
  ${EndIf}

  !ifdef TEST
    ; Belt and braces: the test build never installs over the real app.
    ${If} $INSTDIR == "$LOCALAPPDATA\Programs\Scout Reporter"
      MessageBox MB_OK "The test installer refuses the real install folder." /SD IDOK
      SetErrorLevel 2
      Quit
    ${EndIf}
  !endif
FunctionEnd

Section "Install"
  SetShellVarContext current
  SetDetailsPrint both

  Call CloseApp

  ; Shortcuts are kept on an update when the last install said so (electron-builder's rule).
  ReadRegStr $OldShortcutName HKCU "${INSTALL_KEY}" ShortcutName
  ${If} $OldShortcutName == ""
    StrCpy $OldShortcutName "${SHORTCUT_NAME}"
  ${EndIf}
  StrCpy $KeepShortcuts 0
  ReadRegStr $0 HKCU "${INSTALL_KEY}" KeepShortcuts
  ${If} $Updated == 1
  ${AndIf} $0 == "true"
  ${AndIf} ${FileExists} "$INSTDIR\${APP_EXE}"
    StrCpy $KeepShortcuts 1
  ${EndIf}

  ; The Electron app's files (only when the folder holds one). The user data folder is elsewhere
  ; (%APPDATA%) and is never touched.
  ${If} ${FileExists} "$INSTDIR\resources\app.asar"
    DetailPrint "Removing the previous version"
    RMDir /r "$INSTDIR\resources"
    RMDir /r "$INSTDIR\locales"
    RMDir /r "$INSTDIR\swiftshader"
    Delete "$INSTDIR\*.pak"
    Delete "$INSTDIR\*.dll"
    Delete "$INSTDIR\*.bin"
    Delete "$INSTDIR\*.dat"
    Delete "$INSTDIR\LICENSE.electron.txt"
    Delete "$INSTDIR\LICENSES.chromium.html"
    Delete "$INSTDIR\vk_swiftshader_icd.json"
    Delete "$INSTDIR\uninstallerIcon.ico"
    Delete "$INSTDIR\${UNINSTALL_EXE}"
  ${EndIf}

  ; A running exe cannot be replaced but can be renamed (left over if ending the app failed).
  Delete "$INSTDIR\${APP_EXE}.old"
  Delete "$INSTDIR\${APP_EXE}"
  ${If} ${FileExists} "$INSTDIR\${APP_EXE}"
    Rename "$INSTDIR\${APP_EXE}" "$INSTDIR\${APP_EXE}.old"
  ${EndIf}

  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "/oname=${APP_EXE}" "${APP_EXE_SRC}"
  SetOutPath "$INSTDIR\licenses"
  File "/oname=LICENSE.txt" "${ROOT}\LICENSE"
  File "/oname=THIRD_PARTY_NOTICES.md" "${ROOT}\THIRD_PARTY_NOTICES.md"
  File "/oname=LICENSE-FMSuperScout.txt" "${ROOT}\crates\reader\LICENSE-FMSuperScout"
  File "/oname=OFL-SofiaSans.txt" "${ROOT}\crates\desktop\assets\fonts\OFL.txt"
  File "/oname=LICENSE-Lucide.txt" "${ROOT}\crates\desktop\assets\LICENSE-Lucide.txt"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\${UNINSTALL_EXE}"

  ; The same keys electron-builder wrote, rewritten in place: one entry in Add/Remove Programs.
  WriteRegStr HKCU "${INSTALL_KEY}" InstallLocation "$INSTDIR"
  WriteRegStr HKCU "${INSTALL_KEY}" KeepShortcuts "true"
  WriteRegStr HKCU "${INSTALL_KEY}" ShortcutName "${SHORTCUT_NAME}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" DisplayName "${PRODUCT_NAME} ${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" DisplayVersion "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" Publisher "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" Comments "${DESCRIPTION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" DisplayIcon "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" InstallLocation "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" UninstallString '"$INSTDIR\${UNINSTALL_EXE}" /currentuser'
  WriteRegStr HKCU "${UNINSTALL_KEY}" QuietUninstallString '"$INSTDIR\${UNINSTALL_EXE}" /currentuser /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" NoModify 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" NoRepair 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" EstimatedSize $0

  ; Shortcuts: made (or made again) on an install, left as they are on an update.
  ${If} $KeepShortcuts == 0
    StrCpy $R0 "$SMPROGRAMS\${SHORTCUT_NAME}.lnk"
    Call CreateAppShortcut
    ${If} $NoDesktopShortcut == 0
      StrCpy $R0 "$DESKTOP\${SHORTCUT_NAME}.lnk"
      Call CreateAppShortcut
    ${EndIf}
  ${ElseIf} $OldShortcutName != "${SHORTCUT_NAME}"
    ; Renamed since the last install: move the shortcuts the user kept.
    ${If} ${FileExists} "$SMPROGRAMS\$OldShortcutName.lnk"
      Rename "$SMPROGRAMS\$OldShortcutName.lnk" "$SMPROGRAMS\${SHORTCUT_NAME}.lnk"
    ${EndIf}
    ${If} ${FileExists} "$DESKTOP\$OldShortcutName.lnk"
      Rename "$DESKTOP\$OldShortcutName.lnk" "$DESKTOP\${SHORTCUT_NAME}.lnk"
    ${EndIf}
  ${EndIf}
  System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0, p 0, p 0)'

  ; electron-builder's copy of the last Electron installer is not needed any more.
  Delete "${UPDATER_CACHE}\installer.exe"
  RMDir "${UPDATER_CACHE}"
SectionEnd

Function .onInstSuccess
  ${If} $ForceRun == 1
    Call LaunchApp
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------------------------------------
; Uninstaller. Removes the program, its shortcuts and its registry keys; keeps the user data.
; Accepts what electron-builder's installers pass to an old version's uninstaller (/S
; /KEEP_APP_DATA /currentuser --updated --keep-shortcuts _?=<folder>), so installing an Electron
; version over this one still works.

!define IID_IShellItem "{43826d1e-e718-42ee-bc55-a1e261c37bfe}"
!define CLSID_StartMenuPin "{E2A4F912-2574-4A75-9BB0-0D023378592B}"
!define IID_IStartMenuPinnedList "{4CD19ADA-25A5-4A32-B3B7-347BEE5BE36B}"

; Remove the shortcut $R0 and the taskbar and Start pins made from it, as WinShell::UninstShortcut.
Function un.RemoveShortcut
  ${If} ${FileExists} "$R0"
    System::Call 'shell32::SHCreateItemFromParsingName(w R0, p 0, g "${IID_IShellItem}", *p .r0) i .r1'
    ${If} $1 = 0
      System::Call 'ole32::CoCreateInstance(g "${CLSID_StartMenuPin}", p 0, i 1, g "${IID_IStartMenuPinnedList}", *p .r2) i .r1'
      ${If} $1 = 0
        ; IStartMenuPinnedList::RemoveFromList
        System::Call '$2->3(p r0) i'
        System::Call '$2->2()'
      ${EndIf}
      System::Call '$0->2()'
    ${EndIf}
    Delete "$R0"
  ${EndIf}
FunctionEnd

Function un.onInit
  SetShellVarContext current
  StrCpy $R8 "--updated"
  Call un.HasArg
  StrCpy $Updated $R9
  StrCpy $R8 "--keep-shortcuts"
  Call un.HasArg
  StrCpy $KeepShortcuts $R9
FunctionEnd

Section "Uninstall"
  SetShellVarContext current
  SetDetailsPrint both

  Call un.CloseApp

  ${If} $KeepShortcuts == 0
    ReadRegStr $OldShortcutName HKCU "${INSTALL_KEY}" ShortcutName
    ${If} $OldShortcutName == ""
      StrCpy $OldShortcutName "${SHORTCUT_NAME}"
    ${EndIf}
    StrCpy $R0 "$DESKTOP\$OldShortcutName.lnk"
    Call un.RemoveShortcut
    StrCpy $R0 "$SMPROGRAMS\$OldShortcutName.lnk"
    Call un.RemoveShortcut
    System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0, p 0, p 0)'
  ${EndIf}

  ; Only the files Setup put there; the folder goes when nothing else is in it.
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\${APP_EXE}.old"
  RMDir /r "$INSTDIR\licenses"
  Delete "$INSTDIR\${UNINSTALL_EXE}"
  SetOutPath "$TEMP"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${INSTALL_KEY}"
SectionEnd
