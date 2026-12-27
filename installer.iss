; Not built directly: scripts\package.ps1 builds it and passes the version and program.
#ifndef AppVersion
  #error AppVersion not given: use scripts\package.ps1
#endif

[Setup]
AppId={{6EF82B97-9805-40F9-985A-61FC5EA279F3}
AppName=Oxanva
AppVersion={#AppVersion}
AppPublisher=Nitoeus
AppPublisherURL=https://github.com/Nitoeus/Oxanva
DefaultDirName={autopf}\Oxanva
; Installs for the current user only, needs no administrator rights.
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
OutputDir=releases
OutputBaseFilename=Oxanva-{#AppVersion}-Setup
SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\Oxanva.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Explorer has to notice that projects have a program and an icon now.
ChangesAssociations=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Program}"; DestDir: "{app}"; DestName: "Oxanva.exe"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Oxanva"; Filename: "{app}\Oxanva.exe"
Name: "{autodesktop}\Oxanva"; Filename: "{app}\Oxanva.exe"; Tasks: desktopicon

[Registry]
; A double click on a project opens it.
Root: HKCU; Subkey: "Software\Classes\.rxd\OpenWithProgids"; ValueType: string; ValueName: "Oxanva.Project"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Oxanva.Project"; ValueType: string; ValueData: "Oxanva"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Oxanva.Project\DefaultIcon"; ValueType: string; ValueData: "{app}\Oxanva.exe,0"
Root: HKCU; Subkey: "Software\Classes\Oxanva.Project\shell\open\command"; ValueType: string; ValueData: """{app}\Oxanva.exe"" ""%1"""

[Run]
Filename: "{app}\Oxanva.exe"; Description: "{cm:LaunchProgram,Oxanva}"; Flags: nowait postinstall skipifsilent
; After an update from inside the app (/SILENT) it opens again.
Filename: "{app}\Oxanva.exe"; Flags: nowait skipifnotsilent
