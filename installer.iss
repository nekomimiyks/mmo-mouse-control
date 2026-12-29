#ifndef AppVersion
  #error AppVersion is required
#endif
#ifndef AppExe
  #error AppExe is required
#endif
#ifndef OutputFolder
  #error OutputFolder is required
#endif

[Setup]
AppId={{41D603A5-E847-4039-B439-F667504F9A10}
AppName={code:ProductTitle}
VersionInfoProductName=MMO Mouse Control
VersionInfoDescription=MMO Mouse Control Setup
AppVersion={#AppVersion}
AppPublisher=nekomimiyks
AppPublisherURL=https://github.com/nekomimiyks/mmo-mouse-control
AppSupportURL=https://github.com/nekomimiyks/mmo-mouse-control/issues
DefaultDirName={localappdata}\Programs\MMO Mouse Control
DefaultGroupName={code:ProductTitle}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
UninstallDisplayIcon={app}\MMOMouseControl.exe
SetupIconFile=source\assets\icon.ico
OutputDir={#OutputFolder}
OutputBaseFilename=MMOMouseControl-Setup-{#AppVersion}-x64
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
WizardStyle=modern

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"

[CustomMessages]
en.LegacyTitle=Keep settings from the portable version
en.LegacyDescription=Choose the previous app folder, if you used the standalone EXE.
en.LegacyHelp=The installer copies saved drafts and shortcuts if they are found in the selected folder and no copy is already saved. For a new installation, keep the suggested folder.
en.LaunchQuestion=Start MMO Mouse Control now?
en.LaunchFailed=The app could not be started. Open it from the Start menu.
en.CopyFailed=An old setting could not be copied. The original files are still in the previous app folder.
en.CloseFailed=MMO Mouse Control could not finish closing. Save your changes or respond to any prompt in the app, then close it and try again.
ja.LegacyTitle=ポータブル版から設定を引き継ぐ
ja.LegacyDescription=旧版のEXEを使っていた場合は、そのフォルダーを選べます。
ja.LegacyHelp=選んだフォルダーに保存済みの下書きやショートカットがあり、移行先に同じファイルがなければコピーします。新規インストールの場合は初期値のまま進んでください。
ja.LaunchQuestion=今すぐアプリを起動しますか？
ja.LaunchFailed=アプリを起動できませんでした。スタートメニューから開いてください。
ja.CopyFailed=一部の設定をコピーできませんでした。元のファイルは旧アプリのフォルダーにあります。
ja.CloseFailed=MMO Mouse Controlを終了できませんでした。アプリの確認画面に応答するか、設定を保存して終了してから、もう一度更新してください。

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "MMOMouseControl.exe"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD_PARTY.md"; DestDir: "{app}"; Flags: ignoreversion

[INI]
Filename: "{app}\.mmo-first-launch"; Section: "Installation"; Key: "Pending"; String: "1"; Check: IsFreshInstall
Filename: "{app}\.mmo-installed"; Section: "Installation"; Key: "Managed"; String: "1"

[UninstallDelete]
Type: files; Name: "{app}\.mmo-first-launch"
Type: files; Name: "{app}\.mmo-installed"

[Icons]
Name: "{autodesktop}\{code:ProductTitle}"; Filename: "{app}\MMOMouseControl.exe"; WorkingDir: "{app}"; Check: ShouldCreateDesktopLink
Name: "{autoprograms}\{code:ProductTitle}"; Filename: "{app}\MMOMouseControl.exe"

[Code]
var
  CreateDesktopLink: Boolean;
  PreviousTitle: String;

function WindowsUILanguage: Word;
  external 'GetUserDefaultUILanguage@kernel32.dll stdcall';

function ProductTitle(Param: String): String;
var
  Lang: Word;
begin
  Lang := WindowsUILanguage;
  case Lang and $3FF of
    $11: Result := 'MMO Mouse Control – 多ボタンマウス設定';
    $12: Result := 'MMO Mouse Control – 다버튼 마우스 설정';
    $04: if (Lang = $0404) or (Lang = $0C04) or (Lang = $1404) or (Lang = $7C04) then
           Result := 'MMO Mouse Control – 多鍵滑鼠設定'
         else Result := 'MMO Mouse Control – 多键鼠标设置';
    $07: Result := 'MMO Mouse Control – Mehrtastenmaus konfigurieren';
    $0C: Result := 'MMO Mouse Control – Réglages de souris multibouton';
    $0A: Result := 'MMO Mouse Control – Ajustes de ratón multibotón';
    $16: Result := 'MMO Mouse Control – Configuração de mouse multibotão';
  else Result := 'MMO Mouse Control – Multi-Button Mouse Settings';
  end;
end;

function ShouldCreateDesktopLink: Boolean;
begin
  Result := CreateDesktopLink;
end;

function OwnLink(Path: String): Boolean;
var
  Shell, Link: Variant;
begin
  Result := False;
  if not FileExists(Path) then Exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Link := Shell.CreateShortcut(Path);
    Result := (CompareText(Link.TargetPath, ExpandConstant('{app}\MMOMouseControl.exe')) = 0) and
              (Link.Arguments = '');
  except
    Log('Could not verify shortcut ' + Path);
  end;
end;

procedure RegisterPreviousData(PreviousDataKey: Integer);
begin
  SetPreviousData(PreviousDataKey, 'ShortcutTitle', ProductTitle(''));
end;

procedure CheckInstall;
begin
  { Check before [Files] replaces the executable, including on silent upgrades. }
  PreviousTitle := GetPreviousData('ShortcutTitle', 'MMO Mouse Control');
  if (ExtractFileName(PreviousTitle) <> PreviousTitle) or
     (Pos('MMO Mouse Control – ', PreviousTitle) <> 1) then
    PreviousTitle := 'MMO Mouse Control';
  CreateDesktopLink :=
    not RegKeyExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{41D603A5-E847-4039-B439-F667504F9A10}_is1') and
    not FileExists(ExpandConstant('{app}\MMOMouseControl.exe')) and
    not FileExists(ExpandConstant('{app}\.mmo-installed')) and
    not FileExists(ExpandConstant('{autodesktop}\MMO Mouse Control.lnk')) and
    not FileExists(ExpandConstant('{autodesktop}\{code:ProductTitle}.lnk'));
end;

procedure MigrateLinks;
var
  OldDesktop, NewDesktop, OldStart: String;
begin
  OldDesktop := ExpandConstant('{autodesktop}\') + PreviousTitle + '.lnk';
  NewDesktop := ExpandConstant('{autodesktop}\{code:ProductTitle}.lnk');
  OldStart := ExpandConstant('{autoprograms}\') + PreviousTitle + '.lnk';
  if (PreviousTitle <> ProductTitle('')) and OwnLink(OldStart) and OwnLink(ExpandConstant('{autoprograms}\{code:ProductTitle}.lnk')) then
    DeleteFile(OldStart);
  if OwnLink(OldDesktop) and not FileExists(NewDesktop) then
    RenameFile(OldDesktop, NewDesktop);
end;

procedure RemoveMigratedLink;
var
  Path: String;
begin
  Path := ExpandConstant('{autodesktop}\{code:ProductTitle}.lnk');
  if OwnLink(Path) then DeleteFile(Path);
end;


const
  ProcessQueryLimitedInformation = $1000;
  ProcessSynchronize = $100000;
  CloseWindowMessage = $0010;
  WaitSignaled = 0;
  CloseTimeoutMs = 20000;

var
  LegacyPage: TInputDirWizardPage;
  FreshInstall: Boolean;

function IsFreshInstall: Boolean;
begin
  Result := FreshInstall;
end;

function GetWindowThreadProcessId(Window: HWND; var ProcessId: Cardinal): Cardinal;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenProcess(Access: Cardinal; InheritHandle: Integer; ProcessId: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function QueryFullProcessImageName(Process: THandle; Flags: Cardinal; ImageName: String; var Size: Cardinal): Integer;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function GetPackageFullName(Process: THandle; var Length: Cardinal; Name: NativeUInt): Integer;
  external 'GetPackageFullName@kernel32.dll stdcall';
function PostWindowMessage(Window: HWND; Message: Cardinal; WParam, LParam: NativeUInt): Integer;
  external 'PostMessageW@user32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Milliseconds: Cardinal): Cardinal;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): Integer;
  external 'CloseHandle@kernel32.dll stdcall';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  TargetPath, ImageName, LegacySource, UpdateProcess: String;
  Window: HWND;
  ProcessId, CurrentProcessId, Size, PackageLength: Cardinal;
  Process: THandle;
begin
  Result := '';
  TargetPath := ExpandConstant('{app}\MMOMouseControl.exe');
  Window := FindWindowByWindowName('MMO Mouse Control');
  if Window = 0 then Window := FindWindowByWindowName('MMO Mouse Control – 多ボタンマウス設定');
  if Window = 0 then Window := FindWindowByWindowName('MMO Mouse Control – Multi-Button Mouse Settings');
  if Window = 0 then Window := FindWindowByWindowName('MMO Mouse Control – 다버튼 마우스 설정');
  if Window = 0 then Window := FindWindowByWindowName('MMO Mouse Control – 多键鼠标设置');
  if Window = 0 then Window := FindWindowByWindowName('MMO Mouse Control – 多鍵滑鼠設定');
  if Window = 0 then Window := FindWindowByWindowName('MMO Mouse Control – Mehrtastenmaus konfigurieren');
  if Window = 0 then Window := FindWindowByWindowName('MMO Mouse Control – Réglages de souris multibouton');
  if Window = 0 then Window := FindWindowByWindowName('MMO Mouse Control – Ajustes de ratón multibotón');
  if Window = 0 then Window := FindWindowByWindowName('MMO Mouse Control – Configuração de mouse multibotão');
  if Window = 0 then
    Exit;
  if GetWindowThreadProcessId(Window, ProcessId) = 0 then
    Exit;
  Process := OpenProcess(ProcessQueryLimitedInformation or ProcessSynchronize, 0, ProcessId);
  if Process = 0 then
    Exit; { Restart Manager handles any file that is still in use. }
  try
    Size := 32768;
    SetLength(ImageName, Size);
    if QueryFullProcessImageName(Process, 0, ImageName, Size) = 0 then
      Exit;
    SetLength(ImageName, Size);
    if CompareText(ImageName, TargetPath) <> 0 then begin
      { An in-app update may have been started by a portable copy. }
      PackageLength := 0;
      if GetPackageFullName(Process, PackageLength, 0) <> 15700 then
        Exit; { Only an unpackaged portable instance may be closed here. }
      UpdateProcess := ExpandConstant('{param:UPDATEPID|}');
      if UpdateProcess <> '' then begin
        if (IntToStr(ProcessId) <> UpdateProcess) or
           (CompareText(ImageName, ExpandConstant('{param:UPDATEEXE|}')) <> 0) then
          Exit;
      end else begin
        { Releases through 0.12.6 only supply the folder of the running EXE. }
        LegacySource := ExpandConstant('{param:LEGACYDIR|}');
        if (LegacySource = '') or
           (CompareText(ImageName, AddBackslash(LegacySource) + 'MMOMouseControl.exe') <> 0) then
          Exit;
      end;
    end;
    if WaitForSingleObject(Process, 0) = WaitSignaled then
      Exit;
    if (GetWindowThreadProcessId(Window, CurrentProcessId) <> 0) and
       (CurrentProcessId = ProcessId) and
       (PostWindowMessage(Window, CloseWindowMessage, 0, 0) <> 0) then begin
      Log('Requested a normal shutdown of the installed MMO Mouse Control.');
      if WaitForSingleObject(Process, CloseTimeoutMs) = WaitSignaled then begin
        Log('The installed MMO Mouse Control exited before the update.');
        Exit;
      end;
    end;
    Result := CustomMessage('CloseFailed');
  finally
    CloseHandle(Process);
  end;
end;

procedure InitializeWizard;
var
  PreviousFolder: String;
begin
  LegacyPage := CreateInputDirPage(wpSelectDir, CustomMessage('LegacyTitle'),
    CustomMessage('LegacyDescription'), CustomMessage('LegacyHelp'), False, '');
  LegacyPage.Add('');
  PreviousFolder := ExpandConstant('{param:LEGACYDIR|}');
  if not DirExists(PreviousFolder) then
    PreviousFolder := ExpandConstant('{src}');
  LegacyPage.Values[0] := PreviousFolder;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = LegacyPage.ID) and (Trim(LegacyPage.Values[0]) <> '') and
     not DirExists(Trim(LegacyPage.Values[0])) then begin
    MsgBox(SetupMessage(msgInvalidPath), mbError, MB_OK);
    Result := False;
  end;
end;

procedure CopySetting(const SourceDir, DataDir, FileName: String);
var
  FromFile, ToFile: String;
begin
  FromFile := AddBackslash(SourceDir) + FileName;
  ToFile := AddBackslash(DataDir) + FileName;
  if FileExists(FromFile) and not FileExists(ToFile) then
    if not ForceDirectories(DataDir) or not FileCopy(FromFile, ToFile, True) then
      SuppressibleMsgBox(CustomMessage('CopyFailed'), mbInformation, MB_OK, IDOK);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  SourceDir, DataRoot: String;
  ResultCode: Integer;
begin
  if CurStep = ssInstall then CheckInstall;
  if CurStep = ssPostInstall then MigrateLinks;
  if CurStep = ssInstall then
    FreshInstall := not FileExists(ExpandConstant('{app}\.mmo-installed'));
  if CurStep = ssPostInstall then begin
    SourceDir := Trim(LegacyPage.Values[0]);
    if SourceDir <> '' then begin
      DataRoot := GetEnv('LOCALAPPDATA');
      if DataRoot = '' then
        DataRoot := ExpandConstant('{localappdata}');
      CopySetting(SourceDir, AddBackslash(DataRoot) + 'MMOMouseControl', 'm908.draft');
      CopySetting(SourceDir, AddBackslash(DataRoot) + 'MMOMouseControl', 'm908-custom.txt');
      CopySetting(SourceDir, AddBackslash(DataRoot) + 'G600rControl', 'g600-custom.txt');
    end;
  end;
  if (CurStep = ssDone) and not WizardSilent then begin
    if MsgBox(CustomMessage('LaunchQuestion'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      if not Exec(ExpandConstant('{app}\MMOMouseControl.exe'), '',
                  ExpandConstant('{app}'), SW_SHOWNORMAL, ewNoWait, ResultCode) then
        MsgBox(CustomMessage('LaunchFailed'), mbError, MB_OK);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then RemoveMigratedLink;
end;
