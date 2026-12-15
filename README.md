# Cortex

Ein LaTeX-Editor wie Overleaf, der komplett auf deinem Rechner läuft: Projekte sind normale Ordner, kompiliert wird mit deinem TeX Live, das PDF aktualisiert sich beim Tippen.

## ⬇ Download

**[Neueste Version herunterladen](https://github.com/ahmFaraz4/cortex/releases/latest)** – dort unter „Assets“:

| Datei | Wofür |
|---|---|
| `Cortex-Setup-x.y.z.exe` | Installer: Startmenü + Desktop-Verknüpfung, startet schneller |
| `Cortex-x.y.z-portable.exe` | Einzelne Datei ohne Installation, einfach doppelklicken |

Die .exe-Dateien liegen nicht im Code (Ordner `dist/` fehlt absichtlich): GitHub erlaubt im Repository nur Dateien bis 100 MB, die App hat ~120 MB. Deshalb kommen fertige Versionen immer unter **Releases**.

- Editor mit LaTeX-Hervorhebung, Autovervollständigung (`\cite`, `\ref`, Befehle, Umgebungen), Rechtschreibung (Deutsch/Englisch, auch falsche Groß-/Kleinschreibung wie „STrahlung“) und Autokorrektur
- Grammatik- und Stilprüfung mit Claude (Knopf „✓ Grammar“ unten im Editor oder Strg+Shift+G): falsche Artikel, Fälle, Verbformen, Kommas und holprige Sätze werden blau bzw. grün unterstrichen, ein Klick übernimmt den Vorschlag
- Live-PDF mit SyncTeX (Doppelklick im PDF springt zur Quelle, „Show in PDF“ umgekehrt)
- **Schnelles Kompilieren:** vorkompilierte Präambel, schnelle Dateisuche ohne TeX-Live-Datenbank und weitere Läufe nur bei Bedarf (Biber, Querverweise). Ein Lauf eines 10-seitigen Berichts dauert ca. 1 s.
- Vorlagen mit Deckblatt-Feldern („My template“, „Cortex template“), anpassbar in `C:\Users\<du>\Cortex\Vorlagen`
- **Offline:** Alles außer dem Claude-Panel, den Updates und dem Overleaf-Sync (nur auf Knopfdruck) läuft ohne Internet.
- **Overleaf-Sync:** Overleaf-Projekte lokal bearbeiten und Änderungen mit Kollegen austauschen (siehe [Mit Overleaf zusammenarbeiten](#mit-overleaf-zusammenarbeiten))
- **Claude Code integriert** (Strg+J), wie die VS-Code-Erweiterung: jeder Chat ist eine eigene Claude-Code-Session, frühere Chats (auch aus Terminal/VS Code) über den Titel oben fortsetzen; Modell, Effort und Modus (Ask before edits / Edit automatically / Plan mode / Full access) unter dem Eingabefeld; Freigabe-Karten für Befehle und Änderungen (Allow / Always allow / Deny), Rückfragen und Pläne direkt im Chat, Denken sichtbar, Stopp mit Esc, `/`-Befehle und `@`-Dateien; Bilder/Texte/Dateien per Strg+V oder Drag & Drop; „Fix error“; Terminal-Modus per >_
- **PDFs aus der Dateiliste** öffnen im Editor (wie Bilder); viele Tabs scrollen waagerecht statt sich zu überlappen
- **Updates** direkt in der App (Einstellungen → Updates)
- **Claude und du gleichzeitig in derselben Datei:** Änderungen von Claude (oder anderen Programmen) werden live in den offenen Editor eingearbeitet, auch während du tippst. Nichts wird beim Speichern überschrieben; nur wenn beide exakt dieselbe Zeile ändern, gilt Claudes Version und deine Zeile liegt in der Zwischenablage
- **Vorschau beim Überfahren mit der Maus:** Formeln werden gerendert angezeigt (KaTeX, offline, mit deinen eigenen Makros); bei \ref/\label die Gleichung, Abbildung, Tabelle, das Listing oder der Abschnitt samt Nummer und Seite; bei \cite der Literatureintrag. Dieselbe Karte erscheint neben den Vorschlägen beim Tippen von \ref{ bzw. \cite{
- **Strg+Tab** wie Alt+Tab in Windows: Strg halten, mit Tab durch die Tabs im Editor bzw. im PDF-Bereich, loslassen öffnet. **Strg+Shift+Tab** zeigt genauso eine Liste der offenen Projekte
- **Mehrere Projekte** als Tabs in der Werkzeugleiste (+), Strg+Klick auf zwei Tabs → Rechtsklick → nebeneinander
- **Bereiche verschiebbar:** an der Überschrift ziehen (Dateien, PDF, Claude); PDF auf den Editor = Tab, aus dem Fenster gezogen = eigenes Fenster (zweiter Bildschirm). Größen gelten pro Projekt, Symbol neben den Einstellungen setzt zurück
- **PDF-Viewer** mit markierbarem Text, Suche (Strg+F im PDF) und klickbaren Verweisen
- **Bilder** aus der Dateiliste in den Editor ziehen → Figure-Dialog (Größe, Label, Caption)
- **Import** (Projekte → Import…): Ordner aus VS Code / TeXstudio (bleiben dort, VS Code funktioniert weiter) oder Overleaf-.zip. Hauptdatei (`% !TEX root`, `\documentclass` + `\begin{document}`) und Compiler (`% !TEX program`, VS-Code-Rezept, `.latexmkrc`, fontspec → XeLaTeX) werden erkannt und pro Projekt gespeichert
- **Aussehen:** Einstellungen → Appearance: Dunkel/Hell/Windows, mehrere UI-Stile, Farbschema und Schriftgröße des Editors

## Installieren

1. Auf GitHub im Repository rechts auf **Releases** klicken und die neueste `Cortex-Setup-x.y.z.exe` herunterladen.
   Oder im Terminal: `gh release download --repo ahmFaraz4/cortex --pattern "*.exe"`
2. Die Datei starten. Windows zeigt **„Der Computer wurde durch Windows geschützt / Unbekannter Herausgeber“**, weil die App nicht mit einem gekauften Zertifikat signiert ist. Auf **„Weitere Informationen“ → „Trotzdem ausführen“** klicken. Das ist bei selbst gebauten Apps normal.
3. Cortex steht danach im Startmenü und auf dem Desktop.

**Ohne Installation:** `Cortex-x.y.z-portable.exe` ist eine einzelne Programmdatei. Speichern, wo du willst, z. B. auf dem Desktop, und doppelklicken. Der Start dauert ein paar Sekunden länger, weil sich die App dabei jedes Mal kurz entpackt.

Voraussetzung: TeX Live (oder MiKTeX) mit `pdflatex`, `biber` und `mylatexformat`.
Alle Daten bleiben in `C:\Users\<du>\Cortex` (Einstellungen, eigenes Wörterbuch, Vorlagen, Projekte). Beim Deinstallieren wird davon nichts gelöscht.

## Mit Overleaf zusammenarbeiten

Kollegen arbeiten in Overleaf, du in Cortex – am selben Projekt. Cortex nutzt dafür die **Git-Integration von Overleaf** (Premium bzw. Hochschullizenz).

**Einrichten (einmal):**
1. [Git für Windows](https://git-scm.com/download/win) installieren (falls noch nicht vorhanden).
2. In Overleaf: **Account settings → Git integration → Generate token**. Den Token in Cortex unter **Einstellungen → Overleaf → Enter token…** einfügen.

**Projekt holen:** Projekte → Import… → **„Overleaf project, kept in sync“** → Projektlink aus dem Browser einfügen (`https://www.overleaf.com/project/…`), Ordner wählen, „Download project“.

**Arbeiten:** ganz normal offline. Der Knopf **Overleaf** in der Werkzeugleiste (Zahl = geänderte Dateien) synchronisiert: Cortex speichert alle Dateien, lädt die Änderungen der Kollegen herunter, führt sie mit deinen zusammen und lädt das Ergebnis hoch. Nur in diesem Moment geht Cortex online.

**Wenn ihr dieselbe Stelle geändert habt:** Es wird nichts überschrieben. Ein Dialog zeigt die betroffenen Dateien; pro Datei „Keep mine“, „Take Overleaf’s“, „Compare“ oder „Edit myself“ (die Stellen sind mit `<<<<<<<` / `=======` / `>>>>>>>` markiert, danach „Mark as resolved“). Bei Bildern kann man beide behalten (`bild.overleaf.png`). „Abort sync“ stellt deinen Stand exakt wieder her; „Later“ schließt den Dialog (bis zur Entscheidung wird nicht kompiliert).

**Kommentare und Änderungen (Review):** Nach jedem Abgleich zeigt der Editor die Overleaf-Kommentare (gelb) und die nachverfolgten Änderungen (Farbe je Person, Löschungen als kleine Marke). Der Knopf **Review** (Strg+Umschalt+R) öffnet die Liste: antworten, erledigen, wieder öffnen, löschen, Änderungen annehmen oder ablehnen, als CSV exportieren. Text markieren + Strg+Umschalt+M = neuer Kommentar. Nötig ist die einmalige Anmeldung unter **Einstellungen → Overleaf account**; ohne Internet bleibt der letzte Stand lesbar. Cortex nutzt dafür die Schnittstellen des Overleaf-Editors – sie sind nicht offiziell und können sich ändern; der Datei-Abgleich hängt nicht davon ab.

**Sicherheit:**
- Deine Änderungen werden vor jedem Abgleich als Git-Commit gesichert, zusätzlich zeigt eine Sicherungsmarke (`refs/cortex/backup/…`, die letzten 30) auf deinen Stand. Es gibt kein Überschreiben auf Overleaf (kein Force-Push) und kein Zurücksetzen lokaler Dateien.
- Der Token liegt nur verschlüsselt (Windows-DPAPI) in `~/Cortex/.electron/overleaf-token.bin` – nicht in Einstellungen, Projektdateien, `.git/config` oder Logs. „Remove“ in den Einstellungen löscht ihn.
- `build/` und `.cortex.json` werden nie zu Overleaf hochgeladen (lokal in `.git/info/exclude`, die `.gitignore` des Projekts bleibt unverändert).
- Protokoll für Fehlersuche (ohne Token): `~/Cortex/.electron/overleaf.log`.

**Häufige Meldungen:** *Token rejected* → neuen Token erzeugen. *Project not found* → Link prüfen bzw. ob das Projekt mit dir geteilt ist. *Cannot be reached* → offline, einfach später erneut. *A colleague changed the project at the same moment* → nochmal auf Overleaf klicken.

## Updates

**Einstellungen → Updates → „Check for updates“.** Cortex fragt die neueste Version unter GitHub-Releases ab (zusätzlich einmal still kurz nach dem Start). Ist nichts neuer, wird nichts heruntergeladen und nichts neu gestartet. Projekte und Einstellungen in `C:\Users\<du>\Cortex` bleiben unberührt. Es gibt zwei Wege:

- **App-Update (der Normalfall, ohne Installer):** Hat sich nur Cortex' eigener Code geändert (index.html, electron/*.js, dict/, vendor/ …), lädt „Download update“ nur `cortex-app-x.y.z.pack` (ein paar MB), prüft die sha512-Prüfsumme und entpackt nach `~/Cortex/.electron/app-updates/<version>/`. „Restart & update“ speichert offene Dateien und startet Cortex einfach neu; `electron/boot.js` startet dann die neuen Dateien. Es läuft kein Installer, deshalb bleiben Taskleisten-Pin, Startmenü und Desktop genau wie sie sind. Startet eine neue Version nicht (Absturz vor dem ersten Fenster), merkt Cortex sich das (`app-updates/bad.json`) und startet wieder die vorige. Alte Ordner werden aufgeräumt (aktuell + vorige bleiben). Ein Log liegt in `app-updates/update.log`.
- **Voll-Update (Installer):** Nur wenn sich Electron (Hauptversion) oder die mitgelieferten Module (node-pty, electron-updater) geändert haben, oder `cortexMinShell` in `package.json` höher ist als die installierte Version. Dann wie bisher: nur die geänderten Teile des Installers (Blockmap), „Restart & update“ installiert still und startet neu. Der Installer behält Taskleisten-Pin und Startmenü-Eintrag und legt kein Desktop-Symbol neu an, wenn du es gelöscht hast (`build/installer.nsh`; deshalb ist der Installationsordner fest `%LOCALAPPDATA%\Programs\Cortex`).

- Das Repository ist öffentlich, für Updates ist keine Anmeldung nötig. Ist die GitHub CLI angemeldet (`gh auth login`) oder `GH_TOKEN` gesetzt, nutzt Cortex den Token für ein höheres Abfragelimit; er wird nicht gespeichert.
- Nur die installierte Version (Setup) aktualisiert sich selbst; die portable .exe muss neu heruntergeladen werden.
- Versionen vor 1.4.0 haben noch keine Update-Funktion: 1.4.0 einmal von Hand drüber installieren, danach geht es in der App.

## Entwickeln

```powershell
npm install          # lädt Electron & Co. (einmalig)
npm start            # App aus dem Quellcode starten (F12 = Entwicklerwerkzeuge)
npm test             # Headless-Test mit echtem TeX Live + Overleaf-Sync-Tests (offline, lokales Git)
npm run dist         # Installer bauen → dist\Cortex-Setup-x.y.z.exe
npm run vorlagen     # Vorlagen aus ..\Vorlagen in den Installer übernehmen
npm run artifact     # Variante für das Claude-Artifact bauen (dist-artifact\index.html)
```

### Aufbau

| Datei/Ordner | Inhalt |
|---|---|
| `shell.html` | Rahmenfenster: hält ein Projekt pro Tab (iframe), zeichnet die Tab-Leiste in die Werkzeugleiste |
| `index.html` | Editor eines Projekts (HTML + CSS + JS, ohne Build-Schritt) |
| `viewer.js` | PDF-Viewer (pdf.js PDFViewer, Text, Links, Suche, flackerfreies Neuladen) |
| `pdfwin.html` | PDF im eigenen Fenster |
| `theme.css`, `uitheme.js` | UI-Stile und Editor-Farbschemata |
| `electron/main.js` | Hauptprozess: Fenster, Dateizugriff, Prozesse (pdflatex …), Menüs, Terminal |
| `electron/overleaf.js` | Overleaf-Sync (Git-Bridge): Klonen, Abgleich, Konflikte, Token-Speicher – ohne Electron testbar |
| `electron/overleaf-web.js` | Overleaf-Review: Kommentare und nachverfolgte Änderungen lesen und bearbeiten – ohne Electron testbar |
| `review.js` | Findet die Stellen der Kommentare und Änderungen im lokalen Text |
| `electron/preload.js` | Brücke: stellt `claude.use("desktop")` mit derselben API wie im Artifact bereit |
| `electron/boot.js` | Start-Einstieg: startet `main.js` aus der Installation oder aus einem heruntergeladenen App-Update |
| `electron/appupdate.js` | App-Updates ohne Installer: Pack-Format, Manifest, Prüfsummen, Auswahl/Rückfall, Aufräumen – ohne Electron testbar |
| `build/installer.nsh` | Ergänzung zum NSIS-Installer: kein neues Desktop-Symbol bei Updates |
| `dict/` | Wörterbücher für Rechtschreibung und Autovervollständigung |
| `vorlagen/` | Mitgelieferte Vorlagen (werden beim ersten Start nach `~/Cortex/Vorlagen` kopiert) |
| `scripts/` | Hilfsskripte (Vendor-Dateien, Icon, Vorlagen, Artifact) |
| `tests/test.js` | Headless-Test (jsdom + echtes TeX) |
| `tests/overleaf.test.js` | Overleaf-Sync: lokales Bare-Repo spielt Overleaf, ein zweiter Klon den Kollegen (Konflikte, Abbruch, Offline, Push-Rennen, Token) |
| `tests/overleaf-web.test.js`, `tests/review.test.js` | Overleaf-Review gegen einen nachgestellten Overleaf-Server (`tests/fake-overleaf.js`) und die Stellensuche |
| `tests/appupdate.test.js` | App-Updates: Versionen, Pack/Prüfsummen, Auswahl, Rückfall bei kaputtem Start, Aufräumen, Token nur an GitHub-API, boot.js mit Fake-Electron |

### Kurz erklärt: Git und GitHub

- **Commit** = gespeicherter Zwischenstand mit Beschreibung. `git log --oneline` zeigt alle.
- **Push** = Commits zu GitHub hochladen (`git push`).
- **Release** = eine Version mit fertigem Installer zum Herunterladen. Neue Version: in `package.json` die `version` erhöhen, `npm run dist`, dann
  `gh release create v1.4.1 dist\Cortex-Setup-1.4.1.exe dist\Cortex-Setup-1.4.1.exe.blockmap dist\latest.yml dist\Cortex-1.4.1-portable.exe dist\cortex-app-1.4.1.pack dist\cortex-app.json --title "Cortex 1.4.1" --notes "Was ist neu"`. **`latest.yml`, die `.blockmap`, `cortex-app-x.y.z.pack` und `cortex-app.json` müssen mit hochgeladen werden**, sonst finden installierte Apps das Update nicht (`npm run dist` baut die beiden App-Update-Dateien mit `scripts/make-app-update.js` und prüft, dass alles da ist; nur die App-Update-Dateien neu bauen: `npm run app-update`).
  - `cortex-app.json` sagt, worauf das App-Update läuft: Electron-Hauptversion, Fingerabdruck der Module aus `dependencies` und `cortexMinShell`. Passt eine Installation nicht dazu, nimmt sie automatisch den Installer.
  - **`cortexMinShell` in `package.json` auf die neue Version setzen**, wenn ein Release unbedingt über den Installer kommen muss, obwohl Electron und die Module gleich bleiben – z. B. bei Änderungen an `electron/boot.js`, `build/installer.nsh`, den NSIS-Einstellungen oder an `vorlagen/` (diese Dinge kommen nur mit dem Installer). Ein Electron-Patch-Update (z. B. 45.5.0 → 45.5.1) erreicht installierte Apps ebenfalls nur so.
