[Setup]
AppId={{CC3BD959-AD6B-4D36-9089-3ECB2767B68A}
AppName=Jarvis
AppVersion=1.0.0
AppPublisher=Huy Hoang Luu
AppCopyright=Copyright 2026 Huy Hoang Luu
AppPublisherURL=https://github.com/Hoang105205/Jarvis
AppSupportURL=https://github.com/Hoang105205/Jarvis/issues
AppUpdatesURL=https://github.com/Hoang105205/Jarvis/releases
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Jarvis
DefaultGroupName=Jarvis
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=..\assets\Jarvis.ico
UninstallDisplayIcon={app}\Jarvis.exe
OutputDir=..\dist
OutputBaseFilename=Jarvis-Setup-1.0.0-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
[Tasks]
Name: "autostart"; Description: "Start Jarvis in the background when I sign in"; Flags: unchecked
Name: "desktop"; Description: "Create a desktop shortcut"; Flags: unchecked
[Files]
Source: "..\target\release\jarvis.exe"; DestName: "Jarvis.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\jarvis-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\START.md"; DestDir: "{app}"
Source: "..\LICENSE"; DestDir: "{app}"
Source: "..\THIRD-PARTY.txt"; DestDir: "{app}"
[Icons]
Name: "{userprograms}\Jarvis"; Filename: "{app}\Jarvis.exe"
Name: "{userdesktop}\Jarvis"; Filename: "{app}\Jarvis.exe"; Tasks: desktop
Name: "{userstartup}\Jarvis"; Filename: "{app}\Jarvis.exe"; Parameters: "--background"; Tasks: autostart
[Run]
Filename: "{app}\Jarvis.exe"; Description: "Open Jarvis"; Flags: postinstall nowait skipifsilent
