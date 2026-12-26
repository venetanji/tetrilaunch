Unicode true
!define RELEASE "..\..\..\app\desktop\release"
!define ENTRY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Tetrilaunch"
Name "Tetrilaunch"
OutFile "${RELEASE}\Tetrilaunch-${VERSION}-win-x64-setup.exe"
Icon "..\..\..\app\desktop\build\icon.ico"
InstallDir "$LOCALAPPDATA\Programs\Tetrilaunch"
InstallDirRegKey HKCU "${ENTRY}" "InstallLocation"
RequestExecutionLevel user
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Tetrilaunch"
VIAddVersionKey "FileDescription" "Tetrilaunch Installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Tetrilaunch"
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section
    SetOutPath "$INSTDIR"
    File "${RELEASE}\win-unpacked\Tetrilaunch.exe"
    File "${RELEASE}\win-unpacked\OFL.txt"
    WriteUninstaller "$INSTDIR\Uninstall Tetrilaunch.exe"
    CreateShortcut "$DESKTOP\Tetrilaunch.lnk" "$INSTDIR\Tetrilaunch.exe"
    CreateShortcut "$SMPROGRAMS\Tetrilaunch.lnk" "$INSTDIR\Tetrilaunch.exe"
    WriteRegStr HKCU "${ENTRY}" "DisplayName" "Tetrilaunch"
    WriteRegStr HKCU "${ENTRY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${ENTRY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${ENTRY}" "UninstallString" '"$INSTDIR\Uninstall Tetrilaunch.exe"'
SectionEnd

Section "Uninstall"
    Delete "$DESKTOP\Tetrilaunch.lnk"
    Delete "$SMPROGRAMS\Tetrilaunch.lnk"
    Delete "$INSTDIR\Tetrilaunch.exe"
    Delete "$INSTDIR\OFL.txt"
    Delete "$INSTDIR\Uninstall Tetrilaunch.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "${ENTRY}"
SectionEnd
