; The setup of VF9 Bar, made with Inno Setup 6. Build the program first, then: installer\build.ps1
; For the current user only, so no administrator rights are needed.
#ifndef Exe
  #define Exe "..\target\release\vf9bar.exe"
#endif
#define Version GetVersionNumbersString(Exe)
#define Short Copy(Version, 1, RPos(".", Version) - 1)

[Setup]
AppId={{2440D0C8-A404-4750-9BE7-142E2303C125}
AppName=VF9 Bar
AppVersion={#Short}
AppPublisher=VF9
VersionInfoVersion={#Version}
DefaultDirName={autopf}\VF9 Bar
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
OutputDir=..\target\setup
OutputBaseFilename=VF9Bar-Setup-{#Short}
SetupIconFile=..\crates\shell\res\vf9bar.ico
UninstallDisplayIcon={app}\vf9bar.exe
UninstallDisplayName=VF9 Bar
WizardStyle=modern dynamic
Compression=lzma2
SolidCompression=yes
CloseApplications=no
; Protects setups with administrator rights. Everything started from here would inherit it, so the bar and all that is opened from it could not
; follow folder links (junctions) that were made without those rights.
RedirectionGuard=no
UsePreviousLanguage=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ar"; MessagesFile: "compiler:Languages\Arabic.isl"
Name: "pl"; MessagesFile: "compiler:Languages\Polish.isl"

[CustomMessages]
en.Busy=VF9 Bar is still running. Close it (right-click the bar, Quit) and try again.
ar.Busy=ما زال VF9 Bar يعمل. أغلقه (انقر بالزر الأيمن على الشريط ثم إنهاء) وحاول من جديد.
pl.Busy=VF9 Bar nadal działa. Zamknij go (prawy przycisk na pasku, Zakończ) i spróbuj ponownie.
en.DropData=Delete your VF9 Bar settings, notes and clipboard list too?
ar.DropData=هل تريد أيضًا حذف إعدادات VF9 Bar وملاحظاتك وقائمة الحافظة؟
pl.DropData=Usunąć też ustawienia VF9 Bar, notatki i listę schowka?

en.Autostart=Start VF9 Bar with Windows
ar.Autostart=تشغيل VF9 Bar مع Windows
pl.Autostart=Uruchamiaj VF9 Bar razem z Windows

[Tasks]
; Asked once. Later it is a switch in the settings of the program, which a new version leaves as it is.
Name: autostart; Description: "{cm:Autostart}"; Check: Fresh

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "vf9bar.exe"; Flags: ignoreversion
Source: "..\target\VF9Bar-source.zip"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\crates\shell\res\fonts\OFL-*.txt"; DestDir: "{app}\fonts"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\VF9 Bar"; Filename: "{app}\vf9bar.exe"; WorkingDir: "{app}"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "VF9 Bar"; ValueData: """{app}\vf9bar.exe"""; Tasks: autostart

[Run]
Filename: "{app}\vf9bar.exe"; Description: "{cm:LaunchProgram,VF9 Bar}"; Flags: nowait postinstall skipifsilent

[Code]
var
  First, Begun: Boolean;

function Fresh(): Boolean;
begin
  Result := First;
end;

{ Started by the program itself, to bring a new version. }
function Updating(): Boolean;
begin
  Result := ExpandConstant('{param:UPDATE|0}') = '1';
end;

function InitializeSetup(): Boolean;
begin
  First := not RegKeyExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{2440D0C8-A404-4750-9BE7-142E2303C125}_is1');
  Result := True;
end;

{ A program that runs cannot be opened for writing. }
function Free(const Name: String): Boolean;
var
  F: TFileStream;
begin
  try
    F := TFileStream.Create(Name, fmOpenReadWrite or fmShareExclusive);
    F.Free;
    Result := True;
  except
    Result := False;
  end;
end;

{ Ask the running copy to leave. It gives the Windows taskbar back first, and so does its helper; both have the file open until then. }
function Closed(): Boolean;
var
  Exe: String;
  Code, I: Integer;
begin
  Exe := ExpandConstant('{app}\vf9bar.exe');
  Result := True;
  if not FileExists(Exe) then
    Exit;
  { Not waiting for it: a damaged copy may never end. }
  Exec(Exe, '--quit', '', SW_HIDE, ewNoWait, Code);
  Sleep(300);
  for I := 1 to 150 do
  begin
    Result := Free(Exe);
    if Result then
      Exit;
    Sleep(200);
  end;
end;

{ The language chosen here is the one of the program, too. }
procedure CurStepChanged(Step: TSetupStep);
var
  Dir: String;
  Code: Integer;
begin
  { A copy that was only downloaded may run from elsewhere. The new one could not start next to it. }
  if (Step = ssPostInstall) and First then
    Exec(ExpandConstant('{app}\vf9bar.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Dir := ExpandConstant('{localappdata}\VF9 Bar');
  if (Step = ssPostInstall) and First and not FileExists(Dir + '\config.toml') and ForceDirectories(Dir) then
    SaveStringToFile(Dir + '\config.toml', '[general]' + #10 + 'language = "' + ActiveLanguage() + '"' + #10, False);
end;

{ Not as our child: a copy that was started by an older setup hands its restrictions on to the setup it starts, and so to the new copy. }
procedure StartBar(const Exe: String);
var
  Code, I: Integer;
begin
  if Exec(ExpandConstant('{win}\explorer.exe'), '"' + Exe + '"', '', SW_SHOWNORMAL, ewNoWait, Code) then
    for I := 1 to 50 do
    begin
      { The window of a running copy that hears about the system. }
      if FindWindowByClassName('VF9BarHost') <> 0 then
        Exit;
      Sleep(200);
    end;
  { No Explorer, no answer. }
  Exec(Exe, '', ExpandConstant('{app}'), SW_SHOWNORMAL, ewNoWait, Code);
end;

{ After an update the bar is back, with the new version or, if that did not work, with the old one. }
procedure DeinitializeSetup();
var
  Exe: String;
  I: Integer;
begin
  if not (Updating() and Begun) then
    Exit;
  Exe := ExpandConstant('{app}\vf9bar.exe');
  { Whoever looks for viruses may be reading it. After a while it is started anyway: next to a running copy it does no harm. }
  for I := 1 to 50 do
  begin
    if Free(Exe) then
      Break;
    Sleep(200);
  end;
  StartBar(Exe);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Begun := True;
  if Closed() then
    Result := ''
  else
    Result := CustomMessage('Busy');
end;

function InitializeUninstall(): Boolean;
var
  Exe: String;
  Code, I: Integer;
begin
  Result := Closed();
  if Result then
  begin
    { If the program and its helper were both ended by force, nobody has given the Windows taskbar back yet. }
    Exe := ExpandConstant('{app}\vf9bar.exe');
    if FileExists(Exe) and Exec(Exe, '--restore', '', SW_HIDE, ewNoWait, Code) then
      for I := 1 to 50 do
      begin
        Sleep(200);
        if Free(Exe) then
          Break;
      end;
  end;
  if not Result then
    SuppressibleMsgBox(CustomMessage('Busy'), mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step <> usPostUninstall then
    Exit;
  { Set by the program when "Start with Windows" is on. }
  RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'VF9 Bar');
  RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'VF9 Bar');
  { Notes of the program to itself, and copies of what is elsewhere. }
  DeleteFile(ExpandConstant('{localappdata}\VF9 Bar\update.json'));
  DeleteFile(ExpandConstant('{localappdata}\VF9 Bar\crash.txt'));
  DelTree(ExpandConstant('{localappdata}\VF9 Bar\update'), True, True, True);
  DelTree(ExpandConstant('{localappdata}\VF9 Bar\calendars'), True, True, True);
  if DirExists(ExpandConstant('{localappdata}\VF9 Bar')) then
    if SuppressibleMsgBox(CustomMessage('DropData'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
      DelTree(ExpandConstant('{localappdata}\VF9 Bar'), True, True, True);
end;
