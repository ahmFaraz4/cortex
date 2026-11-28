# Cortex – Übergabe an Claude Code

Du übernimmst die Weiterentwicklung von **Cortex**, einer Overleaf-ähnlichen LaTeX-App von Faraz (Medizinphysik-Student). Er schreibt Deutsch. Die **App-Oberfläche ist Englisch**. Lies dieses Dokument komplett, bevor du etwas änderst.

## 1. Was Cortex ist

- **Eine einzige HTML-Datei** (`index.html`, ca. 2.100 Zeilen, HTML+CSS+JS ohne Build-Schritt) plus Wörterbücher in `dict/`.
- Sie läuft als **Claude-Artifact**, das die Claude-Desktop-App per „Install as app“ als **eigenständige Desktop-App** installiert, mit eigenem Fenster und Startmenü-Eintrag. Electron 45, Windows.
- Zugriff auf den Rechner läuft über die Runtime-API `const desktop = await claude.use("desktop")`:
  - `desktop.fs` (readFile/writeFile/readdir/stat/exists/mkdir/rm/rename/copyFile, Pfade mit `/`, `~/` erlaubt)
  - `desktop.childProcess.spawn(cmd, [], {cwd, shell:true})` – unter Windows läuft das in **cmd.exe**
  - `desktop.shell` (openPath, showItemInFolder, trashItem)
  - `desktop.Menu.popup(template)` (native Kontextmenüs; Edit-Rolle `paste` ist **nicht erlaubt**)
  - `desktop.Menu.setApplicationMenu` (nur macOS sichtbar)
  - `desktop.window.setOptions(...)` – immer **identische** Optionen übergeben, sonst lädt die Seite endlos neu
  - `desktop.app.dock.setIcon(pngDataUrl)` setzt das App-Icon, auch das Fenster- und Verknüpfungs-Icon unter Windows
  - `desktop.permissions` (`"full-access"`, deklariert im `<script id="claude-artifacts-manifest">`)
- **Jede neu veröffentlichte Version fragt den Nutzer einmal neu nach Dateizugriff.** Änderungen daher bündeln, nicht oft veröffentlichen.
- Die Seite läuft unter einer CSP. Externe Skripte nur von cdnjs/jsdelivr/unpkg (pdf.js 3.11.174 kommt von cdnjs). `fetch` nur auf eigene Dateien (`dict/*.txt`). Kein `alert/confirm/prompt`, also eigene Dialoge (`modal`, `modal2`, `ask`, `confirmDlg`). `navigator.clipboard.readText` ist verboten, `writeText` nur nach Klick.
- **Artifact:** Slug `71a04770-5f9d-4cd4-9f8a-61c4db96c86b`, URL https://claude.ai/artifact/F2oQ7KWvFqDrheT18AWqKY, live veröffentlichte Version `1795636030-ede5`. Die installierte App lädt immer die live Version.

## 2. Umgebung des Nutzers

**Dein Arbeitsordner ist `C:\Users\frazi\Cortex`** (der ganze Ordner ist freigegeben). Darin:
```
Cortex\
├─ app\            Quellcode der aktuellen App (index.html, dict\, tests\) + diese HANDOFF.md
├─ Vorlagen\       Projekt-Vorlagen (siehe Abschnitt 7) – Quelle der Wahrheit für neue Projekte
│  ├─ _basis\      gemeinsamer Grundbaustein aller Vorlagen
│  ├─ Faraz\       „My template“ (+ original\ = Faraz' unveränderte Originaldateien)
│  ├─ Cortex\      „Cortex template“
│  └─ render_template.py   Referenz-Implementierung der Platzhalter-Regeln (getestet)
├─ Projects\       Standard-Ort für neue Projekte (Testprojekt: Projects\testing)
├─ settings.json   App-Einstellungen
└─ dictionary.txt  eigene Wörter des Nutzers (entsteht bei Bedarf)
```

- Windows x64, Nutzer `frazi`, Home `C:\Users\frazi`
- TeX Live 2026 unter `C:\texlive\2026`, mit pdflatex, biber und mylatexformat
- App-Daten liegen **alle** in `C:\Users\frazi\Cortex\`: `settings.json`, `dictionary.txt` (eigene Wörter), `Projects\` (Standard-Ort für neue Projekte). Projekte dürfen aber überall liegen (Modulordner), die Liste zuletzt geöffneter Projekte steht in `settings.json → recent`.
- Testprojekt: `C:\Users\frazi\Cortex\Projects\testing` (Report-Vorlage)

## 3. Dateien in `app\`

| Datei | Inhalt |
|---|---|
| `index.html` | Die komplette App, **neuer als die veröffentlichte Version** (siehe 5.) |
| `dict/de.txt`, `dict/en.txt` | Häufigkeitslisten (je ~50k Wörter, kleingeschrieben, nach Häufigkeit sortiert, aus hermitdave/FrequencyWords) |
| `dict/de_stems.txt`, `dict/en_stems.txt` | Hunspell-Grundformen (LibreOffice frami / en_US) mit Groß-/Kleinschreibung, plus Medizinphysik-Fachbegriffe |
| `dict/de_parts.txt` | Wortteile, die nur in Komposita vorkommen (Hunspell-Flag ONLYINCOMPOUND/NEEDAFFIX) |
| `tests/test.js` | Headless-Test: lädt `index.html` in jsdom, simuliert `claude.use('desktop')` mit echtem Dateisystem und echtem TeX. Setup: `cd tests && npm init -y && npm i jsdom@24 && node test.js`. Unter Linux geschrieben: `pdftotext`/`grep` in den Prüfungen ggf. für Windows anpassen (Node.js LTS ist inzwischen installiert). |

## 4. Aufbau von index.html

Abschnitte sind mit `/* ============ name ============ */` markiert:
- **utilities**: `$`, `esc`, `hash`, `join`, `abs`, `q()` (Shell-Quoting, cmd vs. sh), `pathPrefix()` (PATH-Ergänzung), `sh(cmd, cwd, onData)` (spawn-Wrapper)
- **state**: Objekt `st` (Projekt, Puffer, Kompilierstatus) und `S` (Einstellungen, in localStorage und `~/Cortex/settings.json`)
- **editor**: eigener Editor = transparentes `<textarea id=ta>` über `<div id=hl>` mit Syntax-Highlighting (eine Zeile = ein `div.ln`, Zeilennummern per `::before`). `paint()` zeichnet neu, `hiLine()` markiert eine Zeile. Danach folgen Tastenkürzel (Tab, Auto-`\end{}`, `{}`-Autoclose, Strg+/, Strg+Shift+B fett, Strg+I kursiv), Editor-Kontextmenü, `wordAt`, `suggestions`, `spellHint`, Outline und Suchen/Ersetzen.
- **dictionary, autocomplete, autocorrect**: `loadDict`, `known()` (Cache, Suffixe, deutsche Komposita), `correction()` (Tippfehler, Umlaute ae→ä, Nomen großschreiben, Komposita), `autocorrect()` (bei Leertaste/Satzzeichen; ⌫ direkt danach macht es rückgängig und lernt das Wort), `scanProject()` (Labels, bib-Keys, Projektwörter, eigene Befehle), Popup `acUpdate/acRender/acAccept` (Befehle, Umgebungen, `\cite`, `\ref`, `\input`, `\includegraphics`, Pakete, Wörter)
- **files & buffers**: Dateibaum, Tabs, Speichern (`flushSave`, automatisch 250 ms nach Tippen), Dateioperationen
- **compile**: siehe unten
- **PDF**: pdf.js-Rendering mit doppeltem Puffer (kein Flackern, Scrollposition bleibt), Zoom, SyncTeX (`inverseSearch` per Doppelklick, `forwardSearch`)
- **projects / dialogs**: `findMain`, `openProject(path)`, Ordnerauswahl `folderPicker` (eigene, da es keinen nativen Dialog gibt), `projectsDlg`, `newProjectDlg` (Vorlage: none / cortex / „My template“ = TODO, deaktiviert), `settingsDlg`, `dictDlg`, `checkTools`
- **top bar & keys**, **resizable panes**, **context menus** (`menuFor()`), **boot** (`drawIcon`, Berechtigungs-Gate, `start()` mit Migration `~/Galley`→`~/Cortex`)

### Kompilier-Pipeline („Fast mode“, Standard)
1. `fmtState()`: Hash über die Präambel (main.tex bis `\csname endofdump\endcsname` bzw. `\begin{document}`, plus darin per `\input` eingebundene Dateien). Bei Änderung baut `buildFmt()` neu: `pdflatex -ini … -jobname=cortex-fmt "&pdflatex" mylatexformat.ltx main.tex`. Ein fehlerhaftes Format wird verworfen (Log-Prüfung auf `^! `).
2. Ein Durchlauf: `pdflatex -fmt=build/cortex-fmt -interaction=nonstopmode -file-line-error -synctex=1 -output-directory=build main.tex`. Das PDF wird sofort angezeigt.
3. Weitere Durchläufe nur bei Bedarf: Biber, wenn sich der Hash von `.bcf` geändert hat oder `.bbl` fehlt; BibTeX für `\bibliography`; ein erneuter Lauf, solange sich `.aux/.toc/.lof/.lot/.out/.nav/.snm/.bbl` ändern. Maximal 4 Extra-Läufe, Abbruch, wenn neu getippt wurde (`st.pending`).
4. Arbeitsverzeichnis ist der Ordner der Hauptdatei, Ausgabe nach `build/`. Unterordner werden in `build/` gespiegelt (`ensureBuildDirs`).
- Alternativ `latexmk`-Modus (Einstellungen).
- Gemessen: Linux-Test 0,4 s pro Durchlauf mit Format gegenüber 1,1 s ohne.

## 5. Stand: lokal vs. veröffentlicht

`index.html` hier enthält **noch nicht veröffentlichte** Änderungen gegenüber der live Version. Syntax geprüft, aber nicht im echten Fenster getestet:
- Seitenleiste ein-/ausklappbar: Knopf oben links, `«` in der Seitenleiste, **Strg+B** (`toggleSide`, `S.sideHidden`). Fett ist deshalb auf **Strg+Shift+B** umgezogen.
- **Eigene Kontextmenüs** statt des App-Standardmenüs („Copy / Select all / About this artifact / … / Uninstall app“): Editor (Rechtschreibvorschläge, Format, Insert, Kommentar, Show in PDF), Dateibaum (Datei/Ordner/leerer Bereich), Tabs, PDF, Log, Issues, Outline, allgemein (`menuFor()`, globaler `contextmenu`-Listener). Eingabefelder in Dialogen behalten das System-Menü wegen Paste.
- Neues Logo: blaues abgerundetes Quadrat, weißes „C“, türkiser Punkt (`drawIcon()` und Inline-SVG in `.brand`)

## 6. Offene Fehler – in dieser Reihenfolge

### 6.1 „No PDF produced“ (KRITISCH, Ursache gefunden)
Im Testprojekt enthält `build/main.toc` Zeile 3:
```
\contentsline {section}{\numberline {1.1}\@expl@@@filehook@file@pop@assign@@nnnn }{2}{section.1.1}%
```
**Ursache:** Auto-Compile lief, während ein `\section` ohne Argument am Dateiende stand (mitten im Tippen). In LaTeX 2026 nimmt `\section` dann das Dateiende-Hook-Makro `\@expl@@@filehook@file@pop@assign@@nnnn` als Titel und schreibt es in die `.toc`. **Jeder folgende Lauf** liest die vergiftete `.toc` und bricht ab mit `build/main.toc:3: ==> Fatal error occurred, no output PDF file produced!`, auch nachdem der Quelltext wieder korrekt ist. Danach scheitert auch Biber („main.bcf is malformed“). Das passiert mit und ohne vorkompiliertes Format.
**Reproduktion:** `chapters/introduction.tex` = `\chapter{Einleitung}\nText \section` (ohne Zeilenende), kompilieren, dann Text korrigieren und erneut kompilieren → Fatal.
**Zu bauen:**
1. Selbstheilung: Wenn ein Lauf kein PDF erzeugt oder das Log `Fatal error occurred` enthält **und** ein Fehler in einer Datei unter `build/` liegt (`build/*.toc|aux|lof|lot|out|nav|bbl`) oder generell beim ersten Fatal-Fehler: die Hilfsdateien `.aux .toc .lof .lot .out .nav .snm .bbl .bcf .run.xml` (auch in `build/<unterordner>/*.aux`) löschen und **einmal** neu laufen lassen. Nur wenn es dann immer noch scheitert, den Fehler anzeigen.
2. Biber/BibTeX **nie** starten, wenn der letzte Lauf fatal war oder kein PDF erzeugt hat.
3. Optional: Auto-Compile (nicht manuelles Kompilieren) aufschieben, wenn die aktuelle Zeile offensichtlich unfertig ist (Befehl ohne Argument am Zeilenende, unbalancierte `{}`).
4. Bei „No PDF produced“ automatisch das Log-Panel öffnen (Reiter Issues) und die letzte `!`-Fehlermeldung in der Statusleiste anzeigen.
5. Den vergifteten `build/`-Ordner im Testprojekt aufräumen. Löschen geht nur mit Erlaubnis, also besser über die App-Funktion „Recompile from scratch“ (⟲) oder den Nutzer fragen.
6. Mit dem echten TeX Live auf diesem Rechner prüfen. Laut `build/main.log` funktioniert das Format unter Windows (`preloaded format=cortex-fmt`). Die cmd.exe-Quotierung von `"&pdflatex"` und `-fmt=build/cortex-fmt` ist also okay. Trotzdem einmal komplett testen: neues Projekt → tippen → Präambel ändern → Biber.

### 6.2 Strg+A markiert das ganze Fenster
Strg+A außerhalb des Editors markiert Editor, Log und alles andere. Gewünscht: **nur der Bereich, in dem man gerade ist.** Vorschlag: globaler `keydown`-Handler für Mod+A:
- Fokus im `textarea`/`input` → Standardverhalten
- zuletzt angeklickt im Raw-Log (`#raw`) bzw. in den Issues → per `Range` nur dieses Element markieren
- sonst `preventDefault()`

Dazu braucht man einen „aktiven Bereich“ (letzter `pointerdown`). Beim Kontextmenü-Eintrag `selectAll` über Rollen dasselbe Problem: im Log statt `{role:'selectAll'}` eine eigene Auswahlfunktion verwenden.

### 6.3 Projekt schließen fehlt
Es gibt keinen Weg, das offene Projekt zu schließen. Bauen: `closeProject()` (speichern, `st` zurücksetzen, Editor/PDF/Baum leeren, Titel „No project“, Projekte-Dialog zeigen; `S.last` leeren, damit beim nächsten Start nichts automatisch geöffnet wird). Erreichbar über das allgemeine und das Seitenleisten-Kontextmenü, den Projekte-Dialog („Close project“), einen Eintrag am Projektnamen-Knopf oben und das macOS-App-Menü.

### 6.4 Startmenü zeigt noch „Galley LaTeX“
Der `<title>` ist jetzt „Cortex LaTeX“, das Icon wird bei jedem Start per `dock.setIcon` gesetzt. Prüfen, ob der Windows-Startmenü-Eintrag den Namen nach einem Update übernimmt. Falls nicht: dem Nutzer sagen, dass er die App **einmal deinstallieren und neu installieren** muss (Daten in `~/Cortex` bleiben). Das kann die App selbst nicht ändern.

### 6.5 „Clean build“ als Textknopf
Der Kreispfeil ⟲ neben „Recompile“ (`#cleanBtn`) wird ein beschrifteter Knopf **„Clean build“**, gleiche Funktion (Build-Hilfsdateien wegräumen, neu kompilieren).

### 6.6 Neue Funktionen von 5. im echten Fenster prüfen
- Unter Windows kann `Menu.popup` in den ersten Sekunden nach dem Fokus `EBUSY` werfen → einmal nach ~300 ms erneut versuchen.
- „Copy path“ aus dem Menü: `clipboard.writeText` kann ohne direkten Klick abgelehnt werden (es gibt eine Fehler-Toast).
- Für das Editor-Menü gibt es kein Paste (API-Grenze). Es steht als deaktivierter Hinweis „Paste — press Ctrl+V“ drin.

## 7. Vorlagen-System (ersetzt die fest eingebauten Vorlagen in `templates()`)

**Fertig vorbereitet und getestet** in `C:\Users\frazi\Cortex\Vorlagen`. Beide Vorlagen wurden mit `render_template.py` zu Testprojekten gerendert und mit vorkompilierter Präambel + Biber kompiliert: 0 Fehler, keine offenen Verweise, 10 Seiten.

- **Aufbau:** Eine Vorlage = `_basis/` + Dateien der Vorlage, die darüber kopiert werden (`overrides` in `template.json`). `template.json` enthält außerdem `settings` (FONTSIZE, LANG, CITESTYLE) und `initialValues` (Startwerte für den Dialog).
- **`_basis/` (gilt immer, egal welche Vorlage)** ist Faraz' bereinigte Präambel: Ränder 3/2,5/3/2,5 cm, Zeilenabstand 1,2 im Inhalt (`spacing`), keine Einrückung bis auf den ersten Absatz nach Überschriften, `\ps` = Absatzabstand, Kürzel (`\cm \mm \MV \s \Gy \MeV \keV \GeV \pp \g \sabb \stab \lstref \glref \dd`), titlesec-Überschriften (Section unabhängig vom Chapter), kompaktes tocloft-Inhaltsverzeichnis, Listings (PythonFA, EGSinp), TikZ-Flussdiagramm-Stile, Spaltentypen Y/L/C, Code-Seitenstil, Anhang-Nummerierung A1…
- **Feste Dateien in JEDEM Projekt:** `main.tex`, `preamble.tex`, `titlepage.tex` (Deckblatt, immer eigene Datei), `references.bib`, `declaration.tex` (Eigenständigkeitserklärung, immer am Schluss), `appendix.tex` (Anhang + Code-Kapitel, **immer**), Ordner `chapters/` (01_einleitung … 06_fazit), `figures/`, `code/`.
- **„My template“ (`Vorlagen/Faraz`)** ändert nur das Deckblatt (mit Logo-Banner `figures/logo.png`) und die Schriftgröße **10pt**. Hinweis: Faraz' Original hatte `10.5pt`. Das gibt es in LaTeX nicht, es wurde stillschweigend 10pt. Eine eigene Schriftart hatte er nicht, es ist die Standardschrift.
- **„Cortex template“ (`Vorlagen/Cortex`)**: schlichtes Deckblatt mit Linien, **11pt**.
- **„No template“**: nur `main.tex` mit `\documentclass` (wie bisher).
- **Logo:** `Vorlagen/Faraz/figures/logo.png` ist Faraz' eigenes THM-Logo (Kopie von `original/ThmLogo.png`), eingebunden als Banner über die volle Breite oben auf dem Deckblatt, wie in seinem Original. Kein eigenes Logo erzeugen. Der verworfene Entwurf liegt in `Vorlagen/_entwurf-logo/` und kann gelöscht werden. Er gehört nicht zur Vorlage.
- **Beim Bereinigen wurde behoben:** doppelt geladene Pakete (tikz, fancyhdr), doppelte `\paragraph`-Definition, Listingverzeichnis hieß versehentlich „Abbildungsverzeichnis“ (jetzt `\lstlistlistingname`), doppeltes `\appendix`. `hyperref`, `xurl`, `cleveref` und `\hypersetup` sowie `\crefname` stehen in `main.tex` **nach** `\csname endofdump\endcsname`, weil die Format-Vorkompilierung das braucht. `\graphicspath{{figures/}}` ist ergänzt.
- **Platzhalter-Regeln** (genau so in JS umsetzen, Referenz: `render_template.py`):
  1. `<<KEY|Standard>>` → Wert oder, wenn leer, der Standardtext.
  2. `<<KEY>>` → Wert. Eine Zeile, in der **alle** Platzhalter ohne Standard (außer `*_LABEL`) leer sind, wird **komplett entfernt**. So verschwinden leere Felder samt Zeile.
  3. `INFO` ist mehrzeilig, die Zeilen werden mit `\\` verbunden.
  4. Werte ohne Backslash werden LaTeX-sicher gemacht (`& % $ # _ { } ~ ^`). Werte **mit** Backslash gelten als gewolltes LaTeX und werden unverändert eingesetzt.
  5. Ersetzt wird nur in `.tex`/`.bib`, Binärdateien werden kopiert.
- **Templates beim Packen mitliefern:** In der Electron-Version (Abschnitt 9) werden `_basis`, `Cortex` und `Faraz` mitgeliefert. Beim ersten Start werden sie nach `~/Cortex/Vorlagen` kopiert, falls dort noch nicht vorhanden. Gelesen wird immer aus `~/Cortex/Vorlagen`, damit Faraz Vorlagen selbst anpassen und später weitere anlegen kann (jeder Unterordner mit `template.json` erscheint im Dialog).

## 8. Dialog „Neues Projekt“: neutrale Felder

Keine studiumsspezifischen Felder wie „Studiengang“ oder „Matrikel-Nr.“. Faraz ist bald fertig, der Dialog soll auch danach passen. Die Felder richten sich nach **Stelle und Größe auf dem Deckblatt**:

| Schlüssel | Feld im Dialog | Startwert in „My template“ |
|---|---|---|
| `HEADER_LARGE` | Kopfzeile (groß) | Technische Hochschule Mittelhessen |
| `HEADER_SMALL` | Kopfzeile (klein) | Campus Gießen |
| `INFO` | Infoblock (mehrzeilig, Textarea) | Fachbereich 04 / LSE / M.Sc. Medizinische Physik / 3. Semester |
| `DOCTYPE` | Art der Arbeit | Laborbericht |
| `TITLE` | Titel | – |
| `SUBTITLE` | Untertitel | – |
| `AUTHOR` | Autor | Faraz Ahmad |
| `AUTHOR_NOTE` | Zusatz unter Autor | (z. B. Matrikel-Nr.) |
| `SUPERVISOR_LABEL` + `SUPERVISOR` | Betreuer: Bezeichnung + Name | „Dozent“ + – |
| `DATE_LABEL` + `DATE` | Datum: Bezeichnung + Datum | „Abgabedatum“ + – |
| `PLACE` | Ort (für die Eigenständigkeitserklärung) | Gießen |

- Alle Felder sind optional. Leer bedeutet, die Zeile verschwindet (Regel 2).
- Die Bezeichnungen (`*_LABEL`) sind normale, editierbare Felder.
- Der Dialog **merkt sich die zuletzt verwendeten Werte je Vorlage** (in `~/Cortex/settings.json`), außer Titel, Untertitel und Datum.
- Weiterhin im Dialog: Projektname, Ort (Browse…), Vorlage (No template / Cortex template / My template, der Eintrag ist jetzt aktiv), Sprache (→ `LANG`: ngerman/english), Zitierstil (→ `CITESTYLE`).
- Den Dialog übersichtlich gruppieren: „Deckblatt oben“, „Titel“, „Autor & Betreuung“, „Sonstiges“.

## 9. Eigenständige Windows-App (Electron) – nach 6. und 7./8.

Ziel: Cortex als **echtes Windows-Programm**, unabhängig von der Claude-Desktop-App, mit eigenem Installer und Startmenü-Eintrag „Cortex“ und **ohne Berechtigungsabfragen**.
- **Bereits eingerichtet auf dem Rechner:** Git, GitHub CLI (`gh`, angemeldet als Faraz' GitHub-Konto), Node.js LTS. Faraz ist neu bei GitHub, also jeden Schritt kurz erklären.
- **Repository:** **privates** GitHub-Repository `cortex` anlegen (`gh repo create cortex --private`), sauberer Verlauf mit sinnvollen Commits, README auf Deutsch. Der Ordner `C:\Users\frazi\Cortex\app` (bzw. ein neuer Unterordner) wird das Repository. **Nicht** `Projects\` oder `settings.json` committen.
- **Technik:** Electron + electron-builder (NSIS-Installer, Startmenü + Desktop-Verknüpfung, Icon aus dem neuen Cortex-Logo als .ico). Die Funktionen, die heute `claude.use("desktop")` liefert, über eine kleine Preload-/IPC-Schicht mit **gleicher API-Form** bereitstellen: `fs`, `childProcess`, `shell`, `Menu.popup`, `window`, `os`. Dann bleibt `index.html` weitgehend unverändert. Jetzt möglich: nativer Ordner-Dialog statt `folderPicker`, Einfügen per Kontextmenü, Strg+A-Verhalten selbst steuern.
- **Offline-Pflicht:** Alles außer Claude muss ohne Internet laufen. pdf.js (heute von cdnjs), die Schriften Inter und JetBrains Mono (heute Google Fonts) und die Wörterbücher werden **lokal mitgeliefert**. Keine Laufzeit-Abhängigkeit von claude.ai.
- **Updates:** über **GitHub Releases** mit electron-updater (privates Repo: Token-Handling klären oder Releases manuell). Ohne Code-Signing-Zertifikat zeigt Windows beim ersten Installieren „Unbekannter Herausgeber“. Das ist okay, Faraz kurz darauf hinweisen.
- App-Daten bleiben in `C:\Users\frazi\Cortex`. Die bisherige Artifact-Version läuft parallel weiter, bis die Electron-Version fertig ist.

## 10. Claude in der App (Panel wie in VS Code)

- Ein eigenes, ein-/ausklappbares **Claude-Panel**: ein eingebettetes Terminal (xterm.js + node-pty), das **Claude Code im Projektordner** startet. Claude Code muss auf dem Rechner installiert sein. Falls nicht, Hinweis mit Installationsanleitung anzeigen.
- **Bilder:** In das Panel Bilder ziehen oder einfügen (Screenshot, Skizze). Die App speichert sie in `<Projekt>/.cortex/attachments/` und übergibt den Pfad an Claude Code, damit Claude das Bild wirklich sieht.
- **Knopf „Fix with Claude“** bei Kompilierfehlern: Er schickt die Fehlermeldung, Datei, Zeile und den Log-Auszug ins Panel.
- **Nur dieses Panel braucht Internet.** Ohne Netz: deutlicher Hinweis im Panel, der Rest der App läuft normal.
- Später optional: eigenes Chat-Panel über das Claude Agent SDK statt Terminal.
- In der Artifact-Version ist das nicht sinnvoll umsetzbar. Das kommt in die Electron-Version.

## 11. Reihenfolge
1. Fehler 6.1–6.6 (vor allem „No PDF produced“, Strg+A, Projekt schließen, „Clean build“)
2. Vorlagen-System (7) + neuer Dialog (8)
3. Electron-Version mit privatem GitHub-Repo, offline-fähig (9)
4. Claude-Panel (10)

Nach jedem Schritt kurz auf Deutsch berichten, was fertig ist und was Faraz testen soll.

## 12. Regeln für die Arbeit
- Bis zur Electron-Version bleibt alles in **einer** `index.html` + `dict/`, ohne Framework und ohne Build-Schritt. In der Electron-Version darf die Struktur sinnvoll aufgeteilt werden (main/preload/renderer). Das UI bleibt ohne schweres Framework.
- Nach jeder Änderung: `node --check` auf das extrahierte Skript und `tests/test.js` ausführen. Die Kompilier-Fehler aus 6.1 als Testfall in `test.js` ergänzen.
- App-Daten nur in `~/Cortex`. In fremden, bestehenden Projektordnern nur `build/` anlegen, `.cortex.json` nur, wenn der Nutzer etwas einstellt (z. B. Hauptdatei). Neue Projekte bekommen `.cortex.json` von Anfang an.
- Löschen nur über `shell.trashItem` (Papierkorb), nie endgültig ohne Bestätigung.

## 13. Veröffentlichen (Artifact-Version, bis die Electron-Version fertig ist)
Die installierte App lädt die live Version des Artifacts, nicht diese lokale Datei.
- Hast du Artifact-Tools (`claude-artifacts` MCP: `get_artifact`, `publish_files`): `get_artifact` für die aktuelle Version, dann `publish_files` mit `slug=71a04770-5f9d-4cd4-9f8a-61c4db96c86b`, `mode="patch"`, `base_version=<live>`, Dateien `index.html` und, falls geändert, `dict/*.txt`. Bei einem Konflikt erst die live Version lesen und die Änderungen einarbeiten.
- Sonst: Faraz bittet Claude im Chat, `C:\Users\frazi\Cortex\app\index.html` (+ `dict/`) zu veröffentlichen.
- Änderungen sammeln und **einmal** veröffentlichen (jede Version löst eine neue Berechtigungsabfrage aus).

---

## Entscheidungen über Nacht (Claude Code, 25./26.11.2026)

Faraz hat vor dem Schlafen gesagt: bei Unklarheiten selbst sinnvoll entscheiden und hier notieren.

**Schritt 1 – Fehler & Tempo**
- **Ursache für langsames Kompilieren auf Windows gefunden:** Jeder Start von pdflatex liest die TeX-Live-Dateiliste `texmf-dist/ls-R` (5,7 MB, ~293.000 Zeilen) ein, das kostet **~0,65 s pro Lauf**, egal wie klein das Dokument ist. Lösung „schnelle Dateisuche“: Nach einem normalen Lauf mit `-recorder` merkt sich Cortex alle TeX-Verzeichnisse, die das Dokument braucht (`build/.cortex-kpse.json`). Folgeläufe setzen `TEXMFDBS={}` und `TEXINPUTS` usw. auf genau diese Verzeichnisse (`$CORTEXDIRS`). Fehlt eine Datei (neues Paket), läuft automatisch einmal ein normaler Lauf und die Liste wird ergänzt. Abschaltbar über `S.fastFiles = false` (noch ohne UI).
- **hyperref, xurl, cleveref vorkompiliert:** Entgegen der Annahme in Abschnitt 7 funktioniert das mit TeX Live 2026. Getestet: identisches PDF (gleiche Bytegröße, 9 Links, 9 Lesezeichen, Titel, PageMode). Spart ~0,3 s pro Lauf. In `Vorlagen/_basis/main.tex` stehen die drei `\usepackage` jetzt **vor** `\csname endofdump\endcsname`. `\hypersetup` und `\crefname` bleiben danach.
- Ergebnis Testprojekt „My template“ (9 Seiten): **ein Durchlauf 2,2 s → 1,0 s** (gemessen auf deinem Rechner). In der App dauert ein Neu-Kompilieren nach einer Textänderung ca. 1,2–1,3 s inklusive Anzeige.
- Auto-Compile-Verzögerung: Standard 600 → **400 ms**. Wer noch den alten Standardwert 600 hatte, wird einmalig auf 400 umgestellt (`S.cfgVer = 2`).
- Selbstheilung (6.1): Die Hilfsdateien werden mit `fs.rm` gelöscht, **nicht** in den Papierkorb, weil das bei jedem Fehler den Papierkorb füllen würde. Es sind nur von LaTeX erzeugte Dateien in `build/`. `.bbl` bleibt erhalten, außer der Fehler steckt in der `.bbl`. So muss Biber danach nicht neu laufen.
- Selbstheilung greift, wenn der Fehler in einer `build/`-Datei liegt **oder** der vorige Lauf noch nicht fatal war. Ist das Dokument wirklich kaputt (zwei fatale Läufe hintereinander), wird nicht jedes Mal doppelt kompiliert.
- 6.5: Kontextmenü-Eintrag „Recompile from scratch“ heißt jetzt „Clean build (recompile from scratch)“, passend zum neuen Knopf.
- Editor: Beim Tippen wird nur noch die geänderte Zeile neu gezeichnet statt der ganzen Datei. Zeilennummern kommen aus CSS-Zählern. PDF-Ansicht: Nur Seiten in Sichtnähe werden gerendert. Die Gliederung wird verzögert (300 ms) aktualisiert.
- Testprojekt `Projects\Testing\build` in den **Papierkorb** verschoben (der vergiftete Ordner aus 6.1).
- `settings.json → recent` enthielt `Testing` und `testing` (unter Windows derselbe Ordner). Die Liste vergleicht unter Windows jetzt ohne Groß-/Kleinschreibung.

**Schritt 2 – Vorlagen**
- Kopiert werden `_basis/` und von der Vorlage **nur die Dateien in `overrides`**. `render_template.py` kopiert dagegen den ganzen Vorlagenordner, also auch `Faraz/original/` ins Projekt. Ordner `original/` und `.svg` werden immer übersprungen.
- `.cortex.json → lang` speichert `de`/`en` (das braucht die Rechtschreibprüfung der App), nicht `ngerman`.
- Bei „No template“ wird bei Deutsch zusätzlich `\usepackage[ngerman]{babel}` eingefügt.
- Hinweis: Die Vorlage erzeugt bei jedem Lauf 2 harmlose Warnungen (`gensymb: Not defining \perthousand / \micro`). Nicht geändert, weil es Faraz' Präambel ist.

**Schritt 3 – Windows-App (Electron)**
- Repository = `C:\Users\frazi\Cortex\app`, privat auf GitHub: `ahmFaraz4/cortex`. Commits laufen unter der anonymen GitHub-Adresse (`…@users.noreply.github.com`), nicht unter der privaten E-Mail.
- `index.html` lädt jetzt `vendor/` (pdf.js, Schriften) lokal. Für das Claude-Artifact baut `npm run artifact` eine Variante mit den CDN-Links (`dist-artifact/index.html`). Es bleibt also **eine** Quelldatei für beide Versionen.
- `vendor/` wird nicht committet, `npm install` + `npm run vendor` (läuft auch automatisch vor `npm start`/`npm run dist`) erzeugt es.
- Vorlagen: Quelle bleibt `C:\Users\frazi\Cortex\Vorlagen`. `npm run vorlagen` kopiert sie nach `app/vorlagen` (ohne `Faraz/original` und `_entwurf-logo`), der Installer liefert sie mit. Beim Start kopiert die App jeden Vorlagenordner nach `~/Cortex/Vorlagen`, **aber nur, wenn er dort noch fehlt**. Eigene Änderungen werden nie überschrieben.
- Electron-Profil (Cache usw.) liegt in `~/Cortex/.electron` statt in `%APPDATA%`, damit alle App-Daten in `~/Cortex` bleiben. Fenstergröße und -position werden in `~/Cortex/.electron/window.json` gemerkt.
- **Keine automatischen Updates:** electron-updater bräuchte bei einem privaten Repository ein GitHub-Token in der App, das wäre ein Sicherheitsrisiko. Updates also manuell: neuen Installer aus den Releases über die alte Version installieren (README erklärt das).
- Ohne Code-Signing-Zertifikat zeigt Windows beim Installieren „Unbekannter Herausgeber“ → „Weitere Informationen“ → „Trotzdem ausführen“.
- Menüleiste ausgeblendet, alle Kürzel laufen über die Seite. F12 öffnet die Entwicklerwerkzeuge.
- Entwickler-Testhaken (`CORTEX_HOME`, `CORTEX_TEST`, `CORTEX_SHOT`, `window.__cortex`) sind nur aktiv, wenn die App aus dem Quellcode läuft (`npm start`), **nie** in der installierten Version.
- `npmRebuild: false`, weil node-pty fertige Binärdateien mitbringt. Ein Neubau bräuchte Visual Studio, das auf dem Rechner nicht installiert ist.

**Schritt 4 – Claude-Panel**
- Unten im Editor-Bereich, Knopf „Claude“ oben rechts oder **Strg+J** (wie das Panel in VS Code). Höhe per Ziehen am oberen Rand verstellbar, wird gemerkt. Offen/zu wird ebenfalls gemerkt.
- Startet `cmd.exe /k claude` im Projektordner. Nach dem Beenden von Claude bleibt die Konsole offen. Ist Claude Code nicht installiert (Stand heute Nacht: **nicht installiert**), zeigt das Panel die Installationsbefehle, und das Terminal läuft trotzdem im Projektordner.
- Bilder: Drag & Drop, Strg+V mit einem Bild in der Zwischenablage oder „Image…“ → gespeichert in `<Projekt>/.cortex/attachments/<Zeit>-name.png`. Der Pfad wird in die Eingabezeile von Claude geschrieben, Claude öffnet das Bild dann selbst. `.cortex/` ist ein versteckter Ordner und taucht im Dateibaum nicht auf.
- „Fix with Claude“: im Issues-Reiter bei jedem Fehler, oben im Log und im Panel. Schickt Fehlermeldung, Datei, Zeile, ±3 Zeilen Quelltext und einen Log-Auszug als **einen** Einfügevorgang (bracketed paste) und drückt Enter. Ohne installiertes Claude Code wird nichts gesendet (sonst würde cmd.exe den Text ausführen).
- Offline: Beim Öffnen wird `api.anthropic.com` per DNS geprüft. Ohne Netz erscheint der Hinweis im Panel, der Rest der App ist davon unabhängig.
- Kein eigenes Chat-Panel über das Agent SDK (laut Abschnitt 10 „später optional“).

**Artifact**
- **Nicht veröffentlicht.** Das Artifact-Werkzeug verlangt, dass die live Version (1968 Zeilen) vor dem Überschreiben vollständig gelesen wird. Das passte am Ende der Nacht nicht mehr in die Sitzung. Die fertige Datei liegt in `app/dist-artifact/index.html` (`npm run artifact`). Veröffentlichen in einer neuen Sitzung: „Lies die live Version von https://claude.ai/artifact/F2oQ7KWvFqDrheT18AWqKY und veröffentliche dann `app/dist-artifact/index.html` (dict/ bleibt unverändert)“. Empfehlung: lieber gleich die Windows-App nutzen, dann ist das nicht mehr nötig.

**Offen / nicht getestet**
- 6.4 (Startmenü-Name „Galley LaTeX“ der Artifact-App) lässt sich von hier nicht prüfen. Im Startmenü steht noch „Galley LaTeX“. Die Windows-App heißt „Cortex“. Die alte Artifact-App kann deinstalliert werden, sobald die Windows-App passt (Daten in `~/Cortex` bleiben).
- Den Installer selbst habe ich nicht ausgeführt (er schreibt außerhalb von `~/Cortex`). Getestet ist die gepackte App aus `dist/win-unpacked`: Sie startet, hat `settings.json` übernommen und `Projects\Testing` fehlerfrei kompiliert.
- Claude im Panel ist ungetestet, weil Claude Code nicht installiert ist. Getestet sind Terminal, Bilder und das Senden.

## Version 1.1 (26.11.2026) — Entscheidungen

- **Mehrere Projekte:** `shell.html` hält pro Projekt ein `index.html` als iframe. Die Tab-Leiste hat keine eigene Zeile, sie wird in die Werkzeugleiste des sichtbaren Projekts gezeichnet (Wunsch: keine doppelte Leiste). In der Nebeneinander-Ansicht nur links. Die Frames nutzen die IPC-Brücke des Hauptfensters (`parent.claude`), weil das Preload in Subframes nicht zuverlässig lief. Antworten gehen über `e.senderFrame`.
- **Einstellungen** sind ein gemeinsames Objekt (`CortexShell.S`), damit kein Tab die Änderungen eines anderen überschreibt. Layouts liegen pro Projektordner in `S.layouts`.
- **Farben:** Standard ist „Slate“ (dunkel, ruhiges Graublau) bzw. „Stone“ (hell). Grün wurde auf Wunsch entfernt; Jade/Ember/Rosé/Graphite/Mist/Linen/Daylight bleiben wählbar. Das Referenzbild diente nur für Form/Animation, nicht für Farben.
- **Claude-Chat:** `claude -p --input-format stream-json --output-format stream-json --verbose --include-partial-messages --permission-mode <Modus>`; Anhänge als Content-Blöcke (Bild/PDF base64, Text als `<attached-file>`). Sitzung pro Projekt in `S.cpSessions` (Weiterführen per `--resume`). Getestet nur mit einem nachgebauten CLI (`.work/mockclaude.js`), weil Claude Code nicht installiert ist.
- **PDF:** pdf.js `PDFViewer` (Text-Ebene, Links, Suche) mit zwei Ebenen, die beim Neuladen getauscht werden. Annotation-Editor abgeschaltet (verursachte Fehler beim zweiten Laden).
- **Vorlage:** Betreuer- und Datumsfeld haben ein Häkchen; leer+angehakt → `\textcolor{red}{XXXXXXXXX}`.
- **Artifact-Variante** wird nicht mehr gepflegt (die App besteht jetzt aus mehreren Dateien); `scripts/make-artifact.js` ist veraltet.
- Testfenster (`CORTEX_TEST`) öffnen sich im Hintergrund (`showInactive`).

- **Geteilte Ansicht (1.1.2):** nur der linke Frame zeigt einen Dateibaum; er gehört dem Projekt, in dessen Editor zuletzt geklickt wurde (`CortexShell.focused` → `setTreeOwner`). Klicks, Rechtsklick, Seitenleisten-Knöpfe, Hochladen und Bild-Ziehen werden an dieses Projekt weitergereicht. Die geteilte Ansicht hat eigene Layouts (`S.layouts[ordner|split]`), die normale Aufteilung bleibt unverändert.
- Ablage-Felder beim Verschieben räumen sich jetzt auch ohne `dragend` auf (1.1.1).

- **Import (1.2.0):** `analyzeProject()` erkennt Hauptdatei (Magic Comment `% !TEX root`, sonst Ranking: documentclass+begin{document}, Anzahl \input, Name main/thesis …, Standalone-Grafiken abgewertet, 2 Ordnerebenen) und Compiler (Magic Comment > VS-Code-Rezept > .latexmkrc > fontspec/unicode-math → XeLaTeX, Lua-Pakete → LuaLaTeX). Compiler gilt jetzt pro Projekt (`.cortex.json` → `engine`, `ENG()`), Einstellungen haben „Default compiler“ und „Compiler für dieses Projekt“. Overleaf-.zip wird mit Windows-`tar.exe` entpackt. VS-Code-Ordner werden an Ort und Stelle geöffnet; nur `.cortex.json` und `build/` kommen dazu.

- **Build-Prüfung (1.2.0 nachgebessert):** Der erste 1.2.0-Installer war abgeschnitten (253 KB) und startete nicht. `npm run dist` prüft jetzt mit `scripts/verify-dist.js`, dass Installer und portable .exe der aktuellen Version vollständig sind (> 50 MB), und bricht sonst ab; erst danach räumt `clean-dist.js` alte Versionen weg.

- **Smarte Vorschläge (1.2.1):** `inMath()` erkennt Formeln ($…$, \(…\), \[…\], $$, Mathe-Umgebungen). In Formeln: Mathe-Befehle zuerst, Gliederung (TEXTONLY) ausgeblendet; außerhalb wird ein Mathe-Befehl beim Auswählen als `$\alpha$` eingefügt. Eigene Befehle aus .tex/.sty/.cls (newcommand, DocumentCommand, def, DeclareMathOperator, DeclarePairedDelimiter) stehen immer oben. Abkürzungen (newacronym, acro, DeclareAcronym, newglossaryentry) für \ac{…}/\gls{…}. \ref sortiert passende Labels nach Wort davor (Abbildung → fig:, Tabelle → tab:, Gleichung/eqref → eq:, Kapitel → sec:). Nach Auswahl eines Befehls mit `{` öffnet die passende Liste sofort.

- **Argument-Vorschläge (1.2.3):** `argContext()` erkennt bei jedem Befehl, in welchem `[Option]`/`{Argument}` der Cursor steht (Tabellen `ARGS`, `ENVARGS`), `argItems()` liefert die Werte: Farben (+ eigene \definecolor), siunitx-Einheiten, Längen/Abstände, Klassen + Klassenoptionen, Seiten-/Literaturstile, Sprachen, lstlisting-Sprachen, TikZ-Bibliotheken, Zähler (+ \newcounter), Float-Positionen, tabular-Spalten, Schlüssel=Wert-Listen (includegraphics, hypersetup, geometry, lstset, captionsetup; nach `=` die passenden Werte), `\label{` → fertiger Vorschlag aus Umgebung + Caption/Überschrift. Neue Befehle: Eintrag in `ARGS` ergänzen.

## Overleaf-Sync (1.5.0, 28.11.2026) — Entscheidungen

- **Transport:** Overleaf-Git-Bridge (`https://git.overleaf.com/<id>`, Benutzer `git`, Passwort = Token). Systemweites `git` wird ohne Shell aufgerufen; `credential.helper` leer, `GIT_TERMINAL_PROMPT=0` (nie ein Passwortfenster). Netzwerk nur bei Klonen/Sync auf Knopfdruck – kein Hintergrund-Abgleich.
- **Token:** nur per `GIT_CONFIG_COUNT/KEY/VALUE` (Authorization-Header) an git, also weder in argv noch auf der Platte; gespeichert mit `safeStorage` (DPAPI) in `~/Cortex/.electron/overleaf-token.bin`; in Fehlermeldungen/Log geschwärzt.
- **Ablauf:** Puffer speichern → `add -A` + Commit → Backup-Ref → `fetch` → `merge --no-ff` (kein Rebase: Historie bleibt nachvollziehbar, Abbruch trivial) → `push HEAD:master`; bei „rejected“ bis zu 2 neue Runden. Kein Force-Push, kein `reset --hard`. Editor ist während des Syncs schreibgeschützt.
- **Konflikte:** Merge bleibt offen (MERGE_HEAD), auch über Neustarts; Dialog pro Datei (mine/theirs/both/manual), „manual“ wird abgelehnt solange Marker im Text stehen. Kompilieren ist gesperrt, bis entschieden ist. „Abort“ = `merge --abort`.
- **Lokal-only-Dateien:** `build/`, `.cortex.json`, `.cortex-*` in `.git/info/exclude`; `core.autocrlf=false` im Repo, damit Dateien bytegleich mit Overleaf bleiben.
- **Klonen** in einen temporären Ordner, dann umbenennen (mit Wiederholung, weil Virenscanner frische Dateien kurz sperren).
- **Bewusst nicht drin:** bestehendes lokales Projekt nachträglich mit Overleaf verbinden (verschiedene Historien) – stattdessen aus Overleaf klonen. Mehrere Branches (Overleaf kennt nur einen).
- **Tests:** `tests/overleaf.test.js` (node:test, 24 Fälle, offline). End-to-End in der App mit `CORTEX_OVERLEAF_BASE=file:///…` (nur Entwicklungsmodus) geprüft: Klonen, Sync-Knopf, Konfliktdialog, Neustart mit offenem Konflikt, Auflösen, Hochladen.

## Offen: Overleaf-Kommentare + Live-Abgleich (Plan, noch nicht gebaut)

- Git-Bridge überträgt **keine Kommentare**; Overleaf warnt, dass Git-Pushes Kommentare/Track-Changes verlieren oder verschieben können (v. a. bei Umbenennen/Verschieben). Bis dahin: Dateien mit Kommentaren nicht in Cortex umbenennen.
- Gewünscht (28.11.2026): Kommentare des Kollegen in Cortex sehen, ohne ständig Sync zu klicken. Netzwerk ist dafür okay, nur Kompilieren muss lokal bleiben.
- Plan: Cortex verbindet sich wie ein Browser-Tab mit Overleafs (inoffiziellem) Echtzeit-Protokoll (socket.io joinDoc/applyOtUpdate, REST /project/<id>/threads), wie die VS-Code-Erweiterung „Overleaf Workshop“. Login in einem Electron-Fenster (unterstützt Hochschul-SSO), Session-Cookie mit safeStorage verschlüsselt.
- Schritte: (1) Kommentare lesen und im Editor markieren + Seitenleiste, (2) Live-Abgleich des Textes per OT (Kommentare bleiben dann korrekt verankert), offline puffern und beim Verbinden nachziehen, (3) antworten/erledigen. Git-Sync bleibt als Backup/Fallback.
- Risiko: inoffizielle Schnittstelle kann sich ändern → defensiv bauen, bei Fehlern auf Git-Sync zurückfallen.

