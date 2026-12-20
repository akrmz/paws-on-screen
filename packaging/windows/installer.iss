#define AppName "PawsOnScreen"
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef SourceBinary
  #define SourceBinary "staging\paws-on-screen.exe"
#endif
#ifndef OutputDir
  #define OutputDir "dist"
#endif

[Setup]
AppId={{D6F0E9C2-8B34-4A61-9E27-51B3C7A4F910}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=akrmz
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
LicenseFile=LICENSE
OutputDir={#OutputDir}
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\paws-on-screen.exe
UninstallDisplayName={#AppName}

[Files]
Source: "{#SourceBinary}"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\paws-on-screen.exe"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\paws-on-screen.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\paws-on-screen.exe"; Description: "Launch {#AppName} now"; Flags: nowait postinstall skipifsilent
