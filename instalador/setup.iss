; Instalador de Control Xiaomi G Pro 27i. Lo ejecuta publicar.sh.
#ifndef Version
  #error Falta /DVersion=x.y.z
#endif
#define Nombre "Control Xiaomi G Pro 27i"
#define Exe "control-xiaomi.exe"
#define Repo "https://github.com/koge97/Xiaomi-G-Pro-27i-Controller"

[Setup]
AppId={{7C1B0E52-6A0D-4E0B-9C35-2F6B8D41A927}
AppName={#Nombre}
AppVersion={#Version}
AppPublisher=Koge
AppPublisherURL={#Repo}
AppSupportURL={#Repo}/issues
AppUpdatesURL={#Repo}/releases
VersionInfoVersion={#Version}
DefaultDirName={autopf}\Control Xiaomi G Pro 27i
DisableProgramGroupPage=yes
; Solo para el usuario actual: no pide permisos de administrador.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 11
MinVersion=10.0.22000
WizardStyle=modern
SetupIconFile=..\icono\app.ico
UninstallDisplayIcon={app}\{#Exe}
UninstallDisplayName={#Nombre}
OutputDir=..\dist
OutputBaseFilename=control-xiaomi-{#Version}-setup
Compression=lzma2/max
SolidCompression=yes
; Lo cierra el propio instalador (ver CerrarApp).
CloseApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.Inicio=Iniciar con Windows (solo el icono de la bandeja)
en.Inicio=Start with Windows (tray icon only)
es.BorrarAjustes=¿Borrar también los ajustes y los atajos de teclado guardados?
en.BorrarAjustes=Also delete saved settings and keyboard shortcuts?

[Tasks]
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "inicio"; Description: "{cm:Inicio}"; Flags: unchecked

[Files]
Source: "..\dist\portatil\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\{#Nombre}"; Filename: "{app}\{#Exe}"
Name: "{autodesktop}\{#Nombre}"; Filename: "{app}\{#Exe}"; Tasks: escritorio

[Registry]
; Mismo formato que usa la opcion "Iniciar con Windows" del programa.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "ControlXiaomi"; ValueData: """{app}\{#Exe}"" --bandeja"; Tasks: inicio

[Run]
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchProgram,{#Nombre}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

// Cierra solo la copia instalada aqui; cerrar su ventana la dejaria en la bandeja.
procedure CerrarApp;
var
  Ruta: String;
  Wmi, Lista, Proceso: Variant;
  I: Integer;
begin
  Ruta := ExpandConstant('{app}\{#Exe}');
  StringChangeEx(Ruta, '\', '\\', True);
  try
    Wmi := CreateOleObject('WbemScripting.SWbemLocator');
    Wmi := Wmi.ConnectServer('.', 'root\cimv2');
    Lista := Wmi.ExecQuery('SELECT * FROM Win32_Process WHERE Name="{#Exe}" AND ExecutablePath="' + Ruta + '"');
    for I := 0 to Lista.Count - 1 do
    begin
      Proceso := Lista.ItemIndex(I);
      Proceso.Terminate(0);
    end;
    if Lista.Count > 0 then
      Sleep(700);
  except
    Log('No se pudo comprobar si el programa esta abierto: ' + GetExceptionMessage);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CerrarApp;
  Result := '';
end;

procedure CurUninstallStepChanged(Paso: TUninstallStep);
var
  Valor: String;
begin
  if Paso = usUninstall then
  begin
    CerrarApp;
    // No tocar el inicio automatico de otra copia.
    if RegQueryStringValue(HKCU, RunKey, 'ControlXiaomi', Valor) and
       (Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Valor)) > 0) then
      RegDeleteValue(HKCU, RunKey, 'ControlXiaomi');
    if not UninstallSilent and
       (MsgBox(CustomMessage('BorrarAjustes'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES) then
      RegDeleteKeyIncludingSubkeys(HKCU, 'Software\ControlXiaomi');
  end;
end;
