[Setup]
AppId={{8F67B9C1-5D4A-4C7A-9B83-5A7D0A0C6767}
AppName=shitdown
AppVersion=0.1.1
AppMutex=Local\shitdown_tray_daemon_v1
CloseApplications=yes
AppPublisher=shitdown.cc
AppPublisherURL=https://shitdown.cc
AppSupportURL=https://github.com/sh1dan/shitdown.
DefaultDirName={autopf}\shitdown
DefaultGroupName=shitdown
DisableProgramGroupPage=yes
DisableWelcomePage=no
WizardImageFile=C:\work\shitdown\packaging\windows\wizard_banner.bmp
WizardSmallImageFile=C:\work\shitdown\packaging\windows\wizard_small.bmp
WizardImageStretch=no
WizardImageBackColor=$141418
SetupIconFile=C:\work\shitdown\packaging\windows\shitdown.ico
UninstallDisplayIcon={app}\shitdown.exe
OutputDir=C:\work\dist
OutputBaseFilename=shitdown-setup-x86_64
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startup"; Description: "Launch shitdown in background at Windows startup"; GroupDescription: "Startup:"

[Files]
Source: "C:\work\dist\shitdown.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "C:\work\shitdown\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\shitdown"; Filename: "{app}\shitdown.exe"
Name: "{group}\Uninstall shitdown"; Filename: "{uninstallexe}"
Name: "{autodesktop}\shitdown"; Filename: "{app}\shitdown.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "shitdown"; ValueData: """{app}\shitdown.exe"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\shitdown.exe"; Description: "Launch shitdown"; Flags: nowait postinstall skipifsilent
