; Spotirust Windows Installer (Inno Setup 6)
; Per-user installation (no admin prompt required), reversible spotify: URI
; protocol handler, and optional reversible replacement of standard Spotify.

#define MyAppName "Spotirust"
#define MyAppVersion GetStringFileInfo("..\..\target\release\spotifast.exe", "ProductVersion")
#define MyAppPublisher "Spotirust"
#define MyAppExeName "Spotirust.exe"

[Setup]
AppId={{8F6D7B3C-2E94-4A11-9D3E-6B9F2E4A10C9}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
#define NumericVersion GetVersionNumbersString("..\..\target\release\spotifast.exe")
VersionInfoVersion={#NumericVersion}
VersionInfoProductVersion={#NumericVersion}
UsePreviousAppDir=yes
DisableDirPage=auto
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\dist
OutputBaseFilename=Spotirust-Setup
SetupIconFile=spotifast.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/max
SolidCompression=yes
#if Ver >= EncodeVer(6, 7, 0)
WizardStyle=modern dynamic
WizardImageFileDynamicDark=spotify_icon.png
WizardImageBackColorDynamicDark=$121212
#else
WizardStyle=modern
#endif
WizardImageFile=spotify_icon.png
WizardImageStretch=no
WizardImageBackColor=$121212
; Only request a normal exit from the installed client.
CloseApplications=no
ChangesAssociations=yes
; Never replay a previous integration choice over a later in-app opt-out.
UsePreviousTasks=no
RestartApplications=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
russian.AppBusy=Не удалось заменить Spotirust.exe. Выбери «Выйти» в меню Spotirust рядом с часами и повтори попытку. Если приложение уже закрыто, проверь права на папку и доступ к файлу.
english.AppBusy=Setup cannot replace Spotirust.exe. Choose Quit from the Spotirust tray menu and try again. If the app has already quit, check folder permissions and file access.
russian.TaskDesktop=Создать ярлык Spotirust на Рабочем столе
english.TaskDesktop=Create a Spotirust desktop shortcut
russian.TaskKeep=Оставить текущие настройки ссылок и автозапуска
english.TaskKeep=Keep current link and startup settings
russian.TaskProtocol=Открывать ссылки spotify: в Spotirust
english.TaskProtocol=Open spotify: links in Spotirust
russian.TaskReplace=Ссылки spotify: и автозапуск Spotirust вместо Spotify
english.TaskReplace=Use Spotirust for spotify: links and startup instead of Spotify
russian.LaunchApp=Запустить Spotirust
english.LaunchApp=Launch Spotirust
russian.AskLinks=Открывать ссылки Spotify в Spotirust?
english.AskLinks=Open Spotify links in Spotirust?
russian.LinkInfo=Зарегистрируем Spotirust и откроем настройки Windows. Выберите Spotirust для HTTPS. Он получит все внешние HTTPS-ссылки и передаст остальные сайты прежнему браузеру.
english.LinkInfo=Setup will register Spotirust and open Windows Settings. Choose Spotirust for HTTPS. It receives all external HTTPS links and forwards other sites to your previous browser.
russian.ChoosePlayer=Для протокола SPOTIFY выберите Spotirust.
english.ChoosePlayer=Choose Spotirust for the SPOTIFY protocol.
russian.WebReady=Для Discord выберите Spotirust для HTTPS. Если ссылки открывает Spotify, отключите для него только open.spotify.com.
english.WebReady=For Discord, choose Spotirust for HTTPS. If Spotify still opens, turn off only open.spotify.com for Spotify.
russian.WebButton=Discord (HTTPS)
english.WebButton=Discord (HTTPS)
russian.WebManual=В приложениях по умолчанию Windows найдите Spotirust Links и выберите его для HTTPS.
english.WebManual=Find Spotirust Links in Windows Default apps and select it for HTTPS.
russian.WebSkipped=Не удалось добавить Spotirust Links. Проверьте браузер по умолчанию и повторите попытку в настройках Spotirust.
english.WebSkipped=Could not add Spotirust Links. Check your default browser and retry in Spotirust settings.
russian.ActivePlayer=Spotirust установлен. Ссылки spotify: теперь открываются в Spotirust.
english.ActivePlayer=Spotirust is installed and now opens spotify: links.

russian.Integration=Интеграция со Spotify (HTTPS-ссылки открывает браузер)
english.Integration=Spotify integration (HTTPS links open in your browser)
russian.RestoreBrowser=Выберите прежний браузер для ссылок, которые сейчас открывает Spotirust Links. Вернитесь сюда для проверки.
english.RestoreBrowser=Choose your previous browser for the links still assigned to Spotirust Links. Return here to check the change.
russian.PickBrowser=Выбрать браузер
english.PickBrowser=Choose a browser
russian.RemoveAnyway=Всё равно удалить
english.RemoveAnyway=Uninstall anyway
russian.BrowserManual=Откройте «Приложения по умолчанию» в Windows и выберите браузер для HTTP и HTTPS.
english.BrowserManual=Open Default apps in Windows and select a browser for HTTP and HTTPS.
russian.IntegrationError=Не удалось изменить интеграцию Windows. Изменения реестра отменены.
english.IntegrationError=Windows integration failed. Registry changes were rolled back.

russian.PlayerButton=Протокол SPOTIFY
english.PlayerButton=SPOTIFY protocol
russian.SiteButton=Приложения для веб-сайтов
english.SiteButton=Apps for websites
russian.PlayerManual=В приложениях по умолчанию выберите Spotirust для SPOTIFY.
english.PlayerManual=In Default apps, choose Spotirust for SPOTIFY.
russian.SitesManual=Откройте «Параметры → Приложения → Приложения для веб-сайтов».
english.SitesManual=Open Settings → Apps → Apps for websites.
russian.Recheck=После выбора браузера нажмите «ОК». Чтобы прервать удаление, нажмите «Отмена».
english.Recheck=After choosing your browser, select OK to check again. Cancel stops removal.
russian.RestoreSite=Если вы отключили open.spotify.com для Spotify при установке, включите его снова в разделе «Приложения для веб-сайтов». Открыть этот раздел?
english.RestoreSite=If you turned off open.spotify.com for Spotify during setup, turn it back on in Apps for websites. Open that page?
russian.RestorePlayer=Если вы выбрали Spotirust для SPOTIFY в Windows, можно вернуть прежний плеер. Открыть выбор плеера?
english.RestorePlayer=If you chose Spotirust for SPOTIFY in Windows, you can select your previous player. Open the player settings?
russian.ReturnToRemoval=Вернитесь сюда после выбора в Windows. Нажмите «ОК», чтобы продолжить удаление, или «Отмена», чтобы остановиться.
english.ReturnToRemoval=Return here after making your choice in Windows. Select OK to continue removal or Cancel to stop.
[Tasks]
Name: "desktopicon"; Check: OfferDesktopIcon; Description: "{cm:TaskDesktop}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "keepintegration"; Description: "{cm:TaskKeep}"; GroupDescription: "{cm:Integration}"; Check: WizardSilent; Flags: exclusive
Name: "spotifyproto"; Description: "{cm:TaskProtocol}"; GroupDescription: "{cm:Integration}"; Check: WizardSilent; Flags: exclusive unchecked
Name: "replacespotify"; Description: "{cm:TaskReplace}"; GroupDescription: "{cm:Integration}"; Check: WizardSilent; Flags: exclusive unchecked

[Files]
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\..\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\spotifast.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "spotirust-installer.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "spotifast.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\spotifast.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\spotifast.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent

[Code]
// Start of replacement preflight. Open the existing file without truncation.
// Use its volume and file index so another installation is left alone.
type
  TInstalledFile = record
    Attributes, CreatedLow, CreatedHigh, AccessLow, AccessHigh: Cardinal;
    WrittenLow, WrittenHigh, Volume, SizeHigh, SizeLow: Cardinal;
    Links, IndexHigh, IndexLow: Cardinal;
  end;

function OpenInstalledFile(Name: string; Access, Sharing: Cardinal;
  Security: Integer; Creation, Flags: Cardinal; Template: THandle): THandle;
  external 'CreateFileW@kernel32.dll stdcall';
function InstalledInfo(FileHandle: THandle; var Info: TInstalledFile): Boolean;
  external 'GetFileInformationByHandle@kernel32.dll stdcall';
function OpenQuitEvent(Access: Cardinal; Inherit: Integer; Name: string): THandle;
  external 'OpenEventW@kernel32.dll stdcall';
function SignalQuit(EventHandle: THandle): Boolean;
  external 'SetEvent@kernel32.dll stdcall';
function CloseInstalledHandle(Handle: THandle): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

function RequestInstalledQuit(const Path: string): Boolean;
var
  Info: TInstalledFile;
  Handle: THandle;
  Name: string;
begin
  Result := False;
  Handle := OpenInstalledFile(Path, $80, 7, 0, 3, 0, 0);
  if Handle = THandle(-1) then Exit;
  try
    if not InstalledInfo(Handle, Info) then Exit;
  finally
    CloseInstalledHandle(Handle);
  end;
  Name := 'Local\Spotirust.Quit.' + Format('%.8X.%.8X.%.8X', [Info.Volume, Info.IndexHigh, Info.IndexLow]);
  Handle := OpenQuitEvent(2, 0, Name);
  if Handle = 0 then Exit;
  try
    Result := SignalQuit(Handle);
  finally
    CloseInstalledHandle(Handle);
  end;
end;

function CanReplaceInstalled(const Path: string): Boolean;
var
  Handle: THandle;
begin
  // GENERIC_WRITE and DELETE with OPEN_EXISTING. Never write to the file.
  Handle := OpenInstalledFile(Path, $40010000, 7, 0, 3, 0, 0);
  Result := Handle <> THandle(-1);
  if Result then CloseInstalledHandle(Handle);
end;

function InstalledFileReady: Boolean;
var
  Path: string;
  I, Attempts: Integer;
  Ask: Boolean;
begin
  Path := ExpandConstant('{app}\{#MyAppExeName}');
  Result := True;
  if not FileExists(Path) then Exit;
  if CanReplaceInstalled(Path) then Exit;
  // InitializeUninstall runs before the user confirms removal.
  Ask := not IsUninstaller;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/NOCLOSEAPPLICATIONS') = 0 then Ask := False;
  Attempts := 5;
  if Ask then
    if RequestInstalledQuit(Path) then
    begin
      Log('Spotirust requested a normal exit for replacement');
      Attempts := 150;
    end;
  for I := 1 to Attempts do
  begin
    Sleep(100);
    if CanReplaceInstalled(Path) then Exit;
  end;
  Result := False;
  Log('Spotirust replacement blocked before file changes');
end;

function PrepareToInstall(var NeedsRestart: Boolean): string;
begin
  Result := '';
  if not InstalledFileReady then Result := CustomMessage('AppBusy');
end;
// End of replacement preflight.

// Registering a handler does not override the user's Windows default.
// Ask the shell after registration, without opening a link or playing audio.
function AssocQueryString(Flags, Kind: Cardinal; Scheme: string; Extra: Integer;
  Buffer: string; var Size: Cardinal): Integer;
  external 'AssocQueryStringW@{sys}\shlwapi.dll stdcall';

const
  ASSOCF_IS_PROTOCOL = $1000;
  ASSOCSTR_EXECUTABLE = 2;
  ASSOCF_INIT_FIXED_PROGID = $800;
  ASSOCSTR_FRIENDLYAPPNAME = 4;
  ASSOCSTR_PROGID = 20;

function AssociationName(Flags, Kind: Cardinal; const Name: string): string;
var
  Buffer: string;
  Size: Cardinal;
begin
  Result := '';
  Size := 32768;
  SetLength(Buffer, Size);
  if AssocQueryString(Flags, Kind, Name, 0, Buffer, Size) = 0 then
    if Size > 1 then Result := Copy(Buffer, 1, Size - 1);
end;


function HandlesScheme(const Scheme: string): Boolean;
begin
  // Compare the actual executable so another installation is left alone.
  Result := CompareText(AssociationName(ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, Scheme),
                        ExpandConstant('{app}\{#MyAppExeName}')) = 0;
end;

function BrowserHint(const Scheme: string): string;
var
  ProgID, Name: string;
begin
  Result := '';
  if not RegQueryStringValue(HKCU, 'Software\Spotirust\WebCapabilities', Scheme, ProgID) then Exit;
  if (ProgID = '') or (CompareText(ProgID, 'Spotirust.Web') = 0) then Exit;
  Name := AssociationName(ASSOCF_INIT_FIXED_PROGID, ASSOCSTR_FRIENDLYAPPNAME, ProgID);
  if (Name <> '') and (Length(Name) <= 80) and (Pos(#13, Name) = 0) and (Pos(#10, Name) = 0) then
    Result := #13#10 + Uppercase(Scheme) + ' → ' + Name;
end;

// An upgrade leaves existing shortcuts alone, including a deleted icon.
function OfferDesktopIcon: Boolean;
begin
  Result := not FileExists(ExpandConstant('{app}\{#MyAppExeName}'));
end;

// The packaging script checks the exact compressed files. Exit before
// creating the wizard, writing settings or launching any payload.
procedure CheckPayload(const Name: String);
begin
  ExtractTemporaryFile(Name);
  Log('Spotirust payload ' + Name + ' ' +
      GetSHA256OfFile(ExpandConstant('{tmp}\') + Name));
end;

function InitializeSetup: Boolean;
begin
  Result := ExpandConstant('{param:SPOTIRUSTVERIFY|}') <> '1';
  if Result then Exit;
  CheckPayload('LICENSE.txt');
  CheckPayload('THIRD-PARTY-NOTICES.txt');
  CheckPayload('{#MyAppExeName}');
  CheckPayload('spotirust-installer.txt');
  CheckPayload('spotifast.ico');
end;

// The client owns the registry transaction and the typed rollback journal.
// Run it before removing its executable. Never terminate unrelated processes.
function ApplyIntegration(const Mode: string): Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{app}\{#MyAppExeName}'), Mode, '', SW_HIDE,
                 ewWaitUntilTerminated, Code) and (Code = 0);
end;

var
  RegisteredLinks, FreshInstall, OfferedWeb, WebReady: Boolean;
  WebButton, PlayerButton, SiteButton: TNewButton;
  OpenedSettings: Boolean;

procedure OpenSettings(const Address, Help: string);
var
  Code: Integer;
begin
  if not ShellExec('open', Address, '', '', SW_SHOWNORMAL, ewNoWait, Code) then
    MsgBox(CustomMessage(Help), mbInformation, MB_OK);
end;

procedure ChoosePlayer(Sender: TObject);
begin
  if not WizardSilent and RegisteredLinks then
    OpenSettings('ms-settings:defaultapps?registeredAppUser=Spotirust', 'PlayerManual');
end;

procedure ChooseSite(Sender: TObject);
begin
  if not WizardSilent and WebReady then
    OpenSettings('ms-settings:appsforwebsites', 'SitesManual');
end;

procedure ChooseWebLinks(Sender: TObject);
begin
  if WizardSilent or not WebReady then Exit;
  OpenSettings('ms-settings:defaultapps?registeredAppUser=Spotirust%20Links', 'WebManual');
end;

function FinishButton(const Caption: string): TNewButton;
begin
  Result := TNewButton.Create(WizardForm);
  Result.Parent := WizardForm.RunList.Parent;
  Result.Caption := CustomMessage(Caption);
end;

procedure LayoutFinishPage;
var
  X, Y, W, H, Gap, Bottom: Integer;
begin
  WizardForm.AdjustLabelHeight(WizardForm.FinishedLabel);
  X := WizardForm.FinishedLabel.Left;
  W := WizardForm.FinishedLabel.Width;
  H := WizardForm.NextButton.Height + ScaleY(4);
  Gap := ScaleY(6);
  Y := WizardForm.FinishedLabel.Top + WizardForm.FinishedLabel.Height + Gap;
  Bottom := WizardForm.RunList.Top + WizardForm.RunList.Height;
  if PlayerButton = nil then
  begin
    PlayerButton := FinishButton('PlayerButton');
    PlayerButton.OnClick := @ChoosePlayer;
  end;
  if WebReady then
  begin
    if WebButton = nil then
    begin
      WebButton := FinishButton('WebButton');
      WebButton.OnClick := @ChooseWebLinks;
      SiteButton := FinishButton('SiteButton');
      SiteButton.OnClick := @ChooseSite;
    end;
    WebButton.SetBounds(X, Y, (W - Gap) div 2, H);
    PlayerButton.SetBounds(X + WebButton.Width + Gap, Y, W - WebButton.Width - Gap, H);
    Y := Y + H + Gap;
    SiteButton.SetBounds(X, Y, W, H);
  end
  else
    PlayerButton.SetBounds(X, Y, W, H);
  Y := Y + H + Gap;
  WizardForm.RunList.Top := Y;
  WizardForm.RunList.Height := Bottom - Y;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpFinished) and RegisteredLinks and not WizardSilent then
  begin
    if not HandlesScheme('spotify') then
      WizardForm.FinishedLabel.Caption := CustomMessage('ChoosePlayer')
    else
      WizardForm.FinishedLabel.Caption := CustomMessage('ActivePlayer');
    if OfferedWeb then
    begin
      if WebReady then
        WizardForm.FinishedLabel.Caption := WizardForm.FinishedLabel.Caption + #13#10#13#10 + CustomMessage('WebReady')
      else
        WizardForm.FinishedLabel.Caption := WizardForm.FinishedLabel.Caption + #13#10#13#10 + CustomMessage('WebSkipped');
    end;
    LayoutFinishPage;
    // The first-install consent explicitly includes opening Settings.
    if OfferedWeb and not OpenedSettings and not WizardSilent then
    begin
      OpenedSettings := True;
      if WebReady and not HandlesScheme('https') then
        ChooseWebLinks(nil)
      else if not HandlesScheme('spotify') then
        ChoosePlayer(nil);
    end;
  end;
end;

function AskLinkMode: string;
begin
  Result := '';
  OfferedWeb := False;
  case TaskDialogMsgBox(CustomMessage('AskLinks'), CustomMessage('LinkInfo'),
      mbConfirmation, MB_YESNOCANCEL, [CustomMessage('TaskProtocol'),
      CustomMessage('TaskReplace'), CustomMessage('TaskKeep')], 0) of
    IDYES: Result := '--register-spotirust';
    IDNO: Result := '--replace-spotify';
  end;
  OfferedWeb := Result <> '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Mode: string;
begin
  if CurStep = ssInstall then
    FreshInstall := not FileExists(ExpandConstant('{app}\{#MyAppExeName}'));
  if CurStep <> ssPostInstall then Exit;
  Mode := '';
  if WizardSilent then
  begin
    if WizardIsTaskSelected('replacespotify') then
      Mode := '--replace-spotify'
    else if WizardIsTaskSelected('spotifyproto') then
      Mode := '--register-spotirust';
  end
  else if FreshInstall then
    Mode := AskLinkMode;
  if Mode = '' then Exit;
  if not ApplyIntegration(Mode) then
    RaiseException(CustomMessage('IntegrationError'));
  RegisteredLinks := True;
  // Registration only makes the router available. Windows owns the default.
  if OfferedWeb then
    WebReady := ApplyIntegration('--register-web-router');
end;

function ConfirmWebRemoval(Http, Https: Boolean): Boolean;
var
  Answer: Integer;
  Schemes, Instructions: string;
begin
  Result := True;
  while Http or Https do
  begin
    if Http and Https then Schemes := 'HTTP + HTTPS'
    else if Https then Schemes := 'HTTPS'
    else Schemes := 'HTTP';
    Instructions := CustomMessage('RestoreBrowser');
    if Http then Instructions := Instructions + BrowserHint('http');
    if Https then Instructions := Instructions + BrowserHint('https');
    Answer := TaskDialogMsgBox('Spotirust Links (' + Schemes + ')', Instructions,
      mbConfirmation, MB_YESNOCANCEL, [CustomMessage('PickBrowser'),
      CustomMessage('RemoveAnyway'), SetupMessage(msgButtonCancel)], 0);
    if Answer = IDNO then Exit;
    Result := False;
    if Answer <> IDYES then Exit;
    OpenSettings('ms-settings:defaultapps?registeredAppUser=Spotirust%20Links', 'BrowserManual');
    if MsgBox(CustomMessage('Recheck'), mbConfirmation, MB_OKCANCEL) <> IDOK then Exit;
    Http := HandlesScheme('http');
    Https := HandlesScheme('https');
    Result := True;
  end;
end;

function ReviewBeforeRemoval(const Question, Address, Help: string): Boolean;
begin
  Result := True;
  if MsgBox(CustomMessage(Question), mbConfirmation, MB_YESNO) = IDYES then
  begin
    OpenSettings(Address, Help);
    Result := MsgBox(CustomMessage('ReturnToRemoval'), mbConfirmation, MB_OKCANCEL) = IDOK;
  end;
end;

function InitializeUninstall(): Boolean;
var
  Command: string;
begin
  Result := InstalledFileReady;
  if not Result then
  begin
    if not UninstallSilent then MsgBox(CustomMessage('AppBusy'), mbError, MB_OK);
    Exit;
  end;
  if UninstallSilent then Exit;
  Result := ConfirmWebRemoval(HandlesScheme('http'), HandlesScheme('https'));
  if not Result then Exit;
  if HandlesScheme('spotify') and
     (CompareText(AssociationName(ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID, 'spotify'), 'Spotirust.spotify') = 0) then
    Result := ReviewBeforeRemoval('RestorePlayer', 'ms-settings:defaultapps?registeredAppUser=Spotirust', 'PlayerManual');
  if not Result then Exit;
  // The website switch belongs to Spotify. Never assume its previous value.
  if RegQueryStringValue(HKCU, 'Software\Classes\Spotirust.Web\shell\open\command', '', Command) then
    if CompareText(Command, '"' + ExpandConstant('{app}\{#MyAppExeName}') + '" --route-web "%1"') = 0 then
      Result := ReviewBeforeRemoval('RestoreSite', 'ms-settings:appsforwebsites', 'SitesManual');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep <> usUninstall then Exit;
  if not ApplyIntegration('--uninstall-spotirust') then
    RaiseException(CustomMessage('IntegrationError'));
  RegDeleteKeyIfEmpty(HKCU, 'Software\Classes\Spotirust.Web\shell\open\command');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Classes\Spotirust.Web\shell\open');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Classes\Spotirust.Web\shell');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Classes\Spotirust.Web');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Spotirust\WebCapabilities\URLAssociations');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Spotirust\WebCapabilities');
  // Only prune empty keys in Spotirust's own namespaces after rollback.
  RegDeleteKeyIfEmpty(HKCU, 'Software\Classes\Spotirust.spotify\shell\open\command');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Classes\Spotirust.spotify\shell\open');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Classes\Spotirust.spotify\shell');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Classes\Spotirust.spotify');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Spotirust\Capabilities\URLAssociations');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Spotirust\Capabilities');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Spotirust\Backup');
  RegDeleteKeyIfEmpty(HKCU, 'Software\Spotirust');
end;
