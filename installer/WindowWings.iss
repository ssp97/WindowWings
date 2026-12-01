#ifndef AppVersion
  #error Pass the application version with /DAppVersion=<version>.
#endif

[Setup]
AppId=WindowWings
AppName=WindowWings
AppVersion={#AppVersion}
AppPublisher=ssp97
AppPublisherURL=https://github.com/ssp97/WindowWings
DefaultDirName={localappdata}\Programs\WindowWings
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0
DisableStartupPrompt=yes
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\WindowWings.exe
AppMutex=Local\WindowWings.Instance
OutputDir=..\target\installer
OutputBaseFilename=WindowWings-Setup-x64

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\WindowWings.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\WindowWings"; Filename: "{app}\WindowWings.exe"; WorkingDir: "{app}"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunValue = 'WindowWings';

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    if RegQueryStringValue(HKCU, RunKey, RunValue, Command) and
       (CompareText(Command, '"' + ExpandConstant('{app}\WindowWings.exe') + '"') = 0) then
      RegDeleteValue(HKCU, RunKey, RunValue);
  end;
end;
