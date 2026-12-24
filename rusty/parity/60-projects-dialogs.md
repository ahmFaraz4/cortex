## Projects, templates, import, dialogs, settings, updates UI

### Opening and closing projects

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D01 | A project is any folder with a LaTeX document; nothing is copied. Main document from `.cortex.json` (or old `.galley.json`) if that file exists, else it is detected. | index.html:3760 | done | project/src/analyze.rs `find_main` | `crates/project/tests/template.rs` and unit tests in project/src/analyze.rs |
| D02 | Folder missing: `Folder not found: <path>`; no document: `No LaTeX document (\documentclass) found in that folder`; nothing opens. | index.html:3878 | partly | project/src/home.rs `open_project` | unit tests in project/src/home.rs; the toast is the app's |
| D03 | Already open in another tab: that tab is activated instead (never open twice). | index.html:3885 | missing | – | – |
| D04 | Order on opening: load tree → restore tabs → scan → if linked to Overleaf fetch and merge with the editor read-only → compile → start the Claude panel if visible → conflict dialog if a merge is open. | index.html:3905, index.html:3878 | missing | – | – |
| D05 | Window/tab title: `<project> — Cortex`; project button tooltip `<path> (Ctrl+O)`. | index.html:3897 | missing | – | – |
| D06 | Recent list: newest first, max 30, compared without case on Windows; last project is reopened on start. | index.html:3730, index.html:7009 | partly | project/src/home.rs `add_recent` | unit tests in project/src/home.rs. Logic only; the visible part is the app's and not checked here. |
| D07 | Closing saves all files, closes the PDF window, stops Claude, clears everything and shows Home (the projects dialog without tabs). | index.html:3860 | missing | – | – |
| D08 | Closing an Overleaf project with changes not yet uploaded asks `Close “<name>”?` with number of changes: `Cancel`, `Close without syncing`, `Sync & close` (closes only when the sync succeeded) or `Resolve now` for open conflicts. | index.html:4820 | missing | – | – |
| D09 | Quitting asks the same for every project with unsent changes. | index.html:4816 | missing | – | – |
| D10 | Reset on project change: running compile killed, buffers, issues, PDF, tabs, format state cleared. | index.html:3851 | missing | – | – |
| D11 | Project config `.cortex.json` in the project: `main`, `engine`, `lang`, `template`, `imported`, `created`; other keys are preserved. | index.html:3723 | done | project/src/config.rs | unit tests in project/src/config.rs |

### Finding the main document and compiler

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D12 | Searched: `.tex` files up to 2 folders deep, skipping dot folders and `build out output node_modules _minted* auxil aux`. | index.html:3737 | done | project/src/analyze.rs | unit tests in project/src/analyze.rs |
| D13 | `% !TEX root = …` in any file points to the main document (relative path resolved). | index.html:3767 | done | project/src/analyze.rs | unit tests in project/src/analyze.rs |
| D14 | Otherwise best score among files with `\documentclass`: +100 with `\begin{document}`, −60 standalone, +3 per input/include/bibliography, +25 for usual names (main, thesis, bericht, report, paper, arbeit, …), −4 per path level. | index.html:3756 | done | project/src/analyze.rs | unit tests in project/src/analyze.rs |
| D15 | Compiler detection order: `% !TEX program`, VS Code LaTeX Workshop recipe, `.latexmkrc` ($pdf_mode 5/4 or name), Lua packages/`\directlua` → LuaLaTeX, fontspec/unicode-math/polyglossia/xeCJK/xltxtra → XeLaTeX, else pdfLaTeX. | index.html:3765 | done | project/src/analyze.rs | unit tests in project/src/analyze.rs |
| D16 | Origin label: VS Code (`.vscode/settings.json`), Texpad (`.texpadtmp`), Overleaf (`latexmkrc`). | index.html:3779 | partly | project/src/analyze.rs | unit tests in project/src/analyze.rs. Logic only; the visible part is the app's and not checked here. |

### Projects dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D17 | Dialog `Projects` (780 px): search field (focused, filters name and path), list of recent projects plus all folders of the default location; columns name, parent folder, last opened date/time. | index.html:4012 | partly | dialogs/src/projects.rs, project/src/home.rs `project_list` | Linux: tests/projects.rs `projects`, screenshots compared with the old app. Search field about 36 instead of 42 px high. The app does not use it yet. |
| D18 | Row: click opens; `Show in folder`; `Remove from this list (files stay)`. Missing folders are faded with `folder missing`; click says `That folder no longer exists`. | index.html:4012 | partly | dialogs/src/projects.rs | Linux: tests/projects.rs `projects` (clicks). The app does not use it yet. |
| D19 | Empty texts: `No match.` / `No projects yet. Create one, or open an existing LaTeX folder.` | index.html:4025 | partly | dialogs/src/projects.rs | code only, no test. The app does not use it yet. |
| D20 | Buttons: `Close project` and `Cancel` (when a project is open), `Import…`, `Open existing project…`, `+ New project`. | index.html:4021 | partly | dialogs/src/projects.rs | Linux: tests/projects.rs `projects` (clicks). The app does not use it yet. |
| D21 | `Open existing project…` opens the native folder dialog, starting in the parent of the current project, else the last location, else Home. | index.html:4038, index.html:3959 | partly | dialogs/src/projects.rs, sys.rs (rfd) | Linux: tests/projects.rs `projects` with a stand-in for the Windows dialog; the real dialog and its start folder were not tried. The app does not use it yet. |
| D22 | Own folder browser (only when no native dialog exists): quick places, breadcrumb, folder list, `.tex` files, `+ New folder` inline field. Not reachable in the Windows app. | index.html:3958 | missing | – | not built: it was never reachable in the Windows app |

### New project dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D23 | Fields: template (radio cards; `No template` plus every template folder), project name, location with `Browse…`, live line `Will be created at: <path>`. | index.html:4049 | partly | dialogs/src/new_project.rs | Linux: tests/projects.rs `new_project`, `new_empty_project_exists_already`, `small_window`, screenshots compared. The app does not use it yet. |
| D24 | Last used template and location are preselected (`lastTpl`, `lastLoc`, else default location). | index.html:4056 | partly | dialogs/src/new_project.rs, project/src/templates.rs | Linux: tests/projects.rs `new_project` (location). The app does not use it yet. |
| D25 | Folder name: characters `\ / : * ? " < > \|` removed, spaces → `-`, leading dots and trailing dots/spaces removed; empty name uses the title, else `Give the project a name`. | index.html:4110 | partly | dialogs/src/new_project.rs, project/src/templates.rs | Linux: tests/projects.rs `new_project`, `new_empty_project_exists_already`; unit tests in project/src/templates.rs. The app does not use it yet. |
| D26 | Existing folder: `A folder with that name already exists there`; missing location: dialog `Create location?`. | index.html:4116, index.html:4114 | partly | dialogs/src/new_project.rs, project/src/templates.rs | Linux: tests/projects.rs `new_project`, `new_empty_project_exists_already`; unit tests in project/src/templates.rs. The app does not use it yet. |
| D27 | Template fields: Cover page — Header (large), Header (small), Info block (4 rows); Title — Type of document, Title, Subtitle; Author & supervision — Author, Line under the author, Supervisor label/name, Date label/date; Other — Place. Hidden for `No template`. | index.html:4042 | partly | dialogs/src/new_project.rs, project/src/templates.rs | unit tests in project/src/templates.rs; Linux: tests/projects.rs `new_project` fills only one cover field; the rest seen in screenshots. The app does not use it yet. |
| D28 | Fields are prefilled from the template's initial values, then from the values used last with that template; Title, Subtitle and Date are never remembered. | index.html:4048, index.html:4082 | partly | dialogs/src/new_project.rs, project/src/templates.rs | unit tests in project/src/templates.rs; Linux: tests/projects.rs `new_project` fills only one cover field; the rest seen in screenshots. The app does not use it yet. |
| D29 | Supervisor and Date have a checkbox: it follows the text (text → on, empty → off); ticked while empty writes a red `XXXXXXXXX` placeholder, unticked removes the line (field at 45 % opacity). | index.html:4077, index.html:4129 | partly | dialogs/src/new_project.rs, project/src/templates.rs | unit tests in project/src/templates.rs; Linux: tests/projects.rs `new_project` fills only one cover field; the rest seen in screenshots. The app does not use it yet. |
| D30 | Document language Deutsch/English; citation style IEEE, Numeric, Author–year, Alphabetic (only with template); both prefilled from the template. | index.html:4070 | partly | dialogs/src/new_project.rs, project/src/templates.rs | unit tests in project/src/templates.rs; Linux: tests/projects.rs `new_project` fills only one cover field; the rest seen in screenshots. The app does not use it yet. |
| D31 | Without template: `main.tex` with `\documentclass[11pt,a4paper]{article}` (plus ngerman babel for Deutsch), `.gitignore` with `build/`, `.cortex.json`. | index.html:4120 | partly | dialogs/src/new_project.rs, project/src/templates.rs | Linux: tests/projects.rs `new_project`, `new_empty_project_exists_already`; unit tests in project/src/templates.rs. The app does not use it yet. |
| D32 | While creating the button says `Creating…` and is disabled; afterwards the project opens and compiles. Errors: `Could not create project: …`. | index.html:4135 | partly | dialogs/src/new_project.rs | Linux: tests/projects.rs `new_project` (returns the new folder). `Creating…` and the error text not tested; opening and compiling is the app's. The app does not use it yet. |
| D33 | No templates found: hint names the folder `~/Cortex/Vorlagen`. | index.html:4103 | partly | dialogs/src/new_project.rs | code only, no test; names `~/RustyCortex/Vorlagen`. The app does not use it yet. |

### Templates

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D34 | Templates live in `~/Cortex/Vorlagen/<name>/template.json`; folders starting with `_` or `.` are not listed; order `Cortex`, `Faraz`, then by label. | index.html:3684 | done | project/src/templates.rs `load_templates` | unit tests in project/src/templates.rs. Folder is `~/RustyCortex/Vorlagen`; the user's own template keeps the second place through its label |
| D35 | A project = files of the base folder (`_basis`) plus the template's own files on top (only those in `overrides` if given); `template.json`, `original/`, `.svg` are not copied. | index.html:3705 | done | project/src/templates.rs `create_project` | `crates/project/tests/template.rs`: compiles with pdfLaTeX without errors |
| D36 | Values: template settings, then initial values, then user input. Placeholders are replaced only in `.tex/.bib`, all else is copied byte for byte. | index.html:3705 | done | project/src/templates.rs `render` | `crates/project/tests/template.rs`: same files as `render_template.py`; unit tests in project/src/templates.rs |
| D37 | `<<KEY>>` is replaced by the value, `<<KEY\|default>>` by the default when empty; a line whose placeholders without default (except `*_LABEL`) are all empty is removed. | index.html:3672 | done | project/src/templates.rs `render` | `crates/project/tests/template.rs`: same files as `render_template.py`; unit tests in project/src/templates.rs |
| D38 | Values without a backslash are made LaTeX-safe (`& % $ # _ { } ~ ^`), with a backslash inserted as written; INFO lines are joined with ` \\ `; LANG, CITESTYLE, FONTSIZE are inserted raw. | index.html:3666, index.html:3665 | done | project/src/templates.rs `render` | `crates/project/tests/template.rs`: same files as `render_template.py`; unit tests in project/src/templates.rs |
| D39 | `.gitignore` with `build/` is added if the template has none; `.cortex.json` stores main, template, language, date. | index.html:3720 | done | project/src/templates.rs `create_project` | unit tests in project/src/templates.rs |

### Import

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D40 | Dialog `Import project` with three cards: project folder (opened in place), Overleaf .zip, Overleaf project kept in sync (opens the clone dialog). | index.html:3797 | partly | dialogs/src/import.rs | Linux: tests/projects.rs `import_folder_and_zip`, screenshots compared. Drawn icons instead of emoji. The app does not use it yet. |
| D41 | Zip: choose file, then target folder; unpacked into `<zip name>` (`-2`, `-3` … if it exists) with Windows `tar.exe` (120 s); a single top-level folder is used directly. Toasts `Unpacking…`, `Could not unpack the .zip: …`. | index.html:3809 | partly | dialogs/src/import.rs, project/src/import.rs `unpack_zip` | Linux: tests/projects.rs `import_folder_and_zip` with a small zip; unit tests in project/src/import.rs. Unpacked in Rust instead of `tar.exe`. The app does not use it yet. |
| D42 | Review step: main document (list of all candidates), compiler (`Detected: … (reason)`), option to move old build files in the project root to the Recycle Bin (off), note on what is added. | index.html:3828 | partly | dialogs/src/import.rs, project/src/analyze.rs | Linux: tests/projects.rs `import_folder_and_zip`. Moving old build files to the Recycle Bin was not tried. The app does not use it yet. |
| D43 | `Import & open` writes main, engine, source and date to `.cortex.json`, adds `build/` to an existing `.gitignore`, opens and compiles; toast `Imported — compiling with <engine>`. | index.html:3840 | partly | dialogs/src/import.rs, project/src/import.rs `finish_import` | Linux: tests/projects.rs `import_folder_and_zip`. No `build/` line in `.gitignore`: the build folder is outside the project, the text says so. Compiling is the app's. The app does not use it yet. |
| D44 | No document found: `No LaTeX document (\documentclass … \begin{document}) found in <path>`, back to the import dialog. | index.html:3830 | partly | dialogs/src/import.rs, project/src/import.rs `no_document` | Linux: tests/projects.rs `import_folder_and_zip`. The app does not use it yet. |

### Dialog behaviour

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D45 | Two dialog layers: the second (questions, confirmations, dictionary) lies above the first. Backdrop 45 % dark with 6 px blur; width 560/780/940 px, max 90 % of the height, radius 20 px. | index.html:3932, index.html:523 | partly | dialogs/src/frame.rs | screenshots compared, dark and light. The backdrop is dark but not blurred. The app does not use it yet. |
| D46 | Opening: spring pop (0.26 s); closing: 0.2 s fade of a copy, the app is usable at once; none with reduced motion. | index.html:3925, index.html:652 | partly | dialogs/src/frame.rs | code only, the movement was not looked at. The app does not use it yet. |
| D47 | Click on the backdrop closes (first layer only if a project is open); Esc closes the first layer. In Settings both mean Cancel. | index.html:3938, index.html:3939, index.html:4321 | partly | dialogs/src/frame.rs | Linux: tests/ask.rs, tests/settings.rs, tests/projects.rs (Esc; backdrop only for the question). The app does not use it yet. |
| D48 | Esc with a second-layer dialog open: closes it only in input questions; other second-layer dialogs stay open (in the Home dialog host it closes). | index.html:4321, index.html:3941 | partly | dialogs/src/frame.rs | Linux: tests/settings.rs `dictionary`. Differs: Esc closes every upper dialog, in a confirmation it means Cancel. The app does not use it yet. |
| D49 | Text question: field focused and selected, Enter = OK, Esc = Cancel, empty = Cancel. | index.html:3941 | partly | dialogs/src/ask.rs `Ask` | Linux: tests/ask.rs `rename`. The app does not use it yet. |
| D50 | Confirmation: OK button has the focus (Enter confirms). | index.html:3950 | partly | dialogs/src/ask.rs `Confirm` | Linux: tests/ask.rs `confirm` clicks the button; Enter not tested. The app does not use it yet. |
| D51 | Toast: bottom centre, 2.4 s, one at a time (a new one replaces the old). | index.html:875, index.html:561 | missing | – | – |

### Settings dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D52 | Opened with Ctrl+, , the gear button or menus; 940 px wide with a vertical tab list: Appearance, Editor, Compiling, Overleaf, Updates, Projects; the last tab is remembered until the app closes. | index.html:4197, index.html:4180 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `pictures`, screenshots of all tabs compared. The shortcut and remembering the tab are the app's. The app does not use it yet. |
| D53 | Appearance changes apply live to all project tabs; `Cancel`, Esc and backdrop restore mode, styles, scheme and font size. Everything else is applied with `Save`. | index.html:4199, index.html:4267 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`. The app does not use it yet. |
| D54 | `Save` stores everything, resets the format state, rescans and recompiles the open project; other tabs refresh what depends on settings. | index.html:4268 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `save_takes_the_form`. Rescan and compile are the app's. The app does not use it yet. |
| D55 | Settings are kept in `~/Cortex/settings.json` (JSON, one object shared by all tabs). | index.html:888 | missing | – | – |
| D56 | Appearance · Mode `theme`: Dark, Light, Match Windows; default `dark`. With Match Windows the look follows the system live. | index.html:4203, uitheme.js:46 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`, screenshots. Following the system live is the app's. The app does not use it yet. |
| D57 | Appearance · Dark style `uiDark`: slate (default), jade, ember, rose, graphite, as cards with preview, name and description. | uitheme.js:4, index.html:4200 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`, screenshots. Following the system live is the app's. The app does not use it yet. |
| D58 | Appearance · Light style `uiLight`: stone (default), mist, linen, daylight. | uitheme.js:9 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`, screenshots. Following the system live is the app's. The app does not use it yet. |
| D59 | Clicking a dark style while the mode is Light switches the mode to Dark and the other way round; not with Match Windows. | index.html:4256 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`, screenshots. Following the system live is the app's. The app does not use it yet. |
| D60 | Style colours (background, panel, ink, accent, error, warning, ok, shadows …) are defined per style. | theme.css:68, theme.css:105 | missing | – | – |
| D61 | Appearance · Editor colour scheme `edScheme`: cortex (default), calm, github, dracula, monokai, solarized, nord, mono, each with dark and light colours; dracula, monokai, solarized (dark) and solarized (light) bring their own editor background. | uitheme.js:15, index.html:4207 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested. The app does not use it yet. |
| D62 | Appearance · Editor font size `edFont`: 11–20 px, step 0.5, default 13.5; line height 1.6. | index.html:4208 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested. The app does not use it yet. |
| D63 | Appearance: live preview of LaTeX source in the chosen scheme. | index.html:4210 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested. The app does not use it yet. |
| D64 | Editor · LaTeX autocomplete `ac`: default on. | index.html:4216 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row. The app does not use it yet. |
| D65 | Editor · Word suggestions while typing `words`: default on. | index.html:4217 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row. The app does not use it yet. |
| D66 | Editor · Autocorrect `autocorrect`: default on; also toggled by the language chip in the footer. | index.html:4218 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row. The app does not use it yet. |
| D67 | Editor · Capitalise German nouns `nouns`: default on. | index.html:4219 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row. The app does not use it yet. |
| D68 | Editor · Underline unknown words `spell`: default on. | index.html:4220 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row. The app does not use it yet. |
| D69 | Editor · Color bracket pairs `brackets`: default on. | index.html:4221 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row. The app does not use it yet. |
| D70 | Editor · Dictionary language `dictLang`: auto (from document, default), de, en. | index.html:4223 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row. The app does not use it yet. |
| D71 | Editor · `My dictionary… (N)` opens the dictionary dialog. | index.html:4224 | partly | dialogs/src/settings.rs, dictionary.rs | Linux: tests/settings.rs `pictures`. The app does not use it yet. |
| D72 | Editor · Indent width `tabSize`: 4 (default) or 2 spaces. | index.html:4225 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row. The app does not use it yet. |
| D73 | Compiling · Compile mode `mode`: fast (default) or latexmk. | index.html:4229 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested. The app does not use it yet. |
| D74 | Compiling · Default compiler `engine`: pdflatex (default), xelatex, lualatex. | index.html:4230 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `choices_in_lists`. Writing `.cortex.json` is the app's. The app does not use it yet. |
| D75 | Compiling · Compiler for the open project: `Same as default` (default) or one of the three; stored in `.cortex.json`, only shown with a project. | index.html:4231 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `choices_in_lists`. Writing `.cortex.json` is the app's. The app does not use it yet. |
| D76 | Compiling · Auto-compile delay `delay`: 200–3000 ms, step 100, default 400. | index.html:4232 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `save_takes_the_form`. The app does not use it yet. |
| D77 | Compiling · TeX bin folder `texbin`: default empty; placeholder `C:\texlive\2026\bin\windows`. | index.html:4233 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested. The app does not use it yet. |
| D78 | Compiling · Show build folder in file tree `showBuild`: default off. | index.html:4235 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `save_takes_the_form`. The app does not use it yet. |
| D79 | Overleaf · Git token: status text, `Enter token…`, `Remove`; stored encrypted with the Windows account. | index.html:4237 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `overleaf_updates_tools`: buttons report to the app; token store and sign-in are in rc-overleaf. The app does not use it yet. |
| D80 | Overleaf · Show Overleaf comments and changes in the editor `olShow`: default on. | index.html:4238, index.html:6008 | partly | dialogs/src/settings.rs | screenshot only. The app does not use it yet. |
| D81 | Overleaf · account: `Sign in…` / `Sign out` with status. | index.html:4240 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `overleaf_updates_tools`: buttons report to the app; token store and sign-in are in rc-overleaf. The app does not use it yet. |
| D82 | Projects · Default location for new projects `root`: default `~/Cortex/Projects`; empty input returns to the default. | index.html:4244 | partly | dialogs/src/settings.rs | screenshot only; default is `~/RustyCortex/Projects`. The app does not use it yet. |
| D83 | Projects · TeX installation: `Check installation` lists ✓/✗ with version for pdflatex, mylatexformat, biber, latexmk, synctex. It takes over the TeX bin folder at once, even without Save. | index.html:4263, index.html:4292 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `overleaf_updates_tools` (check runs and reports); not tried on Windows. The app does not use it yet. |
| D84 | Settings without a control: `auto` (on, top bar), `fastFiles` (on), `figW` (80), `splitSide` ({hidden:false, w:240}), `layouts`, `edTabs`, `pdfRefs`, `tabColors`, `tplValues`, `lastTpl`, `lastLoc`, `recent`, `last`, `claudeOpen`, `cpMode` (acceptEdits), `cpModel`, `cpEffort`, `olMode`, `tabs`, `activeTab`, `splitW`, `cfgVer`. | index.html:883, index.html:4469, index.html:3261 | missing | – | – |
| D85 | Missing settings get their default on start; invalid settings file is ignored. | index.html:6967 | missing | – | – |
| D86 | Old data is migrated once: `~/Galley` → `~/Cortex` including paths, old default delay 600 → 400 ms. | index.html:6962, index.html:6970 | missing | – | – |

### Updates tab

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D87 | Shows the current version, one button and a status text; not available in non-Windows/portable builds (reason shown, button disabled). | index.html:4152, index.html:4140 | partly | update/src/lib.rs, dialogs/src/settings.rs | Linux: update/src/lib.rs unit tests with a made-up server, no network; tests/settings.rs `overleaf_updates_tools`. Only own releases (`rusty-v…` with checksum) count, there are none yet; always the full installer. The app does not use it yet. |
| D88 | Button states: `Check for updates` / `Checking…` / `Check again` (`✓ Cortex is up to date.`) / `Download update` (`Version X is available (N MB).` or `(full installer)`) / `Downloading…` with percent and 4 px bar / `Restart & update` / `Try again` with red error text. | index.html:4146 | partly | update/src/lib.rs, dialogs/src/settings.rs | Linux: update/src/lib.rs unit tests with a made-up server, no network; tests/settings.rs `overleaf_updates_tools`. Only own releases (`rusty-v…` with checksum) count, there are none yet; always the full installer. The app does not use it yet. |
| D89 | Check runs 10 s after start by itself; download only on click; restart only on click. | electron/main.js:94, index.html:4152 | partly | update/src/lib.rs `quiet_check`, `install` | Linux: update/src/lib.rs unit tests with a made-up server, no network; the installer start through `install` was never run on Windows; the 10 s wait is the app's. The app does not use it yet. |
| D90 | Toasts when Settings are not open: `Cortex X is available — Settings → Updates` and `Cortex X is ready — restart in Settings → Updates`, once per window. | index.html:4168 | partly | update/src/lib.rs `poll` | Linux: update/src/lib.rs unit tests with a made-up server, no network; showing the toast is the app's. The app does not use it yet. |
| D91 | Before the restart the files of all project tabs are saved. | index.html:4162 | partly | dialogs/src/settings.rs `SettingsEvent::InstallUpdate` | only reported; saving all files is the app's and not built yet |

### My dictionary dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D92 | Add field (Enter or `Add`; several words separated by space, comma or semicolon), search field, words as chips with ✕ to remove, sorted; `No words yet.` when empty. Changes are saved immediately. | index.html:4278 | partly | dialogs/src/dictionary.rs | Linux: tests/settings.rs `dictionary`, screenshots compared; search and empty text not tested. The app does not use it yet. |
| D93 | Words are stored in lower case, one per line, in `~/Cortex/dictionary.txt`; never underlined or autocorrected and offered as suggestions. | index.html:2094, index.html:2095 | missing | – | – |
| D94 | `Done` closes and updates the counter in Settings. Also reachable from the general context menu. | index.html:4289 | partly | dialogs/src/dictionary.rs | Linux: tests/settings.rs `dictionary`, screenshots compared; search and empty text not tested. The app does not use it yet. |

### Start

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D95 | Start screen states for missing file access or missing desktop bridge (`gate`) exist only for the artifact version; not needed natively. | index.html:6926 | missing | – | – |
| D96 | On start: read settings, apply theme, load dictionary, check TeX, load the word list, reopen the last projects or show Home. | index.html:6959 | missing | – | – |
| D97 | Main window default 1440 × 900, minimum 960 × 600 requested by the page (the Windows size logic is in the main process). | index.html:6946 | missing | – | – |
