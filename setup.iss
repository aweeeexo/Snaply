[Setup]
AppId=Snaply.83C56A20
AppName=Snaply
AppVersion=0.4.0
DefaultDirName={localappdata}\Programs\Snaply
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
DisableProgramGroupPage=yes
DisableDirPage=yes
DisableWelcomePage=yes
DisableReadyPage=no
DisableFinishedPage=yes
WizardStyle=modern
UninstallDisplayIcon={app}\Snaply.exe
SetupIconFile=snaply.ico
OutputDir=dist
OutputBaseFilename=Snaply-Setup
Compression=lzma2
SolidCompression=yes
AppMutex=Local\SnaplyApp83C56A20
[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
[Messages]
ru.ReadyLabel1=Snaply будет работать в области уведомлений.
ru.ReadyLabel2a=Print Screen — весь экран. Win + Shift + S — фрагмент.%n%nПоследние 100 снимков сохраняются локально. Автозапуск можно отключить в настройках Snaply.
[Files]
Source: "dist\Snaply.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD-PARTY.txt"; DestDir: "{app}"
[Icons]
Name: "{userprograms}\Snaply"; Filename: "{app}\Snaply.exe"
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Snaply"; ValueData: """{app}\Snaply.exe"" --background"; Flags: uninsdeletevalue createvalueifdoesntexist; Check: FreshInstall
[Run]
Filename: "{app}\Snaply.exe"; Flags: nowait skipifsilent


[Code]
var
  IsNewInstall: Boolean;

function InitializeSetup(): Boolean;
begin
  IsNewInstall := not FileExists(ExpandConstant('{localappdata}\Programs\Snaply\Snaply.exe'));
  Result := True;
end;

function FreshInstall(): Boolean;
begin
  Result := IsNewInstall;
end;
