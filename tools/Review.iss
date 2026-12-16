; Local evaluation build. Separate identity, directory, shortcuts and settings.
[Setup]
AppId={{B076BF70-8A43-4F42-9C0F-9DD45A601839}
AppName=Jarvis v3 Review
AppVersion=3.0.0
VersionInfoVersion=3.0.0.0
AppPublisher=Huy Hoang Luu
DefaultDirName={localappdata}\Programs\Jarvis-v3-Review
DisableDirPage=yes
UsePreviousAppDir=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=..\assets\Jarvis.ico
UninstallDisplayIcon={app}\Jarvis.exe
OutputDir=..\out\Jarvis-v3-review
OutputBaseFilename=Jarvis-Review-Setup-3.0.0-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no

[Files]
Source: "..\out\Jarvis-v3-review\Jarvis\Jarvis.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\out\Jarvis-v3-review\Jarvis\jarvis-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\out\Jarvis-v3-review\Jarvis\portable.flag"; DestDir: "{app}"
Source: "..\out\Jarvis-v3-review\Jarvis\START.md"; DestDir: "{app}"
Source: "..\out\Jarvis-v3-review\Jarvis\PRIVACY.md"; DestDir: "{app}"
Source: "..\out\Jarvis-v3-review\Jarvis\LICENSE"; DestDir: "{app}"
Source: "..\out\Jarvis-v3-review\Jarvis\THIRD-PARTY.txt"; DestDir: "{app}"

[Icons]
Name: "{userprograms}\Jarvis v3 Review"; Filename: "{app}\Jarvis.exe"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if CompareText(ExpandConstant('{app}'), ExpandConstant('{localappdata}\Programs\Jarvis-v3-Review')) <> 0 then
    Result := 'The local review requires its own installation directory.';
end;
