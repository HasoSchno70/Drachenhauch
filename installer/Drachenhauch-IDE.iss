; Inno-Setup-Skript fuer Drachenhauch OHNE Python (Weg C, Stufe 3):
; die Runtime dhrt.exe, die IDE in Drachenhauch (ide\ide.dh), das Handbuch
; (docs\*.md), die Beispiele samt Begleit-Editoren -- kein PyInstaller, kein
; Qt, keine Python-Laufzeit. Seit 2026-09-21 auch die Buecher, die
; ESP32-Sketche, das Aufraeumen von GameBasic und (ueber bauen.dh) die
; Signierung -- alles, was bis dahin nur Drachenhauch.iss mitbrachte.
;
;   ISCC.exe /DAppVersion=2026.14 installer\Drachenhauch-IDE.iss
;
; Voraussetzung: rust\build_runtime.py --hardware hat dhrt.exe gebaut.
; Eigene AppId und eigener Ordner, nicht die der frueheren Qt-Fassung
; (Drachenhauch.iss, 2026-09-21 geloescht): eine noch installierte
; Qt-Fassung bleibt stehen, bis man sie ueber "Programme entfernen" loescht.

#ifndef AppVersion
  #define AppVersion "0.0"
#endif
; Welche dhrt.exe hineinkommt. bauen.dh gibt eine KOPIE an -- dort ist sie
; schon signiert, und die gebaute Datei bleibt unberuehrt (eine laufende
; .exe laesst sich unter Windows ohnehin nicht signieren).
; Beispiele und ESP32-Sketche: bauen.dh gibt eine Bereitstellung an, in der
; nur liegt, was git kennt (ohne nachgeladene Musik, Spielstaende ...). Ohne
; die Angabe die Ordner im Repository, wie bisher.
#ifndef Beispiele
  #define Beispiele "..\examples"
#endif
#ifndef Esp32
  #define Esp32 "..\esp32"
#endif
#ifndef DhrtQuelle
  #define DhrtQuelle "..\rust\drachenhauch_runtime\target\release\dhrt.exe"
#endif
; dhrtw.exe: dieselbe Laufzeit als Fensterprogramm (build_runtime.py legt sie
; neben dhrt.exe, bauen.dh gibt eine signierte Kopie an). IDE, Studio und
; Werkzeuge starten ueber sie -- mit dhrt.exe, einem Konsolenprogramm,
; oeffnete Windows daneben ein leeres Terminalfenster. "Mit Drachenhauch
; ausfuehren" bleibt bei dhrt.exe: ein Programm, das PRINTet, braucht eins.
#ifndef DhrtwQuelle
  #if FileExists(AddBackslash(SourcePath) + "..\rust\drachenhauch_runtime\target\release\dhrtw.exe")
    #define DhrtwQuelle "..\rust\drachenhauch_runtime\target\release\dhrtw.exe"
  #endif
#endif
#ifdef DhrtwQuelle
  #define Starter "dhrtw.exe"
#else
  #define Starter "dhrt.exe"
#endif
#define AppName "Drachenhauch IDE"
#define AppPublisher "Hans Schnorrenberger"

[Setup]
AppId={{5D2B9C7E-0F6A-4C3B-8E1D-2A7F4B9C6E13}}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={autopf}\Drachenhauch-IDE
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\drachenhauch.ico
OutputDir=output
OutputBaseFilename=Drachenhauch-IDE-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible
ArchitecturesAllowed=x64compatible
ChangesEnvironment=yes
ChangesAssociations=yes
SetupIconFile=Drachenhauch.ico
LicenseFile=LIZENZ.txt

[Languages]
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desktopicon"; Description: "Desktop-Verknuepfung anlegen"; GroupDescription: "Zusaetzliche Symbole:"
Name: "addtopath"; Description: "Installationsordner zum PATH hinzufuegen (dhrt im Terminal nutzbar)"; GroupDescription: "Optionen:"
Name: "assocdh"; Description: ".dh-Dateien mit der Drachenhauch IDE verknuepfen"; GroupDescription: "Optionen:"
Name: "assocstudio"; Description: "Studio-Projekte (.dhstudio) mit dem Drachenhauch Studio verknuepfen"; GroupDescription: "Optionen:"

[InstallDelete]
; --- Reste der GameBasic-Installation --- (dieselben wie in Drachenhauch.iss:
; wer von GameBasic gleich auf die Fassung ohne Python wechselt, soll nicht
; rund 80 MB und 225 verwaiste Beispieldateien behalten)
Type: filesandordirs; Name: "{autopf}\GameBasic"
Type: filesandordirs; Name: "{commondocs}\GameBasic"
Type: filesandordirs; Name: "{autoprograms}\GameBasic"
Type: files; Name: "{autodesktop}\GameBasic.lnk"
; Vorschaubilder der eigenen Beispiele: reine Erzeugung, dort legt niemand
; etwas ab -- ohne das blieben umbenannte Bilder fuer immer liegen. Nur
; dieser Unterordner; der Beispielordner selbst ist `uninsneveruninstall`.
Type: filesandordirs; Name: "{commondocs}\Drachenhauch\examples\screenshots"
; Den Form-Designer gibt es seit 2026.46 nicht mehr (das Studio ersetzt ihn);
; seine Verknuepfung aus einer frueheren Installation zeigte sonst ins Leere.
Type: files; Name: "{group}\Form-Designer.lnk"

[Files]
Source: "{#DhrtQuelle}"; DestDir: "{app}"; DestName: "dhrt.exe"; Flags: ignoreversion
#ifdef DhrtwQuelle
Source: "{#DhrtwQuelle}"; DestDir: "{app}"; DestName: "dhrtw.exe"; Flags: ignoreversion
#endif
; Die kleinen Laufzeiten fuer `dhrt --export --schlank` (Konsole, Spiel) --
; der Export sucht sie in laufzeiten\ neben dhrt.exe. bauen.dh gibt den Ordner
; an, wenn es sie gibt.
#ifdef Laufzeiten
Source: "{#Laufzeiten}\dhrt-*.exe"; DestDir: "{app}\laufzeiten"; Flags: ignoreversion
#endif
; Das Drachen-Symbol fuer Verknuepfungen, .dh-Dateien und die Deinstallation --
; dhrt.exe selbst traegt keins (ein exportiertes Spiel ist eine Kopie davon).
Source: "Drachenhauch.ico"; DestDir: "{app}"; DestName: "drachenhauch.ico"; Flags: ignoreversion
; Logo und Schriftzug: die IDE sucht sie unter daten\bilder neben ide\
; (Fenstersymbol, Schriftzug auf der Willkommensseite).
Source: "..\daten\bilder\*.png"; DestDir: "{app}\daten\bilder"; Flags: ignoreversion
; Der Vorspann beim Start der IDE (daten\video\vorspann.mp4, H.264).
Source: "..\daten\video\*.mp4"; DestDir: "{app}\daten\video"; Flags: ignoreversion
; Die IDE selbst -- Quelltext, den der Nutzer lesen und aendern kann.
Source: "..\ide\*.dh"; DestDir: "{app}\ide"; Flags: ignoreversion
; ... und ihre Teile (ide\ide.dh bindet sie per IMPORT ein).
Source: "..\ide\teile\*.dh"; DestDir: "{app}\ide\teile"; Flags: ignoreversion
; Das Drachenhauch Studio -- wie die IDE ein Drachenhauch-Programm samt
; seiner Stildatei; laufzeit.dh kopiert es in jedes Projekt, das es startet.
Source: "..\studio\*.dh"; DestDir: "{app}\studio"; Flags: ignoreversion
Source: "..\studio\*.dhstil"; DestDir: "{app}\studio"; Flags: ignoreversion
; die Projektvorlagen fuer "Neues Projekt"
Source: "..\studio\vorlagen\*"; DestDir: "{app}\studio\vorlagen"; Flags: ignoreversion recursesubdirs createallsubdirs
; die englische Oberflaeche des Studios (Ansicht -> English interface)
Source: "..\studio\sprache\*.txt"; DestDir: "{app}\studio\sprache"; Flags: ignoreversion
; Die englische Oberflaeche der IDE (Ansicht -> Language).
Source: "..\ide\sprache\*.txt"; DestDir: "{app}\ide\sprache"; Flags: ignoreversion
; Das Handbuch: die IDE liest docs\ neben ide\ (F1 schlaegt dort nach).
Source: "..\docs\*.md"; DestDir: "{app}\docs"; Flags: ignoreversion
; Beispiele und Begleit-Editoren in die oeffentlichen Dokumente -- dort sind
; sie beschreibbar, und die IDE findet sie ueber %PUBLIC%, wenn neben ide\
; keine liegen. `uninsneveruninstall`: bearbeitete Beispiele ueberleben.
Source: "{#Beispiele}\*"; DestDir: "{commondocs}\Drachenhauch\examples"; \
    Flags: recursesubdirs createallsubdirs uninsneveruninstall
; Sketch-Grundgeruest fuer ESP32/ESP8266 -- neben die Beispiele, weil
; examples\159_esp32_bruecke.dh im Kopfkommentar darauf verweist.
Source: "{#Esp32}\*"; DestDir: "{commondocs}\Drachenhauch\esp32"; \
    Flags: recursesubdirs createallsubdirs uninsneveruninstall skipifsourcedoesntexist
; Die Buecher, falls gebaut (tools/buch_bauen.dh) -- .docx zum Drucken,
; .epub zum Lesen am Geraet; der Einstieg ist der Band fuer Anfaenger,
; "Kleine Wunder" zeigt die Sprache an Programmen mit Grafik, "Fenster,
; Formulare, Daten" baut eine Anwendung im Studio.
Source: "..\buecher\referenz\buch\Drachenhauch-Lehrbuch.docx"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\referenz\buch\Drachenhauch-Lehrbuch.epub"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\referenz\buch\Drachenhauch-Handbook.docx"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\referenz\buch\Drachenhauch-Handbook.epub"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\einstieg\buch\Drachenhauch-Einstieg.docx"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\einstieg\buch\Drachenhauch-Einstieg.epub"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\wunder\buch\Drachenhauch-Wunder.docx"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\wunder\buch\Drachenhauch-Wunder.epub"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\wunder\buch\Drachenhauch-Wonders.docx"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\wunder\buch\Drachenhauch-Wonders.epub"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\anwendungen\buch\Drachenhauch-Anwendungen.docx"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\buecher\anwendungen\buch\Drachenhauch-Anwendungen.epub"; DestDir: "{app}\buecher"; Flags: ignoreversion skipifsourcedoesntexist
Source: "LIZENZ.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD-PARTY-NOTICES-IDE.txt"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
; Jede Verknuepfung auf dhrt.exe traegt ihre EIGENE AppUserModelID: ohne
; sie leitet Windows die Kennung aus dem Programmpfad ab, alle neun gelten
; als dieselbe App -- "Drachenhauch IDE" im Startmenue startete so den
; Form-Designer, und alle Fenster liefen in einer Taskleistengruppe.
; Die IDE startet aus dem Beispielordner -- so zeigt der Projektbaum beim
; ersten Start etwas (dhrt hinterlegt den Ort als DHRT_START_DIR).
Name: "{group}\Drachenhauch IDE"; Filename: "{app}\{#Starter}"; Parameters: "run ""{app}\ide\ide.dh"""; AppUserModelID: "Drachenhauch.IDE"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch\examples"; Comment: "Die IDE in Drachenhauch"
Name: "{group}\SFX-Generator"; Filename: "{app}\{#Starter}"; Parameters: "run ""{commondocs}\Drachenhauch\examples\183_sfx_generator.dh"""; AppUserModelID: "Drachenhauch.SFX"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch\examples"
Name: "{group}\Partikel-Editor"; Filename: "{app}\{#Starter}"; Parameters: "run ""{commondocs}\Drachenhauch\examples\185_partikel_editor.dh"""; AppUserModelID: "Drachenhauch.Partikel"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch\examples"
Name: "{group}\Tilemap-Editor"; Filename: "{app}\{#Starter}"; Parameters: "run ""{commondocs}\Drachenhauch\examples\187_tilemap_editor.dh"""; AppUserModelID: "Drachenhauch.Tilemap"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch\examples"
Name: "{group}\Sprite-Editor"; Filename: "{app}\{#Starter}"; Parameters: "run ""{commondocs}\Drachenhauch\examples\189_sprite_editor.dh"""; AppUserModelID: "Drachenhauch.Sprite"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch\examples"
Name: "{group}\Tracker"; Filename: "{app}\{#Starter}"; Parameters: "run ""{commondocs}\Drachenhauch\examples\190_tracker.dh"""; AppUserModelID: "Drachenhauch.Tracker"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch\examples"
Name: "{group}\Anim-FSM-Editor"; Filename: "{app}\{#Starter}"; Parameters: "run ""{commondocs}\Drachenhauch\examples\198_anim_fsm_editor.dh"""; AppUserModelID: "Drachenhauch.AnimFSM"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch\examples"
Name: "{group}\Notenblatt"; Filename: "{app}\{#Starter}"; Parameters: "run ""{commondocs}\Drachenhauch\examples\199_notenblatt.dh"""; AppUserModelID: "Drachenhauch.Notenblatt"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch\examples"
Name: "{group}\Drachenhauch Studio"; Filename: "{app}\{#Starter}"; Parameters: "run ""{app}\studio\studio.dh"""; AppUserModelID: "Drachenhauch.Studio"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch"; Comment: "Programme mit Oberflaeche entwerfen, schreiben, starten und bauen"
Name: "{group}\Beispiele"; Filename: "{commondocs}\Drachenhauch\examples"
Name: "{group}\Handbuch (Markdown)"; Filename: "{app}\docs"
Name: "{group}\Einstieg (fuer Anfaenger)"; Filename: "{app}\buecher\Drachenhauch-Einstieg.docx"; Flags: createonlyiffileexists
Name: "{group}\Lehrbuch"; Filename: "{app}\buecher\Drachenhauch-Lehrbuch.docx"; Flags: createonlyiffileexists
Name: "{group}\Kleine Wunder"; Filename: "{app}\buecher\Drachenhauch-Wunder.docx"; Flags: createonlyiffileexists
Name: "{group}\Fenster, Formulare, Daten"; Filename: "{app}\buecher\Drachenhauch-Anwendungen.docx"; Flags: createonlyiffileexists
Name: "{group}\Handbook (English)"; Filename: "{app}\buecher\Drachenhauch-Handbook.docx"; Flags: createonlyiffileexists
Name: "{group}\Little Wonders (English)"; Filename: "{app}\buecher\Drachenhauch-Wonders.docx"; Flags: createonlyiffileexists
Name: "{group}\ESP32-Sketche"; Filename: "{commondocs}\Drachenhauch\esp32"
Name: "{group}\Lizenzen\Lizenz (MIT oder Apache 2.0)"; Filename: "{app}\LIZENZ.txt"
Name: "{group}\Lizenzen\Drittanbieter-Lizenzen"; Filename: "{app}\THIRD-PARTY-NOTICES-IDE.txt"; Flags: createonlyiffileexists
Name: "{group}\{cm:UninstallProgram,Drachenhauch IDE}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Drachenhauch IDE"; Filename: "{app}\{#Starter}"; Parameters: "run ""{app}\ide\ide.dh"""; AppUserModelID: "Drachenhauch.IDE"; IconFilename: "{app}\drachenhauch.ico"; WorkingDir: "{commondocs}\Drachenhauch\examples"; Tasks: desktopicon

[Registry]
; .dh-Dateiverknuepfung: Oeffnen = in der IDE (Argument nach --), Ausfuehren = dhrt run.
Root: HKA; Subkey: "Software\Classes\.dh"; ValueType: string; ValueName: ""; ValueData: "DrachenhauchIDE.Source"; Tasks: assocdh; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\DrachenhauchIDE.Source"; ValueType: string; ValueName: ""; ValueData: "Drachenhauch-Quelltext"; Tasks: assocdh; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\DrachenhauchIDE.Source\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\drachenhauch.ico"; Tasks: assocdh
Root: HKA; Subkey: "Software\Classes\DrachenhauchIDE.Source\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#Starter}"" run ""{app}\ide\ide.dh"" -- ""%1"""; Tasks: assocdh
Root: HKA; Subkey: "Software\Classes\DrachenhauchIDE.Source\shell\run"; ValueType: string; ValueName: ""; ValueData: "Mit Drachenhauch ausfuehren"; Tasks: assocdh
Root: HKA; Subkey: "Software\Classes\DrachenhauchIDE.Source\shell\run\command"; ValueType: string; ValueName: ""; ValueData: """{app}\dhrt.exe"" run ""%1"""; Tasks: assocdh
; .dhstudio: das Projekt geht im Studio auf (es nimmt die Datei oder ihren Ordner).
Root: HKA; Subkey: "Software\Classes\.dhstudio"; ValueType: string; ValueName: ""; ValueData: "DrachenhauchStudio.Projekt"; Tasks: assocstudio; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\DrachenhauchStudio.Projekt"; ValueType: string; ValueName: ""; ValueData: "Drachenhauch-Studio-Projekt"; Tasks: assocstudio; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\DrachenhauchStudio.Projekt\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\drachenhauch.ico"; Tasks: assocstudio
Root: HKA; Subkey: "Software\Classes\DrachenhauchStudio.Projekt\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#Starter}"" run ""{app}\studio\studio.dh"" -- ""%1"""; Tasks: assocstudio

[Code]
// --- Registry-Reste der GameBasic-Installation --- (wie in Drachenhauch.iss)
// Die ProgID `GameBasic.Source` gehoert uns. `.gb` NUR, wenn es noch auf uns
// zeigt: `.gb` ist auch die Endung fuer Game-Boy-ROMs, und ein Emulator, der
// sie inzwischen haelt, geht uns nichts an.
procedure LoescheAlteVerknuepfung(Wurzel: Integer);
var
  Wert: string;
begin
  if RegQueryStringValue(Wurzel, 'Software\Classes\.gb', '', Wert)
     and (Wert = 'GameBasic.Source') then
    RegDeleteKeyIncludingSubkeys(Wurzel, 'Software\Classes\.gb');
  RegDeleteKeyIncludingSubkeys(Wurzel, 'Software\Classes\GameBasic.Source');
end;

// PATH-Eintrag fuer den Installationsordner (optionaler Task) -- wie in
// Drachenhauch.iss.
function NeedsAddPath(Param: string): boolean;
var
  OrigPath: string;
begin
  if not RegQueryStringValue(HKEY_LOCAL_MACHINE,
    'SYSTEM\CurrentControlSet\Control\Session Manager\Environment',
    'Path', OrigPath) then
  begin
    Result := True;
    exit;
  end;
  Result := Pos(';' + Lowercase(Param) + ';', ';' + Lowercase(OrigPath) + ';') = 0;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  OrigPath: string;
begin
  if CurStep = ssPostInstall then
  begin
    // Beide Wurzeln -- ob GameBasic fuer alle oder nur fuer den Nutzer
    // installiert war, weiss hier niemand mehr.
    LoescheAlteVerknuepfung(HKEY_LOCAL_MACHINE);
    LoescheAlteVerknuepfung(HKEY_CURRENT_USER);
  end;
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
  begin
    if NeedsAddPath(ExpandConstant('{app}')) then
    begin
      if not RegQueryStringValue(HKEY_LOCAL_MACHINE,
        'SYSTEM\CurrentControlSet\Control\Session Manager\Environment',
        'Path', OrigPath) then OrigPath := '';
      if (OrigPath <> '') and (OrigPath[Length(OrigPath)] <> ';') then
        OrigPath := OrigPath + ';';
      RegWriteStringValue(HKEY_LOCAL_MACHINE,
        'SYSTEM\CurrentControlSet\Control\Session Manager\Environment',
        'Path', OrigPath + ExpandConstant('{app}'));
    end;
  end;
end;
