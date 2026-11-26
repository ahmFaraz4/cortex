# Cortex

Ein LaTeX-Editor wie Overleaf, der komplett auf deinem Rechner läuft: Projekte sind normale Ordner, kompiliert wird mit deinem TeX Live, das PDF aktualisiert sich beim Tippen.

## ⬇ Download

**[Neueste Version herunterladen](https://github.com/ahmFaraz4/cortex/releases/latest)** – dort unter „Assets“:

| Datei | Wofür |
|---|---|
| `Cortex-Setup-x.y.z.exe` | Installer: Startmenü + Desktop-Verknüpfung, startet schneller |
| `Cortex-x.y.z-portable.exe` | Einzelne Datei ohne Installation, einfach doppelklicken |

Die .exe-Dateien liegen nicht im Code (Ordner `dist/` fehlt absichtlich): GitHub erlaubt im Repository nur Dateien bis 100 MB, die App hat ~120 MB. Deshalb kommen fertige Versionen immer unter **Releases**.

- Editor mit LaTeX-Hervorhebung, Autovervollständigung (`\cite`, `\ref`, Befehle, Umgebungen), Rechtschreibung (Deutsch/Englisch) und Autokorrektur
- Live-PDF mit SyncTeX (Doppelklick im PDF springt zur Quelle, „Show in PDF“ umgekehrt)
- **Schnelles Kompilieren:** vorkompilierte Präambel, schnelle Dateisuche ohne TeX-Live-Datenbank und weitere Läufe nur bei Bedarf (Biber, Querverweise). Ein Lauf eines 10-seitigen Berichts dauert ca. 1 s.
- Vorlagen mit Deckblatt-Feldern („My template“, „Cortex template“), anpassbar in `C:\Users\<du>\Cortex\Vorlagen`
- **Offline:** Alles außer dem Claude-Panel läuft ohne Internet.
- **Claude-Chat:** grafisches Panel (Strg+J) mit Sprechblasen, Vorher/Nachher-Ansicht bei Änderungen, Bilder/Texte/Dateien per Strg+V oder Drag & Drop (ohne Zwischenspeichern), „Fix error“; Terminal-Modus per >_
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

## Updates

Das Repository ist privat. Deshalb gibt es kein automatisches Update. Neue Version installieren: neuen Installer aus den Releases herunterladen und einfach drüber installieren. Einstellungen und Projekte bleiben erhalten.

## Entwickeln

```powershell
npm install          # lädt Electron & Co. (einmalig)
npm start            # App aus dem Quellcode starten (F12 = Entwicklerwerkzeuge)
npm test             # Headless-Test mit echtem TeX Live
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
| `electron/preload.js` | Brücke: stellt `claude.use("desktop")` mit derselben API wie im Artifact bereit |
| `dict/` | Wörterbücher für Rechtschreibung und Autovervollständigung |
| `vorlagen/` | Mitgelieferte Vorlagen (werden beim ersten Start nach `~/Cortex/Vorlagen` kopiert) |
| `scripts/` | Hilfsskripte (Vendor-Dateien, Icon, Vorlagen, Artifact) |
| `tests/test.js` | Headless-Test (jsdom + echtes TeX) |
| `HANDOFF.md` | Übergabe-Dokument mit allen Entscheidungen |

### Kurz erklärt: Git und GitHub

- **Commit** = gespeicherter Zwischenstand mit Beschreibung. `git log --oneline` zeigt alle.
- **Push** = Commits zu GitHub hochladen (`git push`).
- **Release** = eine Version mit fertigem Installer zum Herunterladen. Neue Version: in `package.json` die `version` erhöhen, `npm run dist`, dann
  `gh release create v1.0.1 dist\Cortex-Setup-1.0.1.exe --title "Cortex 1.0.1" --notes "Was ist neu"`.
