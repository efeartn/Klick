#ifndef AppVersion
  #define AppVersion "1.3.0"
#endif

#define AppName "Klick"
#define AppPublisher "efeartn"
#define AppURL "https://github.com/efeartn/Klick"
#define AppExeName "Klick.exe"

[Setup]
AppId={{B4E9A21F-6C3D-4B8E-9A12-7E5C4D2F8B01}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
VersionInfoVersion={#AppVersion}
VersionInfoDescription={#AppName} Setup
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
; Per-user install under Programs keeps in-app auto-updates writable without UAC.
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Klick-Setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}
Compression=lzma2/normal
SolidCompression=yes
#if VER >= EncodeVer(6, 6, 0)
WizardStyle=modern dynamic
#else
WizardStyle=modern
#endif
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
WizardSelectTasks=Shortcuts
SelectTasksDesc=Where would you like to open Klick?
SelectTasksLabel2=Setup will add Klick to your Start menu. You can also add a desktop shortcut.
ConfirmUninstall=Remove %1 and its shortcuts?%n%nYour Klick settings and saved profiles will be kept.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "Optional shortcut"

[Files]
Source: "..\dist\{#AppName}\Klick.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\{#AppExeName}.klbak"

[Code]
const
  PortableKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Klick';

procedure CurStepChanged(CurStep: TSetupStep);
var
  Location: string;
begin
  { Only retire a portable registration when Setup took over that exact copy. }
  if (CurStep = ssPostInstall) and
     RegQueryStringValue(HKCU, PortableKey, 'InstallLocation', Location) and
     (CompareText(RemoveBackslashUnlessRoot(Location), ExpandConstant('{app}')) = 0) then
    RegDeleteKeyIncludingSubkeys(HKCU, PortableKey);
end;

function InitializeUninstall(): Boolean;
var
  Exe: string;
  Stream: TFileStream;
begin
  Exe := ExpandConstant('{app}\{#AppExeName}');
  Result := True;
  while FileExists(Exe) do
  begin
    try
      Stream := TFileStream.Create(Exe, fmOpenReadWrite or fmShareDenyNone);
      Stream.Free;
      Exit;
    except
      if SuppressibleMsgBox('Close Klick before uninstalling, then choose Retry.',
        mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then
      begin
        Result := False;
        Exit;
      end;
    end;
  end;
end;
