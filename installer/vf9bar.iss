; The setup of VF9 Bar, made with Inno Setup 6. Build the program first, then: installer\build.ps1
; For the current user only, so no administrator rights are needed.
#ifndef Exe
  #define Exe "..\target\release\vf9bar.exe"
#endif
; The program that reads the temperature of the processor is built next to it.
#define Sensors ExtractFilePath(Exe) + "vf9bar-sensors.exe"
#define Version GetVersionNumbersString(Exe)
#define Short Copy(Version, 1, RPos(".", Version) - 1)

[Setup]
AppId={{2440D0C8-A404-4750-9BE7-142E2303C125}
AppName=VF9 Bar
AppVersion={#Short}
AppPublisher=VF9
AppPublisherURL=https://github.com/iF9i/vf9-bar
AppSupportURL=https://github.com/iF9i/vf9-bar/issues
VersionInfoVersion={#Version}
DefaultDirName={autopf}\VF9 Bar
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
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

[Messages]
en.WinVersionTooLowError=VF9 Bar requires Windows 10 version 2004 (build 19041) or later.
ar.WinVersionTooLowError=يتطلب VF9 Bar نظام Windows 10 الإصدار 2004 (النسخة 19041) أو أحدث.
pl.WinVersionTooLowError=VF9 Bar wymaga systemu Windows 10 w wersji 2004 (kompilacja 19041) lub nowszej.

[CustomMessages]
en.Busy=VF9 Bar is still running. Close it (right-click the bar, Quit) and try again.
ar.Busy=ما زال VF9 Bar يعمل. أغلقه (انقر بالزر الأيمن على الشريط ثم إنهاء) وحاول من جديد.
pl.Busy=VF9 Bar nadal działa. Zamknij go (prawy przycisk na pasku, Zakończ) i spróbuj ponownie.
en.DropData=Delete your VF9 Bar settings, notes and clipboard list too?
ar.DropData=هل تريد أيضًا حذف إعدادات VF9 Bar وملاحظاتك وقائمة الحافظة؟
pl.DropData=Usunąć też ustawienia VF9 Bar, notatki i listę schowka?

en.DropHelper=Remove the processor temperature helper too? The PawnIO driver stays; uninstall it in Windows under Installed apps.
ar.DropHelper=هل تريد أيضًا إزالة الأداة المساعدة لحرارة المعالج؟ يبقى برنامج التشغيل PawnIO، واحذفه في Windows من التطبيقات المثبتة.
pl.DropHelper=Usunąć też program pomocniczy do temperatury procesora? Sterownik PawnIO zostaje; odinstalujesz go w Windows, w Zainstalowanych aplikacjach.

en.HelperFailed=Could not remove the temperature helper. VF9 Bar is still installed.
ar.HelperFailed=تعذرت إزالة أداة قياس الحرارة. ما زال VF9 Bar مثبتًا.
pl.HelperFailed=Nie udało się usunąć programu do pomiaru temperatury. VF9 Bar jest nadal zainstalowany.

en.Autostart=Start VF9 Bar with Windows
ar.Autostart=تشغيل VF9 Bar مع Windows
pl.Autostart=Uruchamiaj VF9 Bar razem z Windows

[Tasks]
; Asked once. Later it is a switch in the settings of the program, which a new version leaves as it is.
Name: autostart; Description: "{cm:Autostart}"; Check: Fresh

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "vf9bar.exe"; Flags: ignoreversion
; Only a file to begin with. As a service it runs from a folder of its own, which it makes when somebody wants it.
Source: "{#Sensors}"; DestDir: "{app}"; DestName: "vf9bar-sensors.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY.md"; DestDir: "{app}"; DestName: "THIRD-PARTY.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\VF9Bar-source.zip"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\crates\sensors\res\LGPL-2.1.txt"; DestDir: "{app}"; Flags: ignoreversion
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

{ The service that reads the temperature of the processor. Only an administrator can take it away, so Windows asks. Without anybody there to
  answer it stays: nothing starts it any more, and the next VF9 Bar finds it. }
procedure RemoveHelper();
var
  Exe: String;
  Code: Integer;
  Started: Boolean;
begin
  Exe := ExpandConstant('{app}\vf9bar-sensors.exe');
  if not FileExists(Exe) or not RegKeyExists(HKLM64, 'SYSTEM\CurrentControlSet\Services\VF9BarSensors') then
    Exit;
  if IsAdmin() then
    Started := Exec(Exe, '--remove', '', SW_HIDE, ewWaitUntilTerminated, Code)
  else
  begin
    if UninstallSilent() then
      Exit;
    if MsgBox(CustomMessage('DropHelper'), mbConfirmation, MB_YESNO) <> IDYES then
      Exit;
    Started := ShellExec('runas', Exe, '--remove', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
  if not Started or (Code <> 0) then
  begin
    if UninstallSilent() then
      Exit;
    MsgBox(CustomMessage('HelperFailed'), mbError, MB_OK);
    Abort;
  end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then
    RemoveHelper();
  if Step <> usPostUninstall then
    Exit;
  { Set by the program when "Start with Windows" is on. }
  RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'VF9 Bar');
  RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'VF9 Bar');
  { Notes of the program to itself, and copies of what is elsewhere. }
  DeleteFile(ExpandConstant('{localappdata}\VF9 Bar\update.json'));
  DeleteFile(ExpandConstant('{localappdata}\VF9 Bar\crash.txt'));
  DeleteFile(ExpandConstant('{localappdata}\VF9 Bar\start.txt'));
  DelTree(ExpandConstant('{localappdata}\VF9 Bar\update'), True, True, True);
  DeleteFile(ExpandConstant('{localappdata}\VF9 Bar\helper\PawnIO_setup.exe'));
  RemoveDir(ExpandConstant('{localappdata}\VF9 Bar\helper'));
  DelTree(ExpandConstant('{localappdata}\VF9 Bar\calendars'), True, True, True);
  if DirExists(ExpandConstant('{localappdata}\VF9 Bar')) then
    if SuppressibleMsgBox(CustomMessage('DropData'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
      DelTree(ExpandConstant('{localappdata}\VF9 Bar'), True, True, True);
end;
