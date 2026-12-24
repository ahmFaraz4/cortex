## System: files, processes, window state, install, updates

rustyCortex uses its own identity and data folder (`~/RustyCortex`), and only reads `~/Cortex` once to import settings and dictionary. Rows describe the old behaviour; differences required for the side-by-side install are noted.


### Identity, start, single instance

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| U01 | One running instance: a second start brings the open window to the front (restored from minimized) and ends. The Rust app needs its own lock, so both apps run side by side. | electron/main.js:19, 107 | done | app/src/single.rs | own names; second start checked by the installer test of the workflow where it does so, bringing to the front written after the old code, not tried |
| U02 | Own app user model id (old: `de.faraz.cortex`) for taskbar grouping and pin; must differ. | electron/main.js:17 | partly | app/src/main.rs `APP_ID` | written after the old code, not tried in the taskbar |
| U03 | Data in `~/Cortex`: `settings.json`, `dictionary.txt` (one word per line), `Vorlagen` (templates), `.electron` (window state, token, logs, web session). | electron/main.js:18; index.html:2094 | done | core/src/settings.rs, app/src/g.rs `save` | e2e strip, settings; own folder ~/RustyCortex |
| U04 | Settings are written 300 ms after the last change as formatted JSON; unknown keys are kept. | shell.html:67 | done | core/src/settings.rs, app/src/g.rs `save` | e2e strip, settings; own folder ~/RustyCortex |
| U05 | The app works fully offline; the network is used only for Overleaf, the update check and Claude Code. | electron/main.js:119 | done | – | by design |
| U06 | Closing the main window closes PDF windows and quits; all child processes and terminals end with it. | electron/main.js:89, 108, 281 | done | app/src/app.rs `closing`, proj.rs `shutdown` | e2e window, pdf, save |

### Window state

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| U07 | First start: centred, 1440×900 or 90 % of the work area if smaller; maximized when the work area is under 1600 px wide or 950 px high. | electron/winstate.js:36, 39 | done | app/src/winstate.rs | unit tests (cases of winstate.test.js) |
| U08 | Size and position are saved 400 ms after a change and at closing (`window.json`) and restored. | electron/main.js:80, 85 | done | app/src/app.rs `track` | unit tests; restoring on real Windows written after the old code, not tried |
| U09 | A window snapped to a half, third or quarter (tolerance 8 px) is remembered as maximized, its free size is kept. | electron/winstate.js:14, 46 | done | app/src/winstate.rs | unit tests (cases of winstate.test.js) |
| U10 | Saved position is only used if at least half of the window is on an existing screen; otherwise the default. Size is limited to the screen. | electron/winstate.js:31 | done | app/src/winstate.rs | unit tests (cases of winstate.test.js) |
| U11 | A minimized window does not change the saved state; full screen counts as maximized. | electron/winstate.js:49 | done | app/src/winstate.rs | unit tests (cases of winstate.test.js) |
| U12 | The window appears only when its content is ready (no white flash). | electron/main.js:84 | done | eframe | the window is shown with its first picture |
| U13 | Port the tests for snapping, restoring and tracking. | tests/winstate.test.js:7, 18, 36 | done | app/src/winstate.rs | unit tests (cases of winstate.test.js) |

### File access and safety

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| U14 | Reads and writes of the same file run one after the other (path compared case-insensitively). | electron/main.js:137 | done | core/src/fsio.rs, project/src | unit tests, e2e save, extern |
| U15 | Saving never empties a file first: the content is written over the old one, then cut to length; new files are written directly. | electron/main.js:146 | done | core/src/fsio.rs, project/src | unit tests, e2e save, extern |
| U16 | Before saving, the file on disk is read again; outside changes are merged into the text instead of being overwritten. | index.html:2603 | done | core/src/fsio.rs, project/src | unit tests, e2e save, extern |
| U17 | Reading and saving never overlap; a file that changes while being read is read again until stable (up to 8 times, 60–120 ms); a file that suddenly is empty is never taken over: toast "… was emptied outside Cortex — your text is kept in the editor". | index.html:2582, 2586 | done | core/src/fsio.rs, project/src | unit tests, e2e save, extern |
| U18 | Save failures: toast "Could not save <file>: <reason>"; the text stays marked unsaved. | index.html:2613 | done | core/src/fsio.rs, project/src | unit tests, e2e save, extern |
| U19 | Files are UTF-8; line ends and missing final newline are kept as they are. | electron/main.js:153 | done | core/src/fsio.rs, project/src | unit tests, e2e save, extern |
| U20 | `~` is accepted for the home folder everywhere. | electron/main.js:36 | done | core/src/paths.rs, project/src/ops.rs | unit tests, e2e files |
| U21 | Delete moves to the recycle bin. | electron/main.js:172 | done | core/src/paths.rs, project/src/ops.rs | unit tests, e2e files |

### Clipboard, dialogs, shell

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| U22 | Clipboard: text, pictures (as PNG) and files copied in Explorer can be pasted. | electron/main.js:175 | partly | app/src/clip.rs, claude-ui | text everywhere (e2e hover); pictures and files only in the Claude panel |
| U23 | Native dialogs: choose folder (with "new folder"), open several files (starts in Documents, PDF filter), save a copy (starts in Downloads). | electron/main.js:188, 194, 200 | partly | dialogs/src/sys.rs | called; native windows cannot be driven by the tests |
| U24 | Show in Explorer, open with the default program, open http(s) / mailto links in the browser; nothing external ever loads inside the app. | electron/main.js:55, 170 | partly | app/src/app.rs `explorer`, proj.rs `open_default` | written after the old code, not tried |
| U25 | Context menus are native Windows menus with submenus, separators, disabled and checked entries and accelerator texts. | electron/main.js:229; index.html:917 | partly | ui/src/menu.rs | same entries, submenus, keys; drawn by the app instead of native Windows menus |
| U26 | Printing the window through the system print dialog. | electron/main.js:208 | missing | – | the old window had the call but no button or menu entry uses it |
| U27 | PDF in its own window: 820×1000 (at least 360×300), one per project, a second call focuses it, placed where it was dropped, closes with the project or main window. | electron/main.js:217; index.html:4725 | partly | app/src/panes.rs `overlays` | e2e pdf (opens, closes, forward search); position after dragging out not tried |

### Processes and tools

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| U28 | Child processes run hidden (no console window), output is streamed, stopping kills the whole process tree. | electron/main.js:242, 256 | done | core/src/proc.rs | unit tests |
| U29 | TeX folders: if `pdflatex` is not in PATH the newest `C:\texlive\<year>\bin\{windows,win64,win32}` or MiKTeX folder is added at the end. | electron/main.js:23 | done | tex/src/tools.rs | unit tests of rc-tex; e2e settings |
| U30 | A TeX bin folder from the settings has priority over PATH. | home.html:494 | done | tex/src/tools.rs | unit tests of rc-tex; e2e settings |
| U31 | Terminals: see 80-claude. | electron/main.js:266 | done | term, claude-ui | see 80-claude |

### Templates

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| U32 | Bundled templates are copied to the data folder at start when a folder of that name is missing; changed ones are never overwritten. The public build may only contain the generic templates of the repository. | electron/main.js:39 | done | project/src/templates.rs, dialogs/src/new_project.rs | e2e home |
| U33 | Each folder with a `template.json` appears in New project; `_basis` holds the common files. | index.html:4103; electron/main.js:42 | done | project/src/templates.rs, dialogs/src/new_project.rs | e2e home |

### Installer

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| U34 | Per-user installer without admin rights (assisted, folder not selectable), desktop and Start menu shortcut, starts the app at the end, listed in Windows "Apps". Rust: other name, folder, shortcuts, registry keys. | package.json:79 | partly | installer of the workflow | see the installer test in the workflow; pin and desktop icon after an update not tried |
| U35 | Update over an existing installation keeps the taskbar pin and does not bring back a deleted desktop icon. | build/installer.nsh:3 | partly | installer of the workflow | see the installer test in the workflow; pin and desktop icon after an update not tried |
| U36 | Uninstalling keeps settings, templates and projects. | package.json:88 | partly | installer of the workflow | see the installer test in the workflow; pin and desktop icon after an update not tried |
| U37 | Portable version: one exe without installation; it cannot update itself. | package.json:71; electron/main.js:381 | partly | installer of the workflow | see the installer test in the workflow; pin and desktop icon after an update not tried |

### Updates

The Rust app must **never** offer or install releases of Electron Cortex (same repository). Until it has its own update source: no check, no update row, or a plain statement in Settings.

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| U38 | Quiet check 10 s after start; result only as toast "Cortex <v> is available — Settings → Updates". Nothing is downloaded without a click. | electron/main.js:94; index.html:4175 | partly | update/src, app/src/update_ui.rs | unit tests; without a release of rustyCortex there is nothing to install, so never run for real |
| U39 | Settings → Updates: version, button (Check for updates / Checking… / Download update / Downloading… / Restart & update / Try again / Check again), text, progress bar. | index.html:4140 | partly | update/src, app/src/update_ui.rs | unit tests; without a release of rustyCortex there is nothing to install, so never run for real |
| U40 | Small app update (a few MB, SHA-512 checked) without installer when the shell fits, else the full installer. | electron/main.js:415; electron/appupdate.js:53, 64, 105 | missing | – | always the whole installer (the program is one file) |
| U41 | "Restart & update" saves all open files, ends processes, restarts within seconds. | index.html:4162; electron/main.js:474 | partly | update/src, app/src/update_ui.rs | unit tests; without a release of rustyCortex there is nothing to install, so never run for real |
| U42 | An app update that fails to start is marked bad and the previous version starts instead. | electron/boot.js:45, 52; electron/appupdate.js:138 | missing | – | always the whole installer (the program is one file) |
| U43 | Friendly errors: no connection, access refused / limit, damaged download, no update information. | electron/main.js:385 | partly | update/src, app/src/update_ui.rs | unit tests; without a release of rustyCortex there is nothing to install, so never run for real |
| U44 | Not available in portable version, from source or on other systems: an explanation is shown instead of the button. | electron/main.js:379 | partly | update/src, app/src/update_ui.rs | unit tests; without a release of rustyCortex there is nothing to install, so never run for real |
| U45 | Log `update.log` (rotated at 200 kB); old update folders are removed 15 s after start, the previous one is kept. | electron/main.js:372, 456 | partly | update/src, app/src/update_ui.rs | unit tests; without a release of rustyCortex there is nothing to install, so never run for real |

### Test hooks

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| U46 | Development only: run a script and save a screenshot after start, use local stand-ins for Overleaf (web and Git), keep the test token in memory; test windows are invisible and take no focus. The Rust app needs equivalents for CI. | electron/main.js:96, 84, 497, 511 | done | app/src/testing.rs, tools/e2e.py | this is what the e2e tests use |
