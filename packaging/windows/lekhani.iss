; Lekhani Bengali Input Method - Inno Setup Script
; Generates Lekhani-v1.2.2-Setup.exe for Windows 10/11 (x64)

#define MyAppName "Lekhani"
#define MyAppVersion "1.2.2"
#define MyAppPublisher "Syntenieum"
#define MyAppURL "https://github.com/sintaulsiam/lekhani"
#define MyAppExeName "lekhani-gui.exe"
#define MyAppCliName "lekhani.exe"

#ifndef SourceDir
  #define SourceDir "..\..\target\release"
#endif

#ifndef SourceDir32
  #define SourceDir32 "..\..\target\i686-pc-windows-msvc\release"
#endif

[Setup]
AppId={{D1A2E7F3-5C38-4A59-B812-3D7E81F9C942}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\..\dist
OutputBaseFilename=Lekhani-v{#MyAppVersion}-Setup
SetupIconFile=..\..\data\icons\lekhani.ico
Compression=lzma2/ultra64
SolidCompression=yes
LZMAUseSeparateProcess=yes
LZMADictionarySize=65536
LZMANumFastBytes=273
UninstallDisplayIcon={app}\data\icons\lekhani.ico
UninstallDisplayName={#MyAppName}
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
CloseApplications=yes
CloseApplicationsFilter=lekhani*.exe

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\lekhani-settings.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\{#MyAppCliName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\lekhani_tsf.dll"; DestDir: "{app}"; Flags: ignoreversion regserver restartreplace uninsrestartdelete
#if FileExists(SourceDir32 + "\lekhani_tsf.dll")
Source: "{#SourceDir32}\lekhani_tsf.dll"; DestDir: "{app}\x86"; Flags: ignoreversion regserver 32bit restartreplace uninsrestartdelete; Check: IsWin64
#endif
Source: "..\..\data\layouts\*.json"; DestDir: "{app}\data\layouts"; Flags: ignoreversion
Source: "..\..\data\dictionaries\*"; DestDir: "{app}\data\dictionaries"; Excludes: "dictionary.json,phonetic_overrides.json,english_dict.bin"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\..\data\icons\lekhani.ico"; DestDir: "{app}\data\icons"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; DestName: "README.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\data\icons\lekhani.ico"; Comment: "Lekhani Bengali Input Method"
Name: "{autoprograms}\{#MyAppName} Settings"; Filename: "{app}\lekhani-settings.exe"; WorkingDir: "{app}"; IconFilename: "{app}\data\icons\lekhani.ico"; Comment: "Configure Lekhani layouts, AI, and typing preferences"
Name: "{autoprograms}\{#MyAppName} Command Line"; Filename: "{app}\{#MyAppCliName}"; WorkingDir: "{app}"; IconFilename: "{app}\data\icons\lekhani.ico"; Comment: "Lekhani CLI Tools"
Name: "{autoprograms}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon; IconFilename: "{app}\data\icons\lekhani.ico"

[Registry]
; Register AppUserModelIDs for Windows 10/11 Start Menu and Search indexing
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\Lekhani.IME"; ValueType: string; ValueName: "DisplayName"; ValueData: "{#MyAppName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\Lekhani.IME"; ValueType: string; ValueName: "IconUri"; ValueData: "{app}\data\icons\lekhani.ico"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\Lekhani.Settings"; ValueType: string; ValueName: "DisplayName"; ValueData: "{#MyAppName} Settings"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\Lekhani.Settings"; ValueType: string; ValueName: "IconUri"; ValueData: "{app}\data\icons\lekhani.ico"; Flags: uninsdeletekey

[Run]
; Note: Inno Setup skips `postinstall` entries during silent installs unless triggered separately;
; `skipifsilent` is omitted so the entry definition stays clean and accurate.
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall runasoriginaluser

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  LegacyUnins: String;
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
  begin
    LegacyUnins := ExpandConstant('{localappdata}\Programs\{#MyAppName}\unins000.exe');
    if FileExists(LegacyUnins) and (CompareText(ExpandConstant('{app}'), ExpandConstant('{localappdata}\Programs\{#MyAppName}')) <> 0) then
    begin
      Exec(LegacyUnins, '/VERYSILENT /NORESTART /SUPPRESSMSGBOXES', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Lekhani');
  end;
end;
