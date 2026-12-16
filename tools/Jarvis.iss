[Setup]
AppId={{CC3BD959-AD6B-4D36-9089-3ECB2767B68A}
AppName=Jarvis
AppVersion=3.0.0
VersionInfoVersion=3.0.0.0
UsePreviousAppDir=yes
UsePreviousTasks=yes
DisableDirPage=auto
RestartApplications=no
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
OutputBaseFilename=Jarvis-Setup-3.0.0-x64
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
Source: "..\docs\PRIVACY.md"; DestDir: "{app}"
Source: "..\LICENSE"; DestDir: "{app}"
Source: "..\THIRD-PARTY.txt"; DestDir: "{app}"
[Icons]
Name: "{userprograms}\Jarvis"; Filename: "{app}\Jarvis.exe"
Name: "{userdesktop}\Jarvis"; Filename: "{app}\Jarvis.exe"; Tasks: desktop
Name: "{userstartup}\Jarvis"; Filename: "{app}\Jarvis.exe"; Parameters: "--background"; Tasks: autostart
[Run]
Filename: "{app}\Jarvis.exe"; Description: "Open Jarvis"; Flags: postinstall nowait skipifsilent

[Code]
const
  JarvisClass = 'Jarvis.HuyHoangLuu.Search';

function WindowProcess(W: HWND; var Pid: Cardinal): Cardinal;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenProcess(Access: Cardinal; Inherit: Boolean; Pid: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function ImageName(Process: THandle; Flags: Cardinal; Buffer: String; var Size: Cardinal): Boolean;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function WaitProcess(Process: THandle; Timeout: Cardinal): Cardinal;
  external 'WaitForSingleObject@kernel32.dll stdcall';
procedure ReleaseHandle(Handle: THandle);
  external 'CloseHandle@kernel32.dll stdcall';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Window: HWND;
  Pid, Size, MajorMinor, BuildRevision, SetupMajorMinor, SetupBuild: Cardinal;
  Process: THandle;
  Target, Running: String;
begin
  Result := '';
  Target := ExpandConstant('{app}\Jarvis.exe');
  if FileExists(ExpandConstant('{app}\portable.flag')) then begin
    Result := 'Choose a separate installation folder. This folder contains Jarvis Portable.';
    Exit;
  end;
  if GetVersionNumbers(Target, MajorMinor, BuildRevision) and
     GetVersionNumbers(ExpandConstant('{srcexe}'), SetupMajorMinor, SetupBuild) then
    if (MajorMinor > SetupMajorMinor) or ((MajorMinor = SetupMajorMinor) and (BuildRevision > SetupBuild)) then begin
      Result := 'A newer version of Jarvis is already installed.';
      Exit;
    end;
  Window := FindWindowByClassName(JarvisClass + '.v3');
  if Window = 0 then Window := FindWindowByClassName(JarvisClass);
  if Window = 0 then Exit;
  Result := 'Exit Jarvis from the system tray, then retry the update.';
  if WindowProcess(Window, Pid) = 0 then Exit;
  Process := OpenProcess($00101000, False, Pid);
  if Process = 0 then Exit;
  try
    Size := 32768;
    SetLength(Running, Size);
    if not ImageName(Process, 0, Running, Size) then Exit;
    SetLength(Running, Size);
    if CompareText(Target, Running) <> 0 then Exit;
    Log('Closing the running copy of Jarvis before upgrade.');
    if not PostMessage(Window, $0010, 0, 0) then Exit;
    if WaitProcess(Process, 8000) = 0 then Result := '';
  finally
    ReleaseHandle(Process);
  end;
end;
