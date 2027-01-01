; BeatWave PC 3.0.2 Inno Setup Installer
; Installs to {localappdata}\BeatWave PC (per-user, no administrator required).
; Detects an existing installation and offers Update or Repair.

#define MyAppName "BeatWave PC"
#define MyAppVersion "3.0.2"
#define MyAppPublisher "VortexApps"
#define MyAppURL "https://beatwave.de5.net"
#define MyAppExeName "BeatWave.exe"
#define MyAppId "{{8F4E2C1A-9B3D-4E7A-A2C5-6D8F1E3B7A90}"
#define SourceDir "..\..\desktopApp\build\compose\binaries\main\app\BeatWave"
#define OutputDir "..\..\dist"

[Setup]
AppId={#MyAppId}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} V{#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL=https://github.com/arshhpersonal18/beatwave-pc/issues
AppUpdatesURL=https://github.com/arshhpersonal18/beatwave-pc/releases
DefaultDirName={localappdata}\BeatWave PC
DisableDirPage=no
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir={#OutputDir}
OutputBaseFilename=beatwave-setup
SetupIconFile=..\..\desktopApp\packaging\icons\AppIcon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/normal
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
var
  ModePage: TInputOptionWizardPage;
  ExistingInstallDetected: Boolean;
  ExistingInstallDir: string;

function DetectExistingInstall(var InstallDir: string): Boolean;
var
  DefaultPath: string;
  RegPath: string;
begin
  Result := False;
  InstallDir := '';
  DefaultPath := ExpandConstant('{localappdata}\BeatWave PC');
  if FileExists(AddBackslash(DefaultPath) + '{#MyAppExeName}') or
     DirExists(DefaultPath) and FileExists(AddBackslash(DefaultPath) + 'app\desktopApp.cfg') then
  begin
    InstallDir := DefaultPath;
    Result := True;
    exit;
  end;

  if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#MyAppId}_is1', 'InstallLocation', RegPath) then
  begin
    RegPath := RemoveBackslashUnlessRoot(RegPath);
    if DirExists(RegPath) then
    begin
      InstallDir := RegPath;
      Result := True;
    end;
  end;
end;

procedure InitializeWizard();
begin
  ExistingInstallDetected := DetectExistingInstall(ExistingInstallDir);
  if ExistingInstallDetected then
  begin
    ModePage := CreateInputOptionPage(
      wpWelcome,
      'BeatWave PC is already installed',
      'An existing installation was found in ' + ExistingInstallDir,
      'Choose whether to update to V{#MyAppVersion} or repair the existing installation. Your settings, playlists, and library data are preserved.',
      True,
      False
    );
    ModePage.Add('Update BeatWave PC to V{#MyAppVersion} (recommended)');
    ModePage.Add('Repair existing installation (reinstall all application files)');
    ModePage.SelectedValueIndex := 0;
  end;
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  Result := '';
  if ExistingInstallDetected and Assigned(ModePage) then
  begin
    if ModePage.SelectedValueIndex = 1 then
      Result := 'Action:' + NewLine + Space + 'Repair existing BeatWave PC installation' + NewLine + NewLine
    else
      Result := 'Action:' + NewLine + Space + 'Update BeatWave PC to V{#MyAppVersion}' + NewLine + NewLine;
  end;
  Result := Result + MemoDirInfo + NewLine + NewLine + MemoTasksInfo;
end;
