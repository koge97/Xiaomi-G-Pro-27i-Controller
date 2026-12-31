; Installer for Xiaomi G Pro 27i Controller. Run by release.sh.
#ifndef Version
  #error Missing /DVersion=x.y.z
#endif
#define Title "Xiaomi G Pro 27i Controller"
#define Exe "control-xiaomi.exe"
#define Repo "https://github.com/koge97/Xiaomi-G-Pro-27i-Controller"

[Setup]
AppId={{7C1B0E52-6A0D-4E0B-9C35-2F6B8D41A927}
AppName={#Title}
AppVersion={#Version}
AppPublisher=Koge
AppPublisherURL={#Repo}
AppSupportURL={#Repo}/issues
AppUpdatesURL={#Repo}/releases
VersionInfoVersion={#Version}
DefaultDirName={autopf}\Xiaomi G Pro 27i Controller
DisableProgramGroupPage=yes
; Current user only: does not ask for administrator rights.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 10 version 1809
MinVersion=10.0.17763
WizardStyle=modern
SetupIconFile=..\icon\app.ico
UninstallDisplayIcon={app}\{#Exe}
UninstallDisplayName={#Title}
OutputDir=..\dist
OutputBaseFilename=control-xiaomi-{#Version}-setup
Compression=lzma2/max
SolidCompression=yes
; The installer closes it itself (see CloseApp).
CloseApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
es.Autostart=Iniciar con Windows (solo el icono de la bandeja)
en.Autostart=Start with Windows (tray icon only)
es.DeleteSettings=¿Borrar también los ajustes y los atajos de teclado guardados?
en.DeleteSettings=Also delete saved settings and keyboard shortcuts?

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "autostart"; Description: "{cm:Autostart}"; Flags: unchecked

[Files]
Source: "..\dist\portable\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\{#Title}"; Filename: "{app}\{#Exe}"
Name: "{autodesktop}\{#Title}"; Filename: "{app}\{#Exe}"; Tasks: desktopicon

[Registry]
; Same format as the "Start with Windows" option in the program.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "ControlXiaomi"; ValueData: """{app}\{#Exe}"" --tray"; Tasks: autostart

[Run]
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchProgram,{#Title}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

// Closes only the copy installed here; closing its window would leave it in the tray.
procedure CloseApp;
var
  AppPath: String;
  Wmi, Found, Proc: Variant;
  I: Integer;
begin
  AppPath := ExpandConstant('{app}\{#Exe}');
  StringChangeEx(AppPath, '\', '\\', True);
  try
    Wmi := CreateOleObject('WbemScripting.SWbemLocator');
    Wmi := Wmi.ConnectServer('.', 'root\cimv2');
    Found := Wmi.ExecQuery('SELECT * FROM Win32_Process WHERE Name="{#Exe}" AND ExecutablePath="' + AppPath + '"');
    for I := 0 to Found.Count - 1 do
    begin
      Proc := Found.ItemIndex(I);
      Proc.Terminate(0);
    end;
    if Found.Count > 0 then
      Sleep(700);
  except
    Log('Could not check whether the program is running: ' + GetExceptionMessage);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseApp;
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Value: String;
begin
  if Step = usUninstall then
  begin
    CloseApp;
    // Leave another copy's autostart alone.
    if RegQueryStringValue(HKCU, RunKey, 'ControlXiaomi', Value) and
       (Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Value)) > 0) then
      RegDeleteValue(HKCU, RunKey, 'ControlXiaomi');
    if not UninstallSilent and
       (MsgBox(CustomMessage('DeleteSettings'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES) then
      RegDeleteKeyIncludingSubkeys(HKCU, 'Software\ControlXiaomi');
  end;
end;
