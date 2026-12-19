#ifndef MyAppVersion
  #define MyAppVersion "0.7.1"
#endif

[Setup]
AppId={{8F2D6B1A-4E91-4B2C-A7F3-9C81D0F1HH01}
AppName=fihhlab
AppVersion={#MyAppVersion}
AppPublisher=danissuees
AppPublisherURL=https://github.com/danissuees/fihhlab
AppSupportURL=https://github.com/danissuees/fihhlab
DefaultDirName={localappdata}\fihhlab
DefaultGroupName=fihhlab
PrivilegesRequired=lowest
SetupIconFile=..\assets\fihhlab.ico
OutputDir=..\dist
OutputBaseFilename=fihhlab-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
Uninstallable=yes
CreateUninstallRegKey=yes
UninstallDisplayName=fihhlab
UninstallDisplayIcon={app}\fihhlab.ico

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"
Name: "fihhassoc"; Description: "Associate .fihh project files with fihhlab"; GroupDescription: "File associations:"

[Files]
Source: "..\dist\fihhlab-windows-x86_64.exe"; DestDir: "{app}"; DestName: "fihhlab.exe"; Flags: ignoreversion
Source: "..\assets\fihhlab.ico"; DestDir: "{app}"; DestName: "fihhlab.ico"; Flags: ignoreversion

[Icons]
Name: "{group}\fihhlab"; Filename: "{app}\fihhlab.exe"; IconFilename: "{app}\fihhlab.ico"
Name: "{group}\Uninstall fihhlab"; Filename: "{uninstallexe}"; IconFilename: "{app}\fihhlab.ico"
Name: "{autodesktop}\fihhlab"; Filename: "{app}\fihhlab.exe"; IconFilename: "{app}\fihhlab.ico"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\.fihh"; ValueType: string; ValueName: ""; ValueData: "fihhlab.Project"; Flags: uninsdeletevalue; Tasks: fihhassoc
Root: HKA; Subkey: "Software\Classes\fihhlab.Project"; ValueType: string; ValueName: ""; ValueData: "fihhlab Project"; Flags: uninsdeletekey; Tasks: fihhassoc
Root: HKA; Subkey: "Software\Classes\fihhlab.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\fihhlab.ico"; Tasks: fihhassoc
Root: HKA; Subkey: "Software\Classes\fihhlab.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\fihhlab.exe"" ""%1"""; Tasks: fihhassoc

[Run]
Filename: "{app}\fihhlab.exe"; Description: "Launch fihhlab"; Flags: nowait postinstall skipifsilent
