#define Name "Vibesert"
#define Page "https://github.com/Henny263462/vibesert"
#define Base Pos("-", Version) > 0 ? Copy(Version, 1, Pos("-", Version) - 1) : Version

[Setup]
AppId={{F0E407AE-3AAB-4B42-B3AA-9FD4C739AD0A}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name}
AppPublisher={#Name}
AppPublisherURL={#Page}
AppSupportURL={#Page}/issues
VersionInfoVersion={#Base}
DefaultDirName={autopf}\{#Name}
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableDirPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern dynamic
SetupIconFile=..\crates\app\assets\vibesert.ico
UninstallDisplayIcon={app}\Vibesert.exe
UninstallDisplayName={#Name}
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
OutputDir={#Ship}
OutputBaseFilename=Vibesert-Setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desk"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Ship}\Vibesert.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Ship}\Licenses.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\Vibesert.exe"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\Vibesert.exe"; Tasks: desk

[Run]
Filename: "{app}\Vibesert.exe"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\Vibesert.exe.old-*"
Type: files; Name: "{app}\Vibesert.exe.new-*"
Type: files; Name: "{localappdata}\Vibesert\session"
