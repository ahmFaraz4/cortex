# Function inventory: Cortex 2.0.3 → rustyCortex

Built by `tools/parity.py` from `parity/*.md` (edit those). One row per function of the Electron app at commit `268d035`.
**done** = works like the old app and was checked as stated in the last column; **partly** = works with the differences named in the row;
**missing** = not there (and not shown as a dead button); **n/a** = has no meaning in the native app (reason in the row).
“(better than old)” marks places where a data-loss bug of the old app was not copied on purpose.

| Area | done | partly | missing | n/a | rows |
|---|---:|---:|---:|---:|---:|
| Shell, window frame, project tabs, home screen | 107 | 27 | 0 | 1 | 135 |
| Editor | 137 | 15 | 0 | 0 | 152 |
| Language: dictionary, spelling, autocorrect, suggestions, index, previews, grammar | 87 | 21 | 0 | 0 | 108 |
| Files, buffers, saving, file tree | 81 | 11 | 0 | 0 | 92 |
| Compile, log and issues | 48 | 11 | 0 | 0 | 59 |
| PDF viewer, SyncTeX, reference PDFs, PDF window | 46 | 16 | 0 | 0 | 62 |
| Projects, templates, import, dialogs, settings, updates UI | 49 | 45 | 0 | 3 | 97 |
| Layout, panes, tabs, top bar, shortcuts, context menus | 93 | 8 | 0 | 3 | 104 |
| Claude Code panel (terminal tabs and chat) | 62 | 28 | 0 | 0 | 90 |
| Overleaf synchronisation (Git bridge) | 46 | 16 | 0 | 0 | 62 |
| Overleaf review: comments and tracked changes | 62 | 19 | 0 | 0 | 81 |
| System: files, processes, window state, install, updates | 27 | 16 | 3 | 0 | 46 |
| **All** | **845** | **233** | **3** | **7** | **1088** |

## Shell, window frame, project tabs, home screen

One window holds Home plus one editor per open project. In the old app the shell (`shell.html`) stacks one iframe per project; every project keeps its complete state (undo, scroll, terminals, running compile) while hidden. In Rust: one state object per project tab, never torn down on tab switch.


### Window frame and hidden title bar

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S01 | The window has no OS title bar (`frame:false`); minimum size 960×600, background `#111315`, app icon in the taskbar. | electron/main.js:70 | done | app/src/main.rs | e2e window; pictures from the Windows runner (icon in the taskbar: written after the old code, not tried) |
| S02 | There is no menu bar; Alt shows none and no default menu accelerators exist. | electron/main.js:82, 124 | done | app/src/main.rs | e2e window; pictures from the Windows runner (icon in the taskbar: written after the old code, not tried) |
| S03 | Own title bar: 32 px high, over the full width, 12 px text, app icon 16 px + title on the left, three 46×32 px buttons right (minimize, maximize, close); hidden above the top edge until needed. | shell.html:37, 52 | done | app/src/titlebar.rs | unit test `slides_like_the_old_bar` (cases of shell.test.js), e2e window |
| S04 | Title bar slides in within 220 ms (`cubic-bezier(.2,.8,.2,1)`) and gets a shadow `0 6px 18px rgba(0,0,0,.35)`; it covers the project toolbar, nothing is pushed down. | shell.html:37 | done | app/src/titlebar.rs | unit test `slides_like_the_old_bar` (cases of shell.test.js), e2e window |
| S05 | Maximized / full-screen window: the mouse entering the top 5 px strip shows the bar at once. | shell.html:36, 285 | done | app/src/titlebar.rs | unit test `slides_like_the_old_bar` (cases of shell.test.js), e2e window |
| S06 | Not maximized: the cursor position is polled every 150 ms while the window has focus; cursor inside the window with y < 8 px shows the bar (Windows keeps those pixels for resizing, so no mouse events arrive there). | shell.html:277; tests/shell.test.js:23 | done | app/src/titlebar.rs | unit test `slides_like_the_old_bar` (cases of shell.test.js), e2e window |
| S07 | Mouse leaving the content over the top edge triggers the same check immediately (without waiting for the poll, also without focus). | shell.html:284; tests/shell.test.js:36 | done | app/src/titlebar.rs | unit test `slides_like_the_old_bar` (cases of shell.test.js), e2e window |
| S08 | Resizing the window from the top edge keeps working while the bar is hidden or shown. | shell.html:275 | done | app/src/titlebar.rs `edge` | unit test `edges`; real resizing written after the old code, not tried |
| S09 | While shown, the cursor is polled every 150 ms: outside the window or y > 40 px starts the hide timer, coming back cancels it. | shell.html:270 | done | app/src/titlebar.rs | unit test `slides_like_the_old_bar` (cases of shell.test.js), e2e window |
| S10 | Hide delay 600 ms after the mouse left the bar; it stays as long as the mouse is on it. | shell.html:268; tests/shell.test.js:27 | done | app/src/titlebar.rs | unit test `slides_like_the_old_bar` (cases of shell.test.js), e2e window |
| S11 | Window losing focus hides the bar after the same 600 ms; a window without focus never shows it by polling. | shell.html:283, 287; tests/shell.test.js:33 | done | app/src/titlebar.rs | unit test `slides_like_the_old_bar` (cases of shell.test.js), e2e window |
| S12 | Bar text is the current window title at the moment it slides in ("Cortex" when empty). | shell.html:274 | done | app/src/titlebar.rs | unit test `slides_like_the_old_bar` (cases of shell.test.js), e2e window |
| S13 | The bar is the window drag region: dragging moves the window (Aero snap works), double click maximizes/restores, right click gives the Windows system menu. | shell.html:37, 269 | partly | app/src/titlebar.rs | written with the window commands of winit; dragging, double click and system menu not tried on Windows |
| S14 | Minimize button: hides the bar at once, then minimizes. | shell.html:288 | partly | app/src/titlebar.rs | written with the window commands of winit; dragging, double click and system menu not tried on Windows |
| S15 | Maximize button toggles maximize / restore (same square icon in both states). | shell.html:289; electron/main.js:210 | partly | app/src/titlebar.rs | written with the window commands of winit; dragging, double click and system menu not tried on Windows |
| S16 | Close button closes the window through the normal close check (unsynced Overleaf projects ask first). | shell.html:290 | done | app/src/app.rs `ask_close` | e2e window (close button), overleaf (question, on closing the tab). Different: Alt+F4, the installer and Windows close without the question; everything is saved on the disk |
| S17 | Hover: buttons get the hover colour; the close button turns `#c42b1c` with white icon. | shell.html:43 | partly | app/src/titlebar.rs | written after the old code, not tried |
| S18 | Reduced motion: no slide transition. | shell.html:46 | partly | app/src/titlebar.rs | written after the old code, not tried |
| S19 | Window title is "<project> — Cortex" for the active project and "Cortex" on Home; follows tab switches, renames and the focused side in split view. | shell.html:178, 185, 252, 321 | done | app/src/app.rs | e2e strip |

### Tab strip

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S20 | The project tabs are drawn inside the visible view's top toolbar (46 px high), not in a separate bar; on Home the same strip sits alone in the Home toolbar. | shell.html:83; home.html:131 | done | app/src/strip.rs, topbar.rs | e2e strip, split; pictures beside the old app |
| S21 | Strip order: Home button (house icon 18 px), 1×18 px separator, project tabs, "+" button. | shell.html:81 | done | app/src/strip.rs, topbar.rs | e2e strip, split; pictures beside the old app |
| S22 | Home button is highlighted (accent on selection colour) while Home is shown; tooltip "Home (Ctrl+Shift+H)". | shell.html:81 | done | app/src/strip.rs, topbar.rs | e2e strip, split; pictures beside the old app |
| S23 | A tab shows a 7 px status dot, the folder name (max. tab width 220 px, 140 px when the window is ≤ 900 px wide, ellipsis) and a ✕ button (45 % opacity, full on hover or on the active tab). | index.html:37, 45, 91; home.html:19 | done | app/src/strip.rs, topbar.rs | e2e strip, split; pictures beside the old app |
| S24 | Tooltip of a tab: full project path, plus " — Ctrl+click another tab, then right-click → Side by side" when there is more than one tab. ✕ tooltip "Close (Ctrl+W)". | shell.html:81 | partly | app/src/strip.rs | written after the old code, not tried |
| S25 | Status dot colour follows the project's status pill live, also for background tabs: grey idle, accent pulsing (1 s) while running, green ok, red error, amber warning. | shell.html:20, 321; index.html:43, 4742 | done | app/src/strip.rs, g.rs `dot` | colours seen in e2e pictures (synctex, overleaf) |
| S26 | Active tab: raised background, bold 600, shadow with 1 px ring; hover lifts the tab by 1 px. On Home no project tab is shown as active. | index.html:38; shell.html:81 | done | app/src/strip.rs, topbar.rs | e2e strip, split; pictures beside the old app |
| S27 | A newly opened tab plays the pop-in animation (0.3 s spring) exactly once. | shell.html:89; index.html:36 | partly | app/src/strip.rs | written after the old code, not tried |
| S28 | "+" button: tooltip "Home: open or create a project (Ctrl+T)"; click goes to Home; the icon rotates 90° on hover (0.35 s). | shell.html:82, 96; home.html:30 | partly | app/src/strip.rs | written after the old code, not tried |
| S29 | Too many tabs: the strip scrolls horizontally without a visible scrollbar and shrinks before the toolbar buttons do. | index.html:33 | done | app/src/strip.rs | e2e more (1000 px); better than old: the active tab is scrolled into view |
| S30 | Click on a tab activates it. | shell.html:102 | done | app/src/strip.rs, app.rs | e2e strip |
| S31 | Middle click on a tab closes it. | shell.html:104 | done | app/src/strip.rs, app.rs | e2e strip |
| S32 | Ctrl+click toggles a tab in the selection (accent border + 10 % accent fill, visible from two selected tabs on); an empty selection falls back to the active tab. The active tab does not change. | shell.html:99 | done | app/src/app.rs `tab_menu`, strip.rs | e2e split |
| S33 | Shift+click selects the range from the active tab to the clicked one. | shell.html:100 | done | app/src/app.rs | e2e more |
| S34 | Click on a tab that is part of the split only moves the focus to that side; the split stays. | shell.html:101 | done | app/src/app.rs `tab_menu`, strip.rs | e2e split |
| S35 | Drag a tab onto another tab: it is inserted before that tab; the target shows a 3 px accent bar on its left edge while hovering; the new order is saved. | shell.html:106 | done | app/src/strip.rs, app.rs | e2e strip |
| S36 | While a project toolbar is shown the project button of the toolbar is hidden (the tabs replace it). | index.html:35 | done | app/src/strip.rs, topbar.rs | e2e strip, split; pictures beside the old app |
| S37 | Every change of tabs / order / active tab is written to settings as `tabs` and `activeTab`; they are not reopened at start (the app always starts on Home). | shell.html:73, 352 | done | app/src/strip.rs, app.rs | e2e strip |

### Tab context menu (native menu)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S38 | Right click on a tab that is not selected selects only that tab; with Ctrl held it is added to the selection. Right click on the empty strip gives the short menu (Home, New project…). | shell.html:115 | done | app/src/app.rs `tab_menu`, strip.rs | e2e split |
| S39 | Two or more selected: "Show side by side: A  \|  B" (first two selected in strip order). | shell.html:117 | done | app/src/app.rs `tab_menu`, strip.rs | e2e split |
| S40 | Split active: "Back to single view". | shell.html:118 | done | app/src/app.rs `tab_menu`, strip.rs | e2e split |
| S41 | One selected, no split, at least two tabs: submenu "Side by side with…" listing all other tabs; the clicked tab goes left. | shell.html:119 | done | app/src/app.rs `tab_menu`, strip.rs | e2e split |
| S42 | Always: "Home" and "New project…" (opens the New project dialog above the current view). | shell.html:122 | done | app/src/app.rs `tab_menu`, strip.rs | e2e split |
| S43 | On a tab: "Close tab" and, with more than one tab, "Close other tabs" (each runs the normal close check). | shell.html:123 | done | app/src/app.rs | e2e keys, strip |

### Opening, switching, closing

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S44 | Start: always Home, no project opens by itself; Home has the keyboard focus in the search field. | shell.html:352; home.html:539 | done | app/src/app.rs `open_project` | e2e app, strip |
| S45 | Opening a project already open in a tab (path compared case-insensitively, `\` = `/`) switches to that tab; a double click never opens it twice. | shell.html:66, 190 | done | app/src/app.rs `open_project` | e2e app, strip |
| S46 | Opening a path that does not exist shows Home with the "Project folder not found" dialog. | shell.html:191, 197 | done | app/src/app.rs, home.rs | e2e home |
| S47 | Opening a folder without a main .tex file closes the new tab again and shows the toast "No LaTeX document (\documentclass) found in that folder" on Home. | index.html:3890 | done | app/src/app.rs, project/src/home.rs | unit tests of rc-project; the tab is only made when the project could be read |
| S48 | A project tab always holds a project: without one the tab closes itself and the dialogs live on Home / above the current view. | shell.html:159; index.html:7011 | done | app/src/app.rs, project/src/home.rs | unit tests of rc-project; the tab is only made when the project could be read |
| S49 | Switching tabs fades the new view in (220 ms opacity), then puts the keyboard focus into its editor after 30 ms. Not in split view (no transition). | shell.html:22, 177 | done | app/src/app.rs `activate`, `ui` | e2e strip (switching, focus); the fade itself not looked at in motion |
| S50 | Activating a tab closes an open overlay dialog (Settings previews are put back = Cancel). | shell.html:175, 222 | done | app/src/app.rs `cancel_dialogs` | e2e settings |
| S51 | Close tab: saves all unsaved files, stores the open editor tabs, closes the project's separate PDF window, ends its terminals and Claude process. | shell.html:234; index.html:4851 | done | app/src/proj.rs `leave`, app.rs `drop_tab` | e2e strip, save, pdf |
| S52 | Closing an Overleaf project with unsynced changes first activates the tab and asks (see 90-overleaf-sync, closing). | shell.html:233 | done | app/src/ol.rs, app.rs `asking` | e2e overleaf |
| S53 | After closing the active tab the next tab at the same position (or the last one) becomes active; closing the last tab shows Home. | shell.html:238 | done | app/src/proj.rs `leave`, app.rs `drop_tab` | e2e strip, save, pdf |
| S54 | Closing a tab while Home is shown keeps Home. | shell.html:238 | done | app/src/app.rs | e2e keys |
| S55 | Closing one side of the split ends the split. | shell.html:235 | done | app/src/app.rs `drop_tab` | e2e more |
| S56 | Closing the window: every project with unsynced Overleaf changes is activated in turn (120 ms pause) and asks; "Cancel" in any of them keeps the window open. | shell.html:336 | done | app/src/ol.rs, app.rs `asking` | e2e overleaf (tab); several projects one after the other: written after the old code, not tried. Only reachable when Overleaf is switched on in the build |

### Keyboard (shell level, from anywhere)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S57 | Ctrl+T, Ctrl+H and Ctrl+Shift+H: Home (on Home itself Ctrl+T / Ctrl+Shift+H refresh the list; plain Ctrl+H is only handled in a project). | shell.html:310; index.html:4325; home.html:527 | done | app/src/app.rs `shortcut` | e2e strip |
| S58 | Ctrl+W: close the active project tab; does nothing on Home. | shell.html:311 | done | app/src/app.rs `shortcut` | e2e strip |
| S59 | Ctrl+1 … Ctrl+8: project tab n; Ctrl+9: last project tab. | shell.html:309 | done | app/src/app.rs `shortcut` | e2e strip |
| S60 | A shell shortcut while an overlay dialog is open cancels the dialog first; Ctrl+W then only closes the dialog. | shell.html:302 | done | app/src/app.rs `shortcut` | e2e settings |
| S61 | F12 toggles the developer tools (Electron only; a native build needs no equivalent, or a diagnostics view). | index.html:4319; home.html:534 | n/a | – | no browser inside, so no developer tools |
| S62 | Ctrl+Tab on Home does nothing (it is the overview of inner tabs inside a project). | home.html:526 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |

### Ctrl+Shift+Tab project switcher (like Alt+Tab)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S63 | Ctrl+Shift+Tab opens a centred list over a dimmed (28 % black) and 2 px blurred window; it stays while Ctrl is held. | shell.html:14, 303 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |
| S64 | Order: current view first, then most recently used projects and Home, then never used tabs in strip order; the first press marks the second entry. | shell.html:306 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |
| S65 | Every further Tab press moves one entry on and wraps around; key auto-repeat is ignored. | shell.html:304, 307 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |
| S66 | Releasing Ctrl opens the marked entry. | shell.html:318, 332 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |
| S67 | Entries: 8 px status dot, name 13.5 px, small path line; Home reads "Home" / "Recent projects, new project, Overleaf". Marked entry: selection colour, 1 px accent ring, moved right by 3 px. | shell.html:19, 259 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |
| S68 | Hint under the box: "Shift+Tab: next · release Ctrl to open". | shell.html:259 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |
| S69 | Box: min 340 px, max 560 px / 90 % of the window, radius 16 px; fade 0.14 s + pop-in 0.2 s only when it opens, not on each step. | shell.html:16, 258 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |
| S70 | Mouse: moving over an entry marks it, click opens it, click outside cancels. | shell.html:293 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |
| S71 | Window losing focus cancels the switcher without switching. | shell.html:333 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |
| S72 | With no project open nothing appears. | shell.html:305 | done | app/src/switcher.rs, app.rs | e2e strip, unit test; blur behind the list is left out, only dimmed |

### Side by side (split view)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S73 | Two projects share the window: one toolbar over the full width, one file panel on the left, then the left project's half and the right project's half. Toolbar and file panel are always those of the project you work in. | shell.html:136; tests/e2e-split.js:25 | done | app/src/app.rs `split_ui` | e2e split |
| S74 | Clicking, focusing or typing into a half makes it the active one: toolbar, file panel, window title and active tab change at once, without moving either editor. | shell.html:252; index.html:4864 | done | app/src/app.rs `split_ui` | e2e split |
| S75 | Starting a split makes the left project active and leaves Home. | shell.html:243 | done | app/src/app.rs `split_ui` | e2e split |
| S76 | Divider between the halves: 1 px line, 9 px grab zone, 3 px accent line on hover / drag; draggable from 25 % to 80 % of the space right of the file panel, each half at least 240 px; the value (`splitW`, default 50 %) is saved. | shell.html:26, 140, 248 | done | app/src/app.rs `split_ui` | e2e split |
| S77 | File panel in split view: common width `splitSide.w` (default 240 px, at least 170, at most 35 % of the window) and common hidden state; Ctrl+B folds it for both projects. | shell.html:139, 327; index.html:4615 | done | app/src/app.rs `split_ui` | e2e split |
| S78 | The active half has a 2 px outline in 40 % accent colour (left, right and bottom; no mouse events). | shell.html:32, 154 | done | app/src/app.rs `split_ui` | picture split/split.png |
| S79 | Hovers, autocomplete, the Overleaf card and toasts may reach into the other half (drawn above it, clipped 24/16/24/32 px around the popup). | index.html:4622; shell.html:151 | done | app/src/app.rs `split_ui` | picture split/split.png |
| S80 | A dialog opened by either project covers the whole window and brings that project to the front; after closing the split looks as before. | index.html:4623; shell.html:151, 329; tests/e2e-split.js:33 | done | app/src/app.rs | written after the old code, not tried except leaving the view (e2e split) |
| S81 | In split view the PDF is shown as an editor tab (docked), and the project-specific layout is stored separately (key "<dir>\|split"). | index.html:4467, 4847 | done | app/src/app.rs `split_ui` | e2e split |
| S82 | Leaving the split (menu, closing one side, activating a third tab) restores both projects' normal layout; the PDF is refitted after 300 ms. | shell.html:174, 242; index.html:4848 | done | app/src/app.rs | written after the old code, not tried except leaving the view (e2e split) |
| S83 | Activating a tab outside the pair (click, Ctrl+n, switcher) ends the split. | shell.html:174 | done | app/src/app.rs | written after the old code, not tried except leaving the view (e2e split) |
| S84 | Home hides the split; opening one of the two projects again shows it again. | shell.html:127, 134 | done | app/src/app.rs | written after the old code, not tried except leaving the view (e2e split) |
| S85 | Window resize recalculates both halves live. | shell.html:157 | done | app/src/app.rs | written after the old code, not tried except leaving the view (e2e split) |
| S86 | The toast of a project is centred over its own half. | index.html:154 | partly | app/src/app.rs | the toast is centred in the whole window |

### Dialogs above any view

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S87 | New project, Templates, Get from Overleaf and Settings open as an overlay above whatever is shown (Home or a project), without opening a tab. | shell.html:212; home.html:482 | done | app/src/settings_ui.rs, dialogs/src | e2e home, settings |
| S88 | Closing the dialog returns the focus to Home's search field or to the editor; on Home the project list is refreshed. The view behind stays visible during the 240 ms exit animation. | shell.html:224 | done | app/src/settings_ui.rs, dialogs/src | e2e home, settings |
| S89 | Opening / creating a project inside such a dialog opens it as a real tab. | index.html:3879 | done | app/src/settings_ui.rs, dialogs/src | e2e home, settings |
| S90 | Saving Settings applies theme, language chip, spelling and scan results to all open projects at once. | shell.html:323; index.html:4856 | done | app/src/app.rs, settings_ui.rs | e2e settings; "Match Windows" live: written after the old code, not tried |
| S91 | A theme change applies to shell, Home, every project, terminals and PDF windows; "Match Windows" follows the system switch live. | shell.html:313, 351 | done | app/src/app.rs, settings_ui.rs | e2e settings; "Match Windows" live: written after the old code, not tried |

### Home: frame

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S92 | Two columns: left 260 px column (brand, actions, setup), right the project list; top toolbar 46 px with the tab strip. | home.html:14, 33 | done | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, dark and light, compared with the old app. e2e home |
| S93 | Brand: 38 px logo, "Cortex", small line "LaTeX with live PDF · v<version>". | home.html:134, 551 | done | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, dark and light, compared with the old app. e2e home |
| S94 | "New project / From a template" (primary, accent colour) opens the New project dialog. | home.html:136, 482 | done | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter`. e2e home |
| S95 | "Open folder / Any folder with a .tex file" opens the native folder dialog, starting in the last used location (`lastLoc`, else the projects root), and opens the folder. | home.html:137, 488 | partly | dialogs/src/home.rs, sys.rs | Linux: tests/home.rs `open_search_filter` reports the click. the Windows folder dialog was not tried |
| S96 | "Get from Overleaf / Paste a project link" opens the Overleaf clone dialog. | home.html:138, 484 | done | app/src/settings_ui.rs, review-ui/src/dialogs.rs | e2e clone, with a local stand-in |
| S97 | Setup list at the bottom: Templates, Settings, TeX state, update state. "Templates" opens the New project dialog. | home.html:140, 483; index.html:4858 | partly | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter`. the entries were not clicked in the app |
| S98 | TeX check at start: runs `pdflatex --version` (with the configured TeX bin folder first in PATH, 15 s limit). Shows "Checking TeX…" with pulsing dot, then "TeX Live <year>" / "TeX Live found" / "MiKTeX found" (green dot) or "TeX not found" (red dot, tooltip with advice). Click opens Settings. | home.html:494 | partly | dialogs/src/home.rs | screenshot with a found TeX Live; other states and Windows not tried |
| S99 | Update row (hidden when updates are not supported): "Up to date", "Checking for updates…", "Update <v> available" (amber), "Downloading update n%", "Update ready, restart to install" (amber), "Update check failed" (red, tooltip = error); follows live; click opens Settings. | home.html:511 | partly | dialogs/src/home.rs, update/src/lib.rs | code only, the row was not looked at in all states |
| S100 | Buttons press with scale .98; hover backgrounds; `prefers-reduced-motion` turns all transitions off. | home.html:42, 126 | partly | dialogs/src/home.rs | end states in screenshots; the movement was not looked at |

### Home: project list

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S101 | Heading "Recent projects"; list newest first, at most 30 entries, each with a drawn page thumbnail (40×48 px), name (bold), path in mono font with `~` for the home folder. | home.html:253, 276, 304 | done | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, compared with the old app. e2e home |
| S102 | Right side of a row: badge "Overleaf" (green, sync icon) or "Local" (grey) or "Folder not found" (amber, row at 60 % opacity), below it the last opened time. | home.html:269 | done | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, compared with the old app. e2e home |
| S103 | Time format: "Today, 14:05", "Yesterday, 14:05", within 7 days "Mon, 3 Dec", older "3 Dec", other years with year (en-GB, 24 h). | home.html:240 | done | dialogs/src/home.rs | Linux: unit test `dates` in home.rs. e2e home |
| S104 | Overleaf link is recognised from `.git/cortex-sync.json` → `projectId`. | home.html:225 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `save_pdf`, `open_search_filter` |
| S105 | Hover or keyboard focus on a row: the meta text fades out to the left (10 px) and the icon buttons slide in one after another (35 ms apart, 25 ms on the way out). | home.html:80, 86 | partly | dialogs/src/home.rs | end states in screenshots; the movement was not looked at |
| S106 | The label of the icon under the mouse (or focused) appears above the icons inside the row (no floating tooltip); it vanishes when the row is left. | home.html:328 | done | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, compared with the old app. e2e home |
| S107 | Click or Enter / Space on a row opens the project; Tab moves through rows and their buttons. | home.html:314, 323 | partly | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter` with the mouse; keyboard not tested |
| S108 | Icon "Download PDF": native save dialog (starts in Downloads, name "<project>.pdf" with invalid characters replaced by `_`), copies the built PDF, toast "PDF saved: <name>". | home.html:289 | partly | dialogs/src/home.rs, sys.rs | Linux: tests/home.rs `save_pdf` with a stand-in for the Windows dialog |
| S109 | No built PDF: icon at 30 % opacity, label "No PDF built yet"; click shows that text as toast. | home.html:274, 318 | partly | dialogs/src/home.rs | code only, no test |
| S110 | Built PDF lookup: main file from `.cortex.json` / `.galley.json`, else guessed; `<main dir>/build/<main>.pdf`; else the only PDF in `build/`. | home.html:206 | partly | project/src/home.rs `info` | unit tests in project/src/home.rs, only with a PDF of the old app in `build/`; the build folder is now outside the project |
| S111 | Main file guess: first 40 .tex files in the folder having `\documentclass` and `\begin{document}`; +25 points for usual names (main, thesis, bericht, report, paper, arbeit, …), +3 per `\input`/`\include{`; highest wins. | home.html:195 | done | project/src/analyze.rs `find_main` | unit tests in project/src/analyze.rs. Uses the finer rules of D12–D14, like opening does |
| S112 | Icon "Open local folder" opens the folder in Explorer. | home.html:293 | partly | dialogs/src/home.rs | code only, no test |
| S113 | Icon "Open Overleaf project" opens `https://www.overleaf.com/project/<id>` in the browser; disabled look and label "Not linked to Overleaf" otherwise. | home.html:274, 294 | partly | dialogs/src/home.rs, sys.rs | Linux: tests/home.rs `save_pdf` with a stand-in for the Windows dialog |
| S114 | Icon "Copy project" opens the copy dialog. | home.html:295 | done | dialogs/src/home.rs | e2e home |
| S115 | Icon "Archive (remove from list)" (red on hover) moves the project to the archive, toast "… archived. Its files stay on disk." | home.html:296 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `archive_and_back`; unit tests in project/src/home.rs |
| S116 | Row with a missing folder: click opens the relocate dialog; icons "Locate moved or renamed folder" and "Remove from list". | home.html:272, 319 | partly | dialogs/src/home.rs | Linux: tests/home.rs `missing_folder` (click on the row); the icons are code only, no test. e2e home (click on the row) |
| S117 | Filter chips All / Overleaf / Local; exactly one pressed. | home.html:153, 338 | done | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter` |
| S118 | Search field (Ctrl+F focuses and selects it) filters live by name or path, case-insensitive; combines with the chips. Focused automatically when Home appears unless a dialog is open. | home.html:255, 339, 531, 539 | done | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter`. e2e home |
| S119 | Empty states: "No projects match.", "Nothing archived.", "No recent projects yet. Create a new project or open a folder." | home.html:265 | partly | dialogs/src/home.rs | code only, no test |
| S120 | "Show archived" / "Back to recent projects" switches the list; heading "Archived projects"; rows show "Archived · <date>" and only "Restore to recent list". | home.html:262, 270, 340 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `archive_and_back`; unit tests in project/src/home.rs |
| S121 | Click on an archived row does not open it: toast "Restore the project to open it again." | home.html:320 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `archive_and_back`; unit tests in project/src/home.rs |
| S122 | Restore puts the project back at its old time position; a project that is opened again leaves the archive by itself. | home.html:302, 234 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `archive_and_back`; unit tests in project/src/home.rs |
| S123 | Project facts are cached and re-read every time Home is shown or a dialog closes. | home.html:194, 538 | done | dialogs/src/home.rs `shown` | code only. e2e home (a copy and a restored folder appear at once) |
| S124 | Shortcuts on Home: Ctrl+Shift+N new project, Ctrl+O open folder, Ctrl+, Settings, Ctrl+F search, plus the shell shortcuts. | home.html:522 | done | app/src/app.rs `shortcut`, home.rs | e2e home (Ctrl+Shift+N, Ctrl+O); Ctrl+F written after the old code, not tried |
| S125 | Toast: dark pill at the bottom centre, 2.8 s, a new one replaces the old. | home.html:191 | done | ui/src (toast) | e2e home |

### Home: copy project dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S126 | Name field preset to "<name> copy" (or "copy 2", "copy 3", … if taken), selected; hint "Created in <parent>. Overleaf link and build files are not copied." | home.html:351 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `copy`; unit tests in project/src/home.rs. e2e home |
| S127 | Enter copies, Escape / Cancel / click on the backdrop closes (not while copying). | home.html:361, 382 | done | dialogs/src/home.rs, frame.rs | Linux: tests/home.rs `copy` (Enter, Cancel). e2e home (Enter); a click on the backdrop was not tried |
| S128 | Invalid characters `\/:*?"<>\|` and trailing dots/spaces are removed; empty name → "Please enter a name."; existing target → "… already exists there. Choose another name." | home.html:367 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `copy`; unit tests in project/src/home.rs. e2e home |
| S129 | Copies every file except `.git` and `build` folders at any depth; button shows "Copying… n" with the file count; all controls locked. | home.html:344, 371 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `copy`; unit tests in project/src/home.rs |
| S130 | Success: copy is added at the top of the recent list, toast "Copied to … (n files)"; the copy is not opened. Failure: error text in the dialog, controls usable again. | home.html:375 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `copy`; unit tests in project/src/home.rs. e2e home |

### Home: moved or renamed folder

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S131 | Dialog "Project folder not found" with old path; buttons "Remove from list" (left), "Cancel", "Choose folder…" (focused). Escape and backdrop cancel. | home.html:432 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `missing_folder`; unit tests in project/src/home.rs. e2e home |
| S132 | Suggests up to 6 neighbouring folders that hold a LaTeX document and are not in the lists yet (max. 60 checked), similar names first; one click takes it. | home.html:402, 471 | done | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `missing_folder`; unit tests in project/src/home.rs. e2e home (a suggestion is taken) |
| S133 | "Choose folder…" starts at the nearest still existing parent folder. A folder without `\documentclass` (or `.cortex.json`) is refused with a message in the dialog. | home.html:392, 446 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `missing_folder`; unit tests in project/src/home.rs |
| S134 | Taking the new place moves everything stored under the old path: recent entry, archive + date, open tabs, last project, PDF reference tabs (paths inside the folder too) and layouts (normal and split). Then the project opens (unless archived). | home.html:417, 449 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `missing_folder`; unit tests in project/src/home.rs. e2e home opens the new place; tabs and layouts only in unit tests |
| S135 | The folder exists again meanwhile: no dialog, the project just opens. Several missing folders are asked one after another. | home.html:390, 436 | partly | dialogs/src/home.rs `relocate` | code only; several missing folders in a row were not tried |

## Editor

Status values: `missing`, `partial`, `done`. Token colours come from `uitheme.js` (EDITOR), sizes are CSS px. "Level" = indent width (4 or 2 spaces, setting `tabSize`). "Row" = one visual row of a wrapped line. Rows marked "(browser)" are behaviour the old app got for free from the Chromium text area and that no line of Cortex code implements.

### Layout and look

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E01 | Text font: JetBrains Mono (fallback Consolas), size setting `edFont` 11–20 px in 0.5 steps, default 13.5; line height 1.6 × size; ligatures off; background = panel colour, or the scheme's own `edbg` (Dracula, Monokai, Solarized) | index.html:206 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: shots, picture compared with the old app |
| E02 | Text padding: 12 px top, 60 px left (gutter), 20 px right, 40 % of the window height empty space below the last line | index.html:207 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: shots, picture compared with the old app |
| E03 | Always soft-wraps at the pane width; breaks at spaces, and anywhere inside a word that does not fit; there is no horizontal scrolling and no wrap switch | index.html:207 | done | editor/src/wrap.rs | `like_chromium`: 1,500 breaks measured in the old app, 24 differ (2 %, very narrow widths) |
| E04 | Wrapped rows hang at the indentation of the line's first row (leading whitespace in characters, tab = to next level, capped at 40) | index.html:212, 1176 | done | editor/src/wrap.rs | `like_chromium`: 1,500 breaks measured in the old app, 24 differ (2 %, very narrow widths) |
| E05 | Line numbers: right-aligned in a 42 px column left of the text, 0.88 em, muted colour at 50 % opacity; one number per logical line, at its first row only | index.html:213 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: shots, picture compared with the old app |
| E06 | Current line: background accent 7 % over the full width including the gutter and all wrapped rows; its number in accent colour at full opacity. "Current" is the line of the selection start, not of the caret end | index.html:214, 1279 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: shots, picture compared with the old app |
| E07 | Line with a compile error: background error colour 11 % over full width, number bold in the error colour; wins over the current-line look | index.html:217, 1034 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: shots, picture compared with the old app |
| E08 | Line with a compile warning or bad box: only the number in the warning colour, no background | index.html:219, 3388 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: shots, picture compared with the old app |
| E09 | Error/warning marks are tied to the line number of the last compile; they do not move along when lines are inserted, until the next compile | index.html:1132, 3387 | done | editor/src/view.rs (`Issues`) | by construction: the marks are a map of line numbers which only the app replaces; not tested separately |
| E10 | Indentation guides: 1 px vertical lines (muted 24 %) at column 0 and every level up to the line's indentation, running through all wrapped rows | index.html:221, 1179 | done | editor/src/model.rs `guide` | `tests/ui.rs`: spelling_and_folded, picture compared with the old app |
| E11 | Guides on blank lines take the smaller level of the nearest non-blank line above and below, so guides are not interrupted | index.html:1179 | done | editor/src/model.rs `guide` | `tests/ui.rs`: spelling_and_folded, picture compared with the old app |
| E12 | Empty line keeps full line height (min 1.6 em) | index.html:212 | done | editor/src/wrap.rs | `tests/ui.rs`: shots, picture compared with the old app |
| E13 | Footer (11.5 px): "project / file" path (ellipsis), spelling hint, autocorrect info (green), "✓ Grammar", language chip, "Unsaved…"/"Saved", "Ln x, Col y", "Show in PDF →" | index.html:788, 268 | done | app/src/panes.rs `footer` | e2e tabs, claude, pictures. In a narrow pane buttons give way to the hint for the word at the caret |
| E14 | Footer position "Ln x, Col y": 1-based, taken from the selection start; updates on each caret move | index.html:1279 | partly | editor/src/view.rs `status` | value ready; shown by the app, not checked here |
| E15 | "Show in PDF →" button runs forward SyncTeX for the caret line; hidden while an image/PDF is shown | index.html:3651, 2805 | done | app/src/panes.rs `footer` | e2e tabs, claude, pictures. In a narrow pane buttons give way to the hint for the word at the caret |
| E16 | Path in the footer shows "—" with no file open | index.html:2803 | done | app/src/panes.rs `footer` | e2e tabs, claude, pictures. In a narrow pane buttons give way to the hint for the word at the caret |
| E17 | Editor colour schemes for all tokens, separate dark/light: Cortex, Calm (soft), GitHub, Dracula, Monokai, Solarized, Nord, Minimal; missing tokens fall back: heading→section, option→math, special→command | uitheme.js:16, 38 | done | ui/src/theme, editor/src/view.rs | `tests/ui.rs`: live_settings_and_pan (three schemes give different pictures); only the scheme Cortex was compared with pictures of the old app |
| E18 | Changing scheme, theme or font size in Settings re-colours the editor live; Cancel restores | index.html:4267, 4260, 4261 | partly | editor/src/view.rs | `tests/ui.rs`: live_settings_and_pan (size, scheme, theme, tab size act at once). Cancel in the dialog belongs to the app |

### Syntax colouring

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E19 | Plain prose keeps the normal ink colour; only LaTeX parts are coloured. Tokens: cmd, section cmd (bold), begin/end (600), env name, comment (italic), math, math delimiter (bold), brace, argument, heading text (bold), option, special char (600) | index.html:946, 256 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E20 | Comment: from an unescaped `%` to the end of the line, italic, also inside math | index.html:969 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E21 | Command `\letters@*` in command colour; one-character commands (`\%`, `\{`, `\,`) coloured as a command of two characters | index.html:975 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E22 | `\part … \subparagraph, \title, \frametitle, \framesubtitle` (also starred) bold in section colour; the following `{…}` text gets the bold heading colour, also around nested braces; optional `[…]` before it in option colour | index.html:951, 995 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E23 | `\begin{…}` / `\end{…}`: command and environment name in environment colour, braces in brace colour; a `[…]` directly after `\begin{x}` in option colour | index.html:978 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E24 | Commands naming things (`\label \ref \…cite… \input \include \includegraphics \usepackage \documentclass \url \href \bibliography … \si \SI \num \color \setlength \newcommand \geometry \setlist …`, full list `RAWARGS`): up to 4 following `[…]`/`{…}` groups on the same line; `{…}` content in argument colour, `[…]` in option colour, commands inside stay command-coloured | index.html:950, 986 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E25 | Optional `[…]` directly after any other command outside math (`\item[…]`) in option colour; not after `\left \right \big \Big \bigg \Bigg` | index.html:1001 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E26 | An unclosed `[` or `{` on the line is not treated as an option/argument group | index.html:958 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E27 | Line break `\\` in special colour, with option colour for a following `[2mm]` (outside math) | index.html:977 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E28 | `&`, `~`, `#` in special colour | index.html:1007 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E29 | Math: `$…$`, `$$…$$`, `\(…\)`, `\[…\]` delimiters bold math colour, content math colour, `^` and `_` bold math colour; commands inside math stay command-coloured | index.html:972, 1004, 1008 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E30 | Math state carries over line ends until closed (also for a single `$`), so an unclosed `$` recolours all following lines; `equation`/`align` environments are NOT coloured as math | index.html:1124, 1004 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E31 | A line starting with `key =` or `key=` (outside math) is code: its plain text gets the option colour and is not spell-checked | index.html:954 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E32 | The highlighter knows no verbatim: content of verbatim/lstlisting is coloured like normal LaTeX | index.html:952 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |
| E33 | Colouring uses the same rules for every text file (.tex, .bib, .sty, .cls, .txt …); there is no separate mode | index.html:1130 | done | text/src/highlight.rs | `cargo test -p rc-text` `same_as_old`: same colours as the old highlighter |

### Brackets

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E34 | Matching `{ } [ ] ( )` get one of 3 colours by nesting depth in turn (dark: #e3b341, #e48ae4, #62b6ff; light: #9a6700, #a3369a, #0b62c4), overriding the token colour; pairs may span lines | index.html:576, 1796 | done | text/src/brackets.rs, editor/src/view.rs | `cargo test -p rc-text` brackets `same_as_old`; `tests/ui.rs`: shots, picture compared with the old app |
| E35 | A `{` or `}` without partner is red (dark #ff6b6b, light #cf222e) with a tinted background (22 % / 16 %); lone `(` `[` `)` `]` stay plain | index.html:579, 1815, 1823 | done | text/src/brackets.rs, editor/src/view.rs | `cargo test -p rc-text` brackets `same_as_old`; `tests/ui.rs`: shots, picture compared with the old app |
| E36 | `[`/`(` never match across an enclosing `{`; braces opened inside a closed pair and never closed turn red | index.html:1813, 1816 | done | text/src/brackets.rs, editor/src/view.rs | `cargo test -p rc-text` brackets `same_as_old`; `tests/ui.rs`: shots, picture compared with the old app |
| E37 | Skipped by bracket matching: escaped ones (`\{ \( \[`), comments, `\verb`/`\verb*` with any delimiter (same line), and the content of verbatim, Verbatim (also starred), lstlisting, minted, comment | index.html:1798, 1805 | done | text/src/brackets.rs, editor/src/view.rs | `cargo test -p rc-text` brackets `same_as_old`; `tests/ui.rs`: shots, picture compared with the old app |
| E38 | Bracket at the caret (right after it, else right before it) and its partner get a blue background (dark rgba(98,182,255,.28), light rgba(9,105,218,.2)); only without a selection | index.html:583, 1855 | done | editor/src/view.rs | `tests/ui.rs`: spelling_and_folded, picture compared with the old app |
| E39 | Setting "Color bracket pairs" (default on) switches off colours, red marks and partner marking together | index.html:1826, 4221 | done | editor/src/view.rs | switch read from the settings in every frame; not tested separately |

### Folding

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E40 | Foldable: `\begin{x}`…`\end{x}` with at least one line between them (≥ 2 lines apart); hides the inner lines, the `\end` line stays visible | index.html:1196 | done | text/src/fold.rs | `cargo test -p rc-text` fold `same_as_old` |
| E41 | Foldable: `\part, \chapter, \section … \subparagraph` at line start (also starred), up to the line before the next heading of the same or higher level or before `\end{document}`; trailing blank lines are not hidden | index.html:1210, 1207 | done | text/src/fold.rs | `cargo test -p rc-text` fold `same_as_old` |
| E42 | Commented-out begin/end/headings are ignored; an `\end` closes the nearest open `\begin` of the same name; a heading on the same line as an environment wins | index.html:1196, 1204 | done | text/src/fold.rs | `cargo test -p rc-text` fold `same_as_old` |
| E43 | Fold arrow (5 px chevron, 15 px left of the text, points down) appears at 85 % opacity with a 150 ms fade only while the mouse is within the left 60 px; cursor there is an arrow, not a text cursor | index.html:226, 228, 1489 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: spelling_and_folded, pictures compared with the old app |
| E44 | Folded line: arrow points right in accent colour and is always visible; a "⋯" chip (accent 18 % background, 4 px radius) follows the line's text | index.html:229, 231 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: spelling_and_folded, pictures compared with the old app |
| E45 | Click on the arrow (x 40–58 px in the gutter of a foldable line) folds/unfolds; click on the "⋯" chip unfolds; the click does not move the caret | index.html:1463 | done | editor/src/mouse.rs | `tests/ui.rs`: folds_and_scroll (arrow); click on the chip not tested separately |
| E46 | Line numbers keep counting over hidden lines (after a fold the next number is the real one) | index.html:1042 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: spelling_and_folded, pictures compared with the old app |
| E47 | Folding while the caret or the selection's other end is inside the hidden part moves the caret to the end of the fold's first line | index.html:1256 | done | editor/src/model.rs, view.rs | `tests/ui.rs`: folds_and_scroll |
| E48 | Whenever caret or selection end lands in a hidden line (arrow keys, find, go to line, SyncTeX, undo), the folds containing it open | index.html:1267 | done | editor/src/model.rs, view.rs | `tests/ui.rs`: folds_and_scroll |
| E49 | Folds are kept per open file in memory (survive switching tabs, not closing the file or restarting); they move along when lines above are inserted/removed and are dropped when their first line is deleted together with others or stops being foldable; editing only the first line keeps the fold | index.html:1219 | partly | editor/src/model.rs | `tests/ui.rs`: folds_and_scroll, `edits_like_fresh`. Kept per view: survives a tab switch if the app keeps one view per open file |
| E50 | Editor menu "Fold all" (every foldable place except `\begin{document}`; caret inside moves to the outer fold's line end) and "Unfold all" (enabled only if something is folded); both only listed when the file has foldable places. No keyboard shortcut | index.html:1260, 1693 | done | editor/src/model.rs `fold_all` | `tests/ui.rs`: spelling_and_folded; entries of the menu: app |
| E51 | Vertical movement and page keys skip hidden lines; find counts matches inside folds | index.html:1395, 1913 | done | editor/src/model.rs, view.rs | `tests/ui.rs`: folds_and_scroll |

### Caret and selection

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E52 | Caret: 2 px wide bar in accent colour, height of the character box, blinks 0.53 s on / 0.53 s off without fading; solid restart at every caret move or keystroke | index.html:253, 255, 1384 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: shots, picture compared with the old app |
| E53 | Caret is hidden while text is selected or while the editor does not have the keyboard focus; the selection stays visible without focus | index.html:1383, 1493 | done | editor/src/view.rs | window without focus not tested |
| E54 | Caret at a wrap position sits at the start of the next row, not at the end of the previous one | index.html:1307 | done | editor/src/model.rs | `tests/ui.rs`: moving |
| E55 | Selection: accent colour 32 %, one box per visual row in full line height without gaps, drawn behind the text; outer corners 5 px rounded, square where the row above/below continues it | index.html:248, 1342 | done | editor/src/draw.rs, view.rs | `tests/ui.rs`: shots (selection), picture compared with the old app. Only marks on screen are drawn, so the limit of 4000 is not needed |
| E56 | Selected line ends and empty lines inside a selection show no box | index.html:1353 | done | editor/src/draw.rs, view.rs | `tests/ui.rs`: shots (selection), picture compared with the old app. Only marks on screen are drawn, so the limit of 4000 is not needed |
| E57 | Whitespace inside the selection is shown: 3 px dots for spaces, "→" (0.85 em) for tabs, muted at 75 % opacity; at most 4000 marks; line ends not marked | index.html:251, 1320 | done | editor/src/draw.rs, view.rs | `tests/ui.rs`: shots (selection), picture compared with the old app. Only marks on screen are drawn, so the limit of 4000 is not needed |
| E58 | Keeping the caret in view: after typing or caret moves scrolls only as far as needed, 8 px margin at top and bottom | index.html:1387 | done | editor/src/view.rs | `tests/ui.rs`: folds_and_scroll, moving |
| E59 | Go to line / jump to section / find hit / SyncTeX: focuses the editor, puts the line one third below the top edge | index.html:1501 | done | editor/src/view.rs | `tests/ui.rs`: folds_and_scroll, moving |
| E60 | Go to line clamps line (1…last) and column (line length) | index.html:1502 | done | editor/src/view.rs | `tests/ui.rs`: folds_and_scroll, moving |
| E61 | Editor scroll position, caret and selection are restored per file when switching tabs | index.html:2807 | partly | editor/src/view.rs | position and selection live in view and buffer; keeping one per file is up to the app |
| E62 | IME and dead keys (´ ` ^ on the German layout) compose at the caret position (input element kept on the caret's row) | index.html:243, 1385 | partly | editor/src/view.rs | `tests/ui.rs`: typing_and_keys with synthetic IME events; dead keys and an IME on a real Windows desktop not checked |

### Mouse

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E63 | Click: caret at the character edge nearest to the pointer in the row under it; above the text → start of file, below → end of file | index.html:1403 | done | editor/src/mouse.rs | `tests/ui.rs`: mouse_selects. Different: a click right of a wrapped row stays in that row |
| E64 | Clicking (or moving vertically) into leading spaces snaps to the nearest indent level | index.html:1430 | done | editor/src/mouse.rs | `tests/ui.rs`: mouse_selects. Different: a click right of a wrapped row stays in that row |
| E65 | Shift+click extends the selection from its anchor | index.html:1475 | done | editor/src/mouse.rs | `tests/ui.rs`: mouse_selects. Different: a click right of a wrapped row stays in that row |
| E66 | Drag selects by character | index.html:1482 | done | editor/src/mouse.rs | `tests/ui.rs`: mouse_selects. Different: a click right of a wrapped row stays in that row |
| E67 | Double-click selects a word (letters, digits, `_ @`, umlauts, é è à á ó ú ñ ç) including a leading `\` of a command; on another character selects that one character; dragging on extends by words | index.html:1454, 1473 | done | editor/src/mouse.rs | `tests/ui.rs`: mouse_selects. Different: a click right of a wrapped row stays in that row |
| E68 | Triple-click selects the whole line including its line break; dragging on extends by lines | index.html:1474 | done | editor/src/mouse.rs | `tests/ui.rs`: mouse_selects. Different: a click right of a wrapped row stays in that row |
| E69 | Click on a line number (left 58 px, no Shift) selects the whole line incl. line break; dragging extends by lines | index.html:1460, 1474 | done | editor/src/mouse.rs | `tests/ui.rs`: mouse_selects. Different: a click right of a wrapped row stays in that row |
| E70 | When extending word/line selections backwards the originally selected word/line stays selected | index.html:1483 | done | editor/src/mouse.rs | not tested separately |
| E71 | Dragging above/below the visible area scrolls by the distance to the edge, at most 40 px per mouse movement (no scrolling while the mouse stands still) | index.html:1479 | partly | editor/src/mouse.rs | different on purpose: scrolls evenly also while the mouse stands still outside; not tested |
| E72 | Right-click outside the selection (or without one) moves the caret there first; inside a selection keeps it; then opens the editor menu | index.html:1468 | done | editor/src/mouse.rs | `tests/ui.rs`: mouse_selects; the menu itself: app |
| E73 | Selected text cannot be dragged; pressing on it starts a new selection | index.html:1475 | done | editor/src/mouse.rs | not tested separately |
| E74 | Middle-click starts Windows auto-scroll (browser) | index.html:1457 | done | editor/src/view.rs | `tests/ui.rs`: live_settings_and_pan. Own scrolling, without the round sign of Windows |
| E75 | Cursor is a text beam over the text | index.html:208 | done | editor/src/mouse.rs | not tested separately |
| E76 | Clicking into a place marked as changed from outside removes that mark (all places of the same change on that line) | index.html:2674 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: marks with picture; clicking a mark away not tested separately |

### Moving with the keyboard

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E77 | ← / → one character; with a selection and no Shift they collapse to its start/end (browser) | index.html:1525 | done | editor/src/view.rs, edit.rs | `tests/ui.rs`: moving; `same_as_old_handler` |
| E78 | ← / → inside leading spaces jump a whole level (to the previous / next multiple of the level, → at most to the end of the indentation); same with Shift, extending the selection | index.html:1571, 1572 | done | editor/src/view.rs, edit.rs | `tests/ui.rs`: moving; `same_as_old_handler` |
| E79 | ↑ / ↓ move by visual rows and keep the original x position over short lines until another key or click; Shift extends | index.html:1436 | done | editor/src/view.rs, edit.rs | `tests/ui.rs`: moving; `same_as_old_handler` |
| E80 | ↑ in the first row goes to the file start, ↓ in the last row to the file end | index.html:1443 | done | editor/src/view.rs, edit.rs | `tests/ui.rs`: moving; `same_as_old_handler` |
| E81 | Page Up / Page Down move by pane height minus 2 rows (at least 1 row) and scroll along by the same amount; Shift extends | index.html:1439 | done | editor/src/view.rs, edit.rs | `tests/ui.rs`: moving; `same_as_old_handler` |
| E82 | Home: start of the visual row; in the first row to the first non-blank character, pressed again to column 0; Shift extends | index.html:1446, 1450 | done | editor/src/view.rs, edit.rs | `tests/ui.rs`: moving; `same_as_old_handler` |
| E83 | End: end of the visual row; pressed again on a wrapped line to the end of the whole line; Shift extends | index.html:1451 | done | editor/src/view.rs, edit.rs | `tests/ui.rs`: moving; `same_as_old_handler` |
| E84 | Ctrl+←/→ word-wise, Ctrl+Home/End file start/end, Ctrl+↑/↓ paragraph-wise, each also with Shift (browser; exact word borders to be checked against the old app) | index.html:1542 | done | editor/src/edit.rs, view.rs | `words_like_chromium`: 798 word jumps measured in the old app, 3 differ; `tests/ui.rs`: moving. Different: Ctrl+← at a line start goes to the end of the line above, Ctrl+→ out of a gap goes to the next word |
| E85 | Ctrl+A selects the whole file when the editor has the focus, never the window | index.html:4373 | done | editor/src/view.rs | `tests/ui.rs`: typing_and_keys |
| E86 | Ctrl+Tab / Ctrl+Shift+Tab never indent; they are left to the tab/project switcher | index.html:1527 | done | editor/src/view.rs | not tested separately; switching: app |

### Editing keys

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E87 | Tab without selection or with a selection inside one line: inserts one level of spaces (replaces the selection), never a tab character | index.html:1561 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E88 | Tab with a multi-line selection: indents every line from the first selected line on by one level, also blank ones and the line after a final line break; the result stays selected | index.html:1556 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E89 | Shift+Tab: removes up to one level of spaces or one tab from every line of the selection; without a selection from the caret's line; afterwards the text from line start to the old end is selected | index.html:1556 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E90 | Backspace inside leading spaces deletes back to the previous level; Delete there deletes up to the next level (at most to the end of the indentation); only without selection | index.html:1569, 1570 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E91 | `ii` + Tab (not after a letter or `\`): becomes `$\|$` with the caret inside | index.html:1528 | done | editor/src/edit.rs | `same_as_old_handler` |
| E92 | Enter: new line with the same leading whitespace | index.html:1592 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E93 | Enter after `\begin{x}` (with optional `[…]`, `{…}` behind it) at the caret: inserts an inner line one level deeper and `\end{x}` when the rest of the file has no surplus `\end{x}`; itemize/enumerate/description start with `\item `; not for `document` | index.html:1577, 1582 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E94 | Enter in a line starting with `\item text` starts the next line with `\item ` | index.html:1592 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E95 | Enter behind an empty `\item` deletes it with its indentation instead of adding a line | index.html:1591 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E96 | Shift+Enter / Alt+Enter: plain line break without indentation or list help (browser) | index.html:1574 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E97 | `(` and `[`: auto-close with the caret between, only before whitespace, end of file or one of `) ] } $ . , ; : ! ?` | index.html:1594, 1600 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E98 | `\(` and `\[` (not after `\\`) become `\( \| \)` / `\[ \| \]` with a space on each side | index.html:1599 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E99 | `{` always inserts `{}` with the caret between, also after `\` (giving `\{}`) | index.html:1610 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E100 | `(`, `[`, `$`, `{` with a selection wrap it; the caret then stands behind the closing character | index.html:1598, 1604, 1612 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E101 | Typing `)`, `]`, `}` in front of the same character steps over it, whether or not it was auto-inserted | index.html:1602, 1615 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E102 | `$` auto-closes to `$\|$` under the same condition as `(`; not after `\` | index.html:1607 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E103 | `$` in front of a `$` steps over it; in `$\|$` it makes `$$\|$$` | index.html:1605, 1606 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E104 | Backspace between an empty pair `()`, `[]`, `{}`, `$$` deletes both characters (not for `\$`) | index.html:1609, 1616 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E105 | AltGr characters on the German keyboard (`{ [ ] } \ @ ~ \|`) count as plain typing, never as Ctrl+Alt shortcuts, and auto-close as above | index.html:1596, 1610 | done | editor/src/view.rs | `tests/ui.rs`: typing_and_keys (text events without Ctrl+Alt); a German keyboard on Windows not checked |
| E106 | Ctrl+Shift+B wraps the selection in `\textbf{…}`; without selection the caret goes inside the braces | index.html:1617, 1622 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E107 | Ctrl+I: same with `\textit{…}` | index.html:1618 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E108 | Ctrl+T in the editor: same with `\text{…}` (outside the editor Ctrl+T opens Home) | index.html:1619 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E109 | Ctrl+/ toggles comments on all lines touched by the selection (a selection ending right after a line break does not include the next line): adds `% ` at column 0, or removes `%` and one space if every non-blank line is a comment; the lines stay selected. Recognised by the typed character, so Ctrl+Shift+7 on a German keyboard works | index.html:1620, 1626 | done | editor/src/edit.rs | `same_as_old_handler`: about 5,700 random cases against the key handler of the old app, none differs |
| E110 | Ctrl+Space opens the suggestions, also for words of one letter | index.html:1540 | done | editor/src/popup.rs | not tested separately |
| E111 | Ctrl+Z undo, Ctrl+Y / Ctrl+Shift+Z redo; every automatic edit (auto-close, autocorrect, snippet, Replace all, menu insert) is an undoable edit of its own kind and undo restores the selection (browser) | index.html:1495, 1497 | done | text/src/buffer, editor/src/view.rs | `tests/ui.rs`: typing_and_keys, autocorrect_and_hint, spelling_and_folded |
| E112 | Undo history belongs to the text now shown; it does not survive switching to another file or a merge of outside changes (browser, not deliberate) | index.html:2806, 2569 | done | text/src/buffer | better than old: the history belongs to the file and survives switching files |
| E113 | Ctrl+X/C/V, Shift+Del, Ctrl+Ins, Shift+Ins, Ctrl+Backspace/Delete (word), Win+V etc. work as in a normal text box; cut/copy without selection do nothing; paste inserts plain text without re-indenting (browser) | index.html:786 | partly | editor/src/view.rs | `tests/ui.rs`: typing_and_keys (cut, copy, paste as events). Win+V and the clipboard of a real desktop not checked |
| E114 | Browser spell check, auto-capitalisation and auto-completion are off in the editor | index.html:786 | done | editor/src/view.rs | nothing of it exists |
| E115 | Overwrite mode, multiple cursors, column selection, line move/duplicate shortcuts do not exist | index.html:1525 | done | editor/src/view.rs | nothing of it exists |

### After an edit

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E116 | Every edit: file marked dirty at once ("Unsaved…", dot on the tab), saved 250 ms after the last edit, then auto-compile if on | index.html:1515, 2509, 2510 | done | app/src/proj.rs `changed` | e2e save |
| E117 | Outline updates 300 ms after the last edit; project index 1200 ms after it | index.html:1520, 2100 | done | app/src/proj.rs `make_outline`, files.rs | e2e app, pictures; click written after the old code, not tried |
| E118 | "Typing" counts as active for 350 ms after the last keystroke; heavy work (PDF rebuild) waits for a pause, at most 3 s | index.html:2506 | done | app/src/proj.rs `changed` | e2e save |
| E119 | Auto-compile waits 5 s instead of the normal delay while the caret line is unfinished: lone `\` at its end, a command that needs an argument at its end, more `{` than `}`, odd number of `$` | index.html:2521 | done | app/src/comp.rs `unfinished` | unit test `half_typed_lines` |

### Outline (file sidebar)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E120 | Lists `\part, \chapter, \section, \subsection, \subsubsection, \frametitle` and `\begin{frame}{…}` of the open file with a non-empty title; indent 8 px + 12 px per level (part/chapter 0, section 1, …); "No sections in this file" if none | index.html:1884 | done | app/src/proj.rs `make_outline`, files.rs | e2e app, pictures; click written after the old code, not tried |
| E121 | Click on an entry jumps to its line | index.html:1891 | done | app/src/files.rs | e2e keys |

### Find and replace

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E122 | Ctrl+F (or the toolbar magnifier, or the editor menu) opens the bar above the text and focuses "Find" with its text selected; a selection within one line is taken as search text | index.html:1894, 2875 | partly | editor/src/find.rs `open` | `tests/ui.rs`: find_bar; shortcut, button and menu entry: app |
| E123 | Ctrl+F opens the PDF search instead when the PDF pane was used last or the PDF tab is shown | index.html:4327, 1894 | done | app/src/proj.rs `shortcut` | e2e keys |
| E124 | Search is plain text, case-insensitive, in the open file only; no regex, whole-word or case switches | index.html:1895 | done | editor/src/find.rs | `finds_and_steps`; `tests/ui.rs`: find_bar |
| E125 | All matches are marked behind the text: #ffd60a at 55 % opacity (light theme 50 %) with 3 px radius and a 1.5 px ring; the current one #ff9f0a at 95 % (light 70 %) with 14 px glow and a 0.35 s pop from 135 % | index.html:234, 237, 241, 1905 | done | editor/src/find.rs, view.rs | `tests/ui.rs`: find_bar, pictures compared with the old app |
| E126 | Marks update 80 ms after edits; scrolling and folding keep them in place; the counter text itself changes only on typing in the field, next/previous and replace | index.html:1904, 1169, 1895 | done | editor/src/find.rs | not tested separately |
| E127 | Counter: "3 of 12" when a match is selected, otherwise "12 matches" / "1 match" / "No match"; empty for an empty field | index.html:1899 | done | editor/src/find.rs | `finds_and_steps`; `tests/ui.rs`: find_bar |
| E128 | No match: red border and 3 px red ring around the field | index.html:266 | done | editor/src/find.rs, view.rs | `tests/ui.rs`: find_bar, pictures compared with the old app |
| E129 | Typing in the field only marks and counts; it does not jump to a match | index.html:1927 | done | editor/src/find.rs, view.rs | `tests/ui.rs`: find_bar, pictures compared with the old app |
| E130 | Enter / ↓ button = next (from the selection end), Shift+Enter / ↑ button = previous (from the selection start); wraps around at both ends; the match is selected and shown one third below the top; the focus stays in the field | index.html:1921, 1928, 1930 | done | editor/src/find.rs | `finds_and_steps`; `tests/ui.rs`: find_bar |
| E131 | "Replace": if the selection equals the search text (ignoring case) it is replaced, then the next match is selected; otherwise only goes to the next match | index.html:1931 | done | editor/src/find.rs | the button was not tested separately |
| E132 | "All" replaces every match (replacement taken literally) as one undoable edit; toast "Replaced all" (also with 0 matches) | index.html:1932 | done | editor/src/find.rs | `finds_and_steps`; toast text handed to the app |
| E133 | Esc in either field or ✕ closes the bar, removes the marks and returns the focus to the editor | index.html:1933, 1929 | done | editor/src/find.rs, view.rs | `tests/ui.rs`: find_bar, pictures compared with the old app |
| E134 | The bar stays open when another file is opened; marks then apply to that file | index.html:1169 | done | editor/src/find.rs | one bar per pane, searches again when another file is shown; not tested separately |
| E135 | Bar look: slides down in 0.22 s, wraps on narrow panes, fields 190 × 30 px, accent focus ring | index.html:262, 264 | partly | editor/src/find.rs | `tests/ui.rs`: find_bar, picture compared with the old app. Fades in instead of sliding down |

### Right-click menu

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E136 | Native menu, in this order: grammar suggestion, capitalisation, spelling (see language table), review entries, Cut / Copy / Paste / Select All, Format ▸, Insert ▸, Toggle comment, Fold all / Unfold all, "Check grammar & style (Claude)" Ctrl+Shift+G, "Show this line in the PDF" Ctrl+Shift+Y, "Find & replace…", "Recompile" | index.html:1656 | partly | editor/src/view.rs `menu` | `tests/ui.rs`: spelling_and_folded, autocorrect_and_hint (contents); the menu itself: app |
| E137 | Format ▸ Bold, Italic, Emphasis, Monospace, Inline math `$…$`, Quotes `\enquote`, Footnote: wrap the selection or insert empty with the caret inside | index.html:1675 | partly | editor/src/edit.rs `Cmd` | `tests/ui.rs`: menu_commands (all six environments, wrapping, list opens for a citation); menu entries: app |
| E138 | Insert ▸ Figure, Table, Equation, Aligned equations, Bullet list, Numbered list: insert the environment template (same as autocomplete) at the line's indentation, on a new line if text stands before the caret, caret at the template's marked spot | index.html:1633, 1681 | partly | editor/src/edit.rs `Cmd` | `tests/ui.rs`: menu_commands (all six environments, wrapping, list opens for a citation); menu entries: app |
| E139 | Insert ▸ Section, Subsection, Citation `\cite{}`, Reference `\ref{}` (both open the suggestion list at once), Label, `\SI{}{}` with the caret in the first braces | index.html:1686, 1643 | partly | editor/src/edit.rs `Cmd` | `tests/ui.rs`: menu_commands (all six environments, wrapping, list opens for a citation); menu entries: app |
| E140 | Menu opens only for text files and closes the suggestion list | index.html:1657 | partly | editor/src/view.rs | a right press closes the list; the menu itself: app |
| E141 | Mouse wheel and touchpad scroll the text with Chromium's smooth scrolling; the vertical scroll bar is the app's thin style (browser) | index.html:205 | done | editor/src/view.rs | `tests/ui.rs`: folds_and_scroll; the app must set `line_scroll_speed = 100` for the old distance per wheel notch |
| E142 | Columns, selections and marks count UTF-16 units; a tab counts as one column but is drawn up to the next multiple of the level | index.html:1278, 206 | done | editor/src/model.rs, edit.rs | positions are bytes inside, the column shown counts like the old app; `columns_and_x` |

### Marks drawn by other features

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E143 | Text changed by Claude Code or another program: background terracotta (dark rgba(217,119,87,.36), light .26); where text was only deleted: 2 px dotted underline (dark #e58a6b, light #c2552f); until clicked | index.html:581, 2660 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: marks with picture; clicking a mark away not tested separately |
| E144 | Overleaf comments: yellow background, stronger for the selected one; added text: green background and 2 px green underline | index.html:588, 590 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: marks with picture; clicking a mark away not tested separately |
| E145 | Overleaf deletions: a red 2 px bar with a small triangle where the text was, and the removed text struck through in red after the end of that row (max 30 characters wide, 60 when selected); never part of the text | index.html:593, 597 | done | editor/src/view.rs, draw.rs | `tests/ui.rs`: marks with picture; clicking a mark away not tested separately |
| E146 | All these marks sit under or beside the text, never change line breaks, and follow edits, folding and scrolling | index.html:1069 | done | editor/src/view.rs | `tests/ui.rs`: marks; outside marks follow edits in text/src/marks.rs, the positions of review marks come from the app |
| E147 | While an Overleaf sync runs the editor is read-only: typing, paste, cut, drop, undo do nothing; caret movement still works | index.html:5798 | partly | editor/src/view.rs `read_only` | `tests/ui.rs`: typing_and_keys; switched by the app |

### Performance behaviour to match

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E148 | A keystroke, scrolling and switching files cost the same in a 50-line and a 5000-line file: only the lines within about one screen above/below are laid out; reference test 2000 long lines builds ≤ 12 blocks of 64 lines | index.html:1014, tests/e2e-paint.js | done | editor/src/model.rs | `tests/ui.rs`: timing: optimised build on the Linux container, with language service, 300 frames, 3 runs, editor code without GPU: 5,000 lines median 0.08–0.14 ms (typing and scrolling), 95 % below 0.4 ms, highest 8.1 ms; 50,000 lines median 0.10–0.24 ms |
| E149 | Text on screen never jumps when lines above are laid out for the first time (tolerance 1.5 px while scrolling up) | index.html:1059, tests/e2e-paint.js | done | editor/src/model.rs | cannot happen: the rows of all lines are known, nothing is estimated |
| E150 | Incremental repaint gives exactly the same picture as a full repaint after random edits (400-step fuzz test: classes, hanging indent, guides, numbers, text; exactly one current line) | index.html:1130, tests/e2e-paint.js | done | editor/src/model.rs | `edits_like_fresh`: 3,000 random edits give the same rows, math state, brackets and folds as a new view |
| E151 | Go to line 1/700/1500/300/1999/5 puts the caret inside the view, and the point at the caret maps back to the same text position | tests/e2e-paint.js | done | editor/src/view.rs | `tests/ui.rs`: folds_and_scroll (six lines, 508-line file) |
| E152 | Pane resize or font change re-wraps and redraws caret, selection and marks at once | index.html:1494, 1088 | done | editor/src/view.rs | `tests/ui.rs`: live_settings_and_pan |

## Language: dictionary, spelling, autocorrect, suggestions, index, previews, grammar

Lists marked "copy verbatim" must be taken over entry by entry. Letters counted as word characters: A–Z a–z Ä Ö Ü ä ö ü ß. Examples marked (run) were produced by running the old code with the shipped dictionaries and an empty project.

### Dictionaries

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L01 | German and English, each as frequency list (`dict/de.txt`, `en.txt`, most frequent first) plus stem list (`*_stems.txt`, with capitalisation); German also compound parts (`de_parts.txt`). Loaded in the background; until then no underlines, no autocorrect | index.html:1949 | done | lang/src/dict.rs | `cargo test -p rc-lang`: golden `words` (1,715 words, old code); background loading: `tests/service.rs` (real threads and files) |
| L02 | Dictionary language: Automatic (default), Deutsch or English. Automatic = `lang` in the project config, else the last option of `\usepackage[…]{babel}` (german/ngerman, austrian, swiss → German, anything else English), without babel English; before a project is open German | index.html:2175, 7003 | done | lang/src/service.rs, index.rs | `cargo test -p rc-lang`: golden `project_index` (old code, neutral test project); switching: `tests/service.rs` (real threads and files) |
| L03 | Footer chip "Deutsch · Autocorrect on" / "English · …" / "— · …"; click toggles autocorrect, saves it and shows toast "Autocorrect on/off"; tooltip explains the language or says "Dictionary not loaded" | index.html:2181, 1881 | partly | lang/src/service.rs `chip` | `tests/service.rs` (real threads and files). Logic only; the visible part belongs to the editor/app crates and is not checked here |
| L04 | Word is known if (ignoring case) it is in the user dictionary, occurs at least twice in the project (words of ≥ 4 letters), is in a list, or is a listed stem (≥ 3 letters left) + ending. German endings: n s e en er es em ern ens nen innen in st t te ten tes ter; English: s es ed d ing ly er ers est ness ment, plus -ies→y and -ing/-ed→e | index.html:1992, 1970 | done | lang/src/spell.rs, dict.rs | `cargo test -p rc-lang`: golden `words` (1,715 words, old code) |
| L05 | An ending beginning with s is not accepted after a stem ending in s | index.html:1973 | done | lang/src/spell.rs, dict.rs | `cargo test -p rc-lang`: golden `words` (1,715 words, old code) |
| L06 | German compounds are known if split into known part (stem, compound part, or list word ≥ 4 letters; linking "s" allowed) + known tail (≥ 4 letters; a 4–5-letter tail must be a stem or among the 15 000 most frequent), up to 3 joins, whole word ≥ 6 letters. "Bestrahlungsplanungssystem" is known (run) | index.html:1980 | done | lang/src/spell.rs, dict.rs | `cargo test -p rc-lang`: golden `words` (1,715 words, old code) |
| L07 | User dictionary: one lower-case word per line, sorted, in `~/Cortex/dictionary.txt`; the new app imports a copy and writes only its own file | index.html:2094 | done | lang/src/service.rs | `tests/service.rs` (real threads and files). Better than old: an unreadable file is never overwritten |
| L08 | Dialog "My dictionary" (Settings → "My dictionary… (n)", general menu): add one or several words separated by space, comma or semicolon (Enter or Add), search, remove by ✕ on a chip, "No words yet." when empty | index.html:4278 | partly | lang/src/service.rs `user_words`, `add_user_word`, `remove_user_word` | `tests/service.rs` (real threads and files). Logic only; the visible part belongs to the editor/app crates and is not checked here |
| L09 | Adding/removing a word updates all underlines at once | index.html:1940, 2094 | partly | lang/src/service.rs `rev` | `tests/service.rs` (real threads and files). Logic only; the visible part belongs to the editor/app crates and is not checked here |

### Underlined words

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L10 | Unknown words of ≥ 3 letters get a wavy underline in error colour (75 %, 3 px below the text). Setting "Underline unknown words", default on | index.html:1997, 572 | done | lang/src/spell.rs `line`, editor/src/view.rs | `cargo test -p rc-lang`: golden `spelling_of_lines` (112 lines, old code); `tests/ui.rs`: spelling_and_folded, picture compared with the old app |
| L11 | Not underlined: the word the caret is in or touches, ALL-CAPS words, words with a capital after a small letter (camelCase), words next to a digit or `_ : @ /` (before also `\` and `.`), commands, arguments of naming commands, options, comments, `$`/`\(`/`\[` math, `key=value` lines | index.html:2004 | done | lang/src/spell.rs `line`, editor/src/view.rs | `cargo test -p rc-lang`: golden `spelling_of_lines` (112 lines, old code); `tests/ui.rs`: spelling_and_folded, picture compared with the old app |
| L12 | Underlined although not prose: words inside `equation`/`align` and verbatim environments and in .bib/.sty files, because the highlighter treats them as text | index.html:952 | done | lang/src/spell.rs `line`, editor/src/view.rs | `cargo test -p rc-lang`: golden `spelling_of_lines` (112 lines, old code); drawn by the same code as L10 (`spelling_and_folded`) |
| L13 | Known word with wrong capitals gets a wavy underline in warning colour: two capitals + small letters ("STrahlung" → "Strahlung"), or, in German with the setting "Capitalise German nouns", a word that exists only as a noun written small | index.html:2005, 2028 | done | lang/src/spell.rs `line`, editor/src/view.rs | `cargo test -p rc-lang`: golden `spelling_of_lines` (112 lines, old code); drawn by the same code as L10 (`spelling_and_folded`) |
| L14 | Footer hint while the caret is in such a word (editor focused): "+ Add “word” to dictionary" for unknown, "Capitalisation → „Word“ (click to apply)" for wrong capitals; click does it (toast "“word” added to your dictionary") | index.html:1702, 1716 | partly | lang/src/service.rs `footer_hint`, editor/src/view.rs `hint`, `apply_hint` | `word_menu_and_footer_hint`; `tests/ui.rs`: autocorrect_and_hint (text). Shown and clicked in the app: not checked here |
| L15 | Right-click on an unknown word (≥ 3 letters, not in math/comments/arguments): up to 5 suggestions, or "No spelling suggestions" (disabled), and "Add “word” to dictionary"; choosing one replaces the word | index.html:1667 | partly | lang/src/service.rs `word_hint`, `suggestions`, editor/src/view.rs `menu`, `Cmd::ReplaceWord` | `cargo test -p rc-lang`: golden `words` (1,715 words, old code); `word_menu_and_footer_hint`; `tests/ui.rs`: spelling_and_folded (contents, replacing, undo). Menu itself: app |
| L16 | Right-click on a word with wrong capitals: the corrected form and "Add “word” to dictionary" | index.html:1665 | partly | lang/src/service.rs `word_hint`, `suggestions`, editor/src/view.rs `menu`, `Cmd::ReplaceWord` | `cargo test -p rc-lang`: golden `words` (1,715 words, old code); `word_menu_and_footer_hint`; `tests/ui.rs`: spelling_and_folded (contents, replacing, undo). Menu itself: app |
| L17 | Suggestions: all words one edit away (delete, swap, replace, insert), list words by frequency, then stems and project words used ≥ 2 times, shorter first; capital first letter kept, German nouns in their proper case | index.html:1651 | done | lang/src/spell.rs `suggestions` | `cargo test -p rc-lang`: golden `words` (1,715 words, old code) |

### Autocorrect

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L18 | Runs when Space, Enter or `. , ; : ! ? )` is typed (no Ctrl/Alt) right behind a word, without selection, before the character is inserted; setting default on | index.html:1552, 2081 | partly | lang/src/service.rs `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code). Logic only; the visible part belongs to the editor/app crates and is not checked here |
| L19 | Not corrected: after `\ @ 0-9 _ : / . -`, in comments, math and arguments of naming commands (including `\begin`, `\end`), words under 3 or over 30 letters, ALL CAPS, camelCase | index.html:2087, 2020, 2035 | done | lang/src/spell.rs `correction`, `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code) |
| L20 | Two leading capitals with a known word: "STrahlung " → "Strahlung ", "STudy" → "Study" (run); "THe" stays (needs two small letters after them) | index.html:2031, 2037 | done | lang/src/spell.rs `correction`, `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code) |
| L21 | German ae/oe/ue (and ss→ß): replaced when the umlaut form is known, the typed form is no stem and the umlaut form is more than 5 × more frequent: fuer→für, ueber→über, Groesse→Größe (run) | index.html:2042 | done | lang/src/spell.rs `correction`, `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code) |
| L22 | German nouns are capitalised when typed small (setting, default on): dictionary-only nouns and known words ≥ 6 letters with a noun ending (-ung -heit -keit -schaft -tion -ität -ismus -nis -tum -ling …): strahlung→Strahlung, messung→Messung (run). The ending rule only works in autocorrect, not for the underline | index.html:2050, 1938 | done | lang/src/spell.rs `correction`, `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code) |
| L23 | Unknown word: best candidate one edit away that is among the 20 000 most frequent; words of ≤ 3 letters only if among the 2 000 most frequent: Ergebniss→Ergebnis, Strahlungg→Strahlung, recieve→receive, teh→the (English) / teh→geh (German) (run) | index.html:2058 | done | lang/src/spell.rs `correction`, `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code) |
| L24 | Else a project word used ≥ 2 times; else a rarer dictionary or user word if it is the only candidate: Dosimetire→Dosimetrie (run) | index.html:2060, 2061 | done | lang/src/spell.rs `correction`, `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code) |
| L25 | Else, German words ≥ 8 letters: known compound by removing a doubled letter (best), swapping two letters, removing or doubling a letter, only if one candidate is clearly best: Ionisationskamer→Ionisationskammer (run) | index.html:2065 | done | lang/src/spell.rs `correction`, `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code) |
| L26 | Result keeps a capital first letter; nouns get the dictionary's case | index.html:2076 | done | lang/src/spell.rs `correction`, `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code) |
| L27 | Words in the user dictionary are never changed | index.html:1994, 2048 | done | lang/src/spell.rs `correction`, `autocorrect` | `cargo test -p rc-lang`: golden `autocorrect` (28 lines) and `words` (old code) |
| L28 | Footer shows "teh → the  (⌫ undo)" in green for 4 s | index.html:2092 | partly | editor/src/view.rs `AutoInfo` | `tests/ui.rs`: autocorrect_and_hint (text handed over, cleared after 4 s); shown by the app |
| L29 | Backspace as the very next key after the correcting character: restores the typed word, keeps the character, adds the word to the user dictionary, toast "“teh” restored and added to your dictionary". Any other key ends that chance | index.html:1546 | done | editor/src/view.rs | `tests/ui.rs`: autocorrect_and_hint; the app stores the word on `AddWord` |
| L30 | A correction does not open the suggestion list and is its own undoable edit | index.html:2090 | done | editor/src/view.rs | `tests/ui.rs`: autocorrect_and_hint, spelling_and_folded |

### Suggestion list: behaviour

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L31 | Opens by itself while typing, after the repaint of the keystroke; closes when nothing fits, on click elsewhere, and 120 ms after the editor loses the focus. Settings: "LaTeX autocomplete" (all except words) and "Word suggestions while typing", both default on | index.html:2442, 2500 | done | lang/src/complete.rs, editor/src/popup.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) incl. both settings; `tests/ui.rs`: suggestions; closing after losing the focus not tested separately |
| L32 | Look: monospace 12.5 px, 230–460 px wide, max 290 px high (scrolls), 12 px radius, shadow, 0.14 s pop; label left with the typed part bold in accent, description right in 11 px muted, selected row highlighted, hint line at the bottom | index.html:563 | done | editor/src/popup.rs | `tests/ui.rs`: suggestions with picture; place above the line and at the window edge not tested separately |
| L33 | Position: 4 px below the caret, 6 px to its left; above the line if there is no room below; kept 8 px inside the window; follows scrolling | index.html:2462, 2501 | done | editor/src/popup.rs | `tests/ui.rs`: suggestions with picture; place above the line and at the window edge not tested separately |
| L34 | ↓ / ↑ move the selection and wrap around; the selected row is scrolled into view | index.html:1533, 2466 | partly | lang/src/complete.rs `next`, `prev`, `enter_accepts`, `hint`, `kept` | `picked_entry_stays`, `selection_wraps`. Logic only; the visible part belongs to the editor/app crates and is not checked here |
| L35 | Tab accepts; Enter accepts except for words and for entries already typed out exactly (then a normal new line) | index.html:1535, 1536 | partly | lang/src/complete.rs `next`, `prev`, `enter_accepts`, `hint`, `kept` | `picked_entry_stays`, `selection_wraps`. Logic only; the visible part belongs to the editor/app crates and is not checked here |
| L36 | Esc closes; ← → Home End PageUp PageDown and an un-accepted Enter close and then act normally; Shift+Tab un-indents | index.html:1537, 1538 | done | editor/src/popup.rs | `tests/ui.rs`: suggestions (Esc, click) |
| L37 | Click on an entry accepts it without the editor losing focus | index.html:2499 | done | editor/src/popup.rs | `tests/ui.rs`: suggestions (Esc, click) |
| L38 | Hint text "↵ or Tab accept · ↑↓ choose · Esc close"; for words "Tab accept · ↑↓ choose · Esc close" | index.html:2457 | done | lang/src/complete.rs `next`, `prev`, `enter_accepts`, `hint`, `kept`, editor/src/popup.rs | `picked_entry_stays`, `selection_wraps`; `tests/ui.rs`: suggestions |
| L39 | A refresh with the same typed text (compile finished, new citation numbers) keeps the selected entry and the scroll position | index.html:2447, 2459 | done | lang/src/complete.rs `next`, `prev`, `enter_accepts`, `hint`, `kept`, editor/src/popup.rs | `picked_entry_stays`, `selection_wraps`; `tests/ui.rs`: suggestions |
| L40 | Autocorrect, spelling fixes, grammar fixes and accepted entries do not reopen the list, except where noted below | index.html:1518, 2468 | done | editor/src/view.rs | `tests/ui.rs`: autocorrect_and_hint, spelling_and_folded |

### Suggestion list: contents

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L41 | Order of contexts: `\…cite…{`, `\ref`-like `{`, acronym/glossary commands `{`, `\begin{`, `\end{`, `\input\|include\|subfile{`, `\includegraphics{`, `\usepackage\|RequirePackage{`, other known arguments, `\command`, words. Only the text of the line before the caret counts | index.html:2218 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L42 | Commands: right after `\` (not after `\\`), at most 12; prefix match, from 2 letters also match in the middle. Catalogue copy verbatim: 179 general + 65 math commands with snippet and description; plus own commands and every command used in the project ("in project") | index.html:2189, 2253, 2386 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L43 | With only `\` typed: own commands first, then those that fit the place (math / text), then by use in the project | index.html:2399 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L44 | Order: exactly typed first, own commands (prefix, then use), fitting the place, prefix before middle match, used > 2 times, shorter name | index.html:2400 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L45 | Inside math: math commands first and structure/text commands hidden. "Inside math" = open `$`, `$$`, `\(`, `\[` in the current paragraph or an open equation/align/gather/multline/flalign/alignat/eqnarray/math/displaymath/dmath/subequations | index.html:2239, 2238, 2393 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L46 | Math command (195 names, copy verbatim) picked outside a formula is wrapped: `\alpha` → `$\alpha$`, caret before the closing `$` or in the first argument; shown as "α  → $…$" | index.html:2486, 2249 | done | lang/src/complete.rs `accept`, `env_snippet` | `cargo test -p rc-lang`: golden `suggestions` (978 acceptances, old code) |
| L47 | Own commands are described "yours: <definition, 40 characters>" or "your command"; accepted with one `{}` per argument, caret in the first | index.html:2394, 2396 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L48 | Accepting a command puts the caret at the snippet's mark (`\frac{\|}{}`, `\includegraphics[width=0.8\linewidth]{\|}`); if that is right after `{` or `[`, the matching list opens at once | index.html:2490, 2496 | done | lang/src/complete.rs `accept`, `env_snippet` | `cargo test -p rc-lang`: golden `suggestions` (978 acceptances, old code) |
| L49 | `\begin{`: 37 environments (copy verbatim), prefix match, at most 10; inside math the matrix/cases/aligned kind first. "environment" / "math environment" | index.html:2405, 2204 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L50 | Accepting an environment writes the name, closes the brace, adds the body template one level deeper and `\end{x}`; 17 templates copy verbatim (figure with [htbp], \centering, \includegraphics, \caption, \label{fig:}; table with booktabs tabular; lists with \item …); caret at the template's mark, list opens there (figure → images) | index.html:2205, 2473, 2483 | done | lang/src/complete.rs `accept`, `env_snippet` | `cargo test -p rc-lang`: golden `suggestions` (978 acceptances, old code) |
| L51 | `\end{`: open environments, innermost first, at most 6 | index.html:2407 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L52 | `\ref`-like (`ref eqref autoref cref Cref pageref nameref vref Vref labelcref namecref subref`, also after a comma): labels of the project, at most 12, containing the typed text, prefix matches first; described "figure · file.tex" by prefix (fig/abb, tab, eq, sec, chap, lst/code/listing, app) | index.html:2222, 2410 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L53 | Labels that fit the words before come first: `\eqref` or "Gleichung/Formel/Eq." → eq/eqn/gl, "Abbildung/Abb./Bild/Figure" → fig/abb, "Tabelle/Tab./Table" → tab/tbl, "Listing/Code/Quelltext" → lst/code/listing, "Kapitel/Abschnitt/Section" → sec/chap/ch/kap | index.html:2411 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L54 | `\…cite…{` (any command containing "cite", also after a comma and with options): bib keys containing the text, at most 40; prefix matches first, then by number in the bibliography; "first author year · title" | index.html:2408 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L55 | Citation numbers "[3]" in an accent column left of the key when the last build used a numeric style; keys without number keep the column empty | index.html:2104, 2455 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L56 | Acronyms/glossary (`\ac \acs \acl … \gls \Gls … \acrshort …`, list copy verbatim): at most 12, "short – long" | index.html:2223, 2403 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L57 | `\input{` `\include{` `\subfile{`: .tex files of the project without extension, except the main file, at most 10 | index.html:2418 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L58 | `\includegraphics{`: all png/jpg/jpeg/pdf/eps/svg of the project (not `build/`, not the main PDF), at most 60; name prefix, then name, then folder match, natural number order; written relative to the main file, shortened by `\graphicspath`; described "PNG · path" | index.html:2419, 2913 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L59 | `\usepackage{` (also after a comma): 61 package names (copy verbatim), prefix match, at most 10 | index.html:2426, 2213 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L60 | Accepted keys, files, labels, packages, `\end` names: closing `}` is added if neither `}` nor `,` follows, and the caret goes behind the brace | index.html:2487, 2491 | done | lang/src/complete.rs `accept`, `env_snippet` | `cargo test -p rc-lang`: golden `suggestions` (978 acceptances, old code) |
| L61 | Arguments of 50 commands and 14 environments (tables ARGS, ENVARGS, ARGV, KEYS, copy verbatim): colours, lengths, spaces, units, document classes and options, page styles, bibliography styles, languages, listing languages, TikZ libraries, counters, float placement, column types, positions, .bib and other files; at most 12 | index.html:2257, 2300, 2304 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L62 | Own colours (`\definecolor`, `\colorlet`) and counters (`\newcounter`) come first, marked "yours" | index.html:2340 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L63 | Key=value options (graphics, geometry, hyperref, listings, caption, class options): key names not used yet, "width=" opens the list of its values at once; "option" / "option = …" | index.html:2278, 2329, 2497 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L64 | Unit arguments complete the last `\unit` of a chain (`\kilo\gr\|`) | index.html:2322 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L65 | `\label{`: one ready name: fig:/tab:/eq:/lst: from the environment + up to 3 words of the caption (else image name), otherwise sec:/chap: + words of the last heading within 600 characters; lower case, umlauts as ae/oe/ue/ss, filler words and words ≤ 2 letters dropped, `-2`, `-3` … if taken | index.html:2346 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L66 | Words: from 2 letters (1 with Ctrl+Space), only at the end of a word, not in comments, math or naming arguments; at most 8: up to 4 project words by use ("in project"), then dictionary by frequency, then stems, shorter first; capital kept, German nouns capitalised. "Strah" → Strahlung, Strahlen, Strahl … (run) | index.html:2231, 2370 | done | lang/src/complete.rs | `cargo test -p rc-lang`: golden `suggestions` (473 texts, old code) |
| L67 | Accepting a word replaces the typed part and adds no space | index.html:2492 | done | lang/src/complete.rs `accept`, `env_snippet` | `cargo test -p rc-lang`: golden `suggestions` (978 acceptances, old code) |

### Project index

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L68 | Rebuilt 1.2 s after the last edit, after opening a project and after Settings; reads every .tex .bib .sty .cls of the project except the top-level `build/`; open files from memory | index.html:2100, 2121 | partly | lang/src/index.rs, service.rs `scan` | `cargo test -p rc-lang`: golden `project_index` (old code, neutral test project); `tests/service.rs` (real threads and files). The caller has to start it (1.2 s after an edit …) |
| L69 | Labels: `\label{…}` and `label=…` options (listings, minted, tcolorbox) outside comments | index.html:2149, 2150 | done | lang/src/index.rs | `cargo test -p rc-lang`: golden `project_index` (old code, neutral test project) |
| L70 | Citations: entries of all .bib files except @comment/@string/@preamble, with first author, year, title | index.html:2141 | done | lang/src/index.rs | `cargo test -p rc-lang`: golden `project_index` (old code, neutral test project) |
| L71 | Own commands from \newcommand, \renewcommand, \providecommand, \NewDocumentCommand family, \DeclareRobustCommand, \def/\gdef/\edef/\xdef, \DeclareMathOperator, \DeclarePairedDelimiter, \let; with argument count and whether they are math | index.html:2153 | done | lang/src/index.rs | `cargo test -p rc-lang`: golden `project_index` (old code, neutral test project). Better than old: `\providecommand` and argument lists with defaults (`m O{x} m`) are recognised, the old patterns missed them (`more_definitions`) |
| L72 | Acronyms from \newacronym, \acro, \DeclareAcronym, \newglossaryentry | index.html:2164 | done | lang/src/index.rs | `cargo test -p rc-lang`: golden `project_index` (old code, neutral test project) |
| L73 | Project words: words of ≥ 4 letters in the prose of .tex/.sty/.cls without commands, comments and naming arguments, with their count | index.html:2170 | done | lang/src/index.rs | `cargo test -p rc-lang`: golden `project_index` (old code, neutral test project) |
| L74 | `\graphicspath` is read from the main file first, then from the others; longest path wins | index.html:2132 | done | lang/src/index.rs | `cargo test -p rc-lang`: golden `project_index` (old code, neutral test project) |
| L75 | Citation numbers come from the last build: biblatex `.bbl` entry order, else `\bibcite` in `.aux`, else `\bibitem` order; none for author-year, alphabetic, verbose, APA and similar styles | index.html:2104 | done | lang/src/index.rs | `cargo test -p rc-lang`: golden `project_index` (old code, neutral test project) |

### Hover previews

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L76 | Card opens when the mouse rests 260 ms (no button pressed, suggestion list closed) on math, a reference/label, a citation or an image; one card at a time, unchanged while the mouse stays on the same target | index.html:6897, 6858 | done | editor/src/hover.rs, cards.rs | `tests/ui.rs`: hover_cards (after resting, closes on a key and on another line) with picture |
| L77 | Card: up to 560 px wide, up to 460 px or 70 % of the window high (scrolls), 12 px radius, text selectable, 0.14 s pop; 20 px below the pointer, above it if there is no room, 8 px from the window edges | index.html:720, 6852 | done | editor/src/hover.rs, cards.rs | `tests/ui.rs`: hover_cards (after resting, closes on a key and on another line) with picture |
| L78 | Closes on scrolling, on any key, when the mouse leaves editor and card, on a place without target; the mouse may move into the card | index.html:6851, 6901, 6899 | done | editor/src/hover.rs, cards.rs | `tests/ui.rs`: hover_cards (after resting, closes on a key and on another line) with picture |
| L79 | No preview in comments | index.html:6835 | done | lang/src/hover.rs `target` | `cargo test -p rc-lang`: golden `hover_targets` (every position of 3 files, old code) |
| L80 | Formula: `$…$`, `$$…$$`, `\(…\)`, `\[…\]`, equation, align, alignat, flalign, gather, multline, eqnarray, displaymath, math (also starred, over several lines) rendered as typeset math, offline, with the project's own macros; `\label`, `\nonumber`, `\notag` removed; errors in the formula never break the card | index.html:6649, 6640, 6635, 6623 | done | lang/src/hover.rs (RaTeX instead of KaTeX) | `cargo test -p rc-lang`: golden `hover_targets` (every position of 3 files, old code) for the source; `formulas`: 6 drawn formulas looked at. Drawing is not compared pixel by pixel with KaTeX; a command only one of the two knows looks different |
| L81 | A single or double `$` formula ends at a blank line (not treated as math then); a formula with empty content shows nothing | index.html:6666, 6847 | done | lang/src/hover.rs `target` | `cargo test -p rc-lang`: golden `hover_targets` (every position of 3 files, old code) |
| L82 | Hover on any `\…ref{…}`, `\label{…}` or `label=…` shows the label card; with several keys the one under the mouse | index.html:6833 | done | lang/src/hover.rs `target` | `cargo test -p rc-lang`: golden `hover_targets` (every position of 3 files, old code) |
| L83 | Label card head: kind and number ("Figure 3"), key, "page n" from the last build's .aux; below "file · line n"; undefined: "This label is not defined in the project." | index.html:6744, 6747 | done | lang/src/hover.rs, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code). Better than old: numbers in `\include`d files are found too (`included_numbers_and_changed_pictures`); `tests/ui.rs`: hover_cards with picture |
| L84 | Label in an equation: the rendered formula | index.html:6768 | done | lang/src/hover.rs, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code); `tests/ui.rs`: card_kinds with picture |
| L85 | Label in a figure/subfigure/wrapfigure/SCfigure: image and caption | index.html:6769 | partly | lang/src/hover.rs, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code); `tests/ui.rs`: card_kinds with picture (PNG, missing file). PDF pictures need the loader the app sets, not checked here |
| L86 | Label in a table/wraptable/longtable: caption and the first 6 rows as a grid, rules removed | index.html:6773 | done | lang/src/hover.rs, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code); `tests/ui.rs`: card_kinds with picture |
| L87 | Label in lstlisting/minted/verbatim: caption and the first 14 lines with line numbers (`firstnumber`); `\lstinputlisting`: caption and 14 lines of the file from `firstline`/`linerange` | index.html:6788, 6749 | partly | lang/src/hover.rs, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code); drawn by the editor, not looked at in a picture |
| L88 | Label after a heading (within 500 characters): "Section 2.1" and its title; otherwise only head and place | index.html:6795 | done | lang/src/hover.rs, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code); `tests/ui.rs`: card_kinds with picture |
| L89 | Captions and titles: inline math rendered, bold/italic/monospace kept, references as key, citations as [key], other commands removed | index.html:6675 | done | lang/src/hover.rs, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code); `tests/ui.rs`: card_kinds with picture |
| L90 | Files with "backup" in their name are searched last for a label | index.html:6696 | partly | lang/src/hover.rs, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code); drawn by the editor, not looked at in a picture |
| L91 | Citation card: type, key, year; title; up to 4 authors as "First Last" + "et al."; journal/book/publisher, vol., pp.; DOI or URL; .bib file. Unknown key: "Not found in the .bib files of this project." | index.html:6799, 6819 | done | lang/src/hover.rs, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code); `tests/ui.rs`: card_kinds with picture |
| L92 | Image card (`\includegraphics`): picture up to 280 px high on white; first page of a PDF; file looked up relative to the main file, `\graphicspath`, project and current file, with .pdf .png .jpg .jpeg .eps tried; "Image not found: …", "no preview for .eps", "Could not show …" | index.html:6721 | partly | lang/src/hover.rs `Previews::image`, editor/src/cards.rs | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code) for the lookup; `preview_worker` loads PNG and SVG. PDF pages need the loader set by the app; `tests/ui.rs`: card_kinds with picture (PNG, missing file). PDF pictures need the loader the app sets, not checked here |
| L93 | Image previews are cached until the app restarts (a changed image file keeps its old preview) | index.html:6720 | done | lang/src/hover.rs | Better than old: a changed file is loaded again when its card is built (`included_numbers_and_changed_pictures`) |
| L94 | Overleaf comment or change under the mouse has priority: author, age, text (up to 4), "Show in Review panel" | index.html:6864, 6120 | done | editor/src/hover.rs, app/src/panes.rs | card tested in rc-editor and rc-review-ui; the click on "Show in Review panel" in the app not tried |
| L95 | Compile error: resting 2 s on a red line (moves < 4 px still count as resting) shows "Error <message>" and the log excerpt, up to 4 errors, red bar at the left, above a card that is already open | index.html:6878, 6885, 6893 | done | app/src/panes.rs, editor/src/hover.rs | e2e hover (after 2 s, not before) |
| L96 | The error card stays while the mouse is on that line; gone on another line, on click, key, scroll or leaving; yellow lines show none | index.html:6861, 6879, 6896, tests/e2e-hover.js | done | app/src/panes.rs, editor/src/hover.rs | e2e hover (other line, click) |
| L97 | The same label/citation card (380 px wide) stands beside the suggestion list for the selected `\ref`/`\cite` entry, 6 px right of it, left if there is no room | index.html:6906, 724 | partly | lang/src/hover.rs `Previews::request` | `cargo test -p rc-lang`: golden `hover_cards` (46 cards, old code) for the content. Logic only; the visible part belongs to the editor/app crates and is not checked here |

### Grammar and style check (Claude Code)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L98 | Started by "✓ Grammar" in the footer, Ctrl+Shift+G or the editor menu; checks only the open file, never by itself | index.html:1753, 1880, 4331 | done | app/src/proj.rs, panes.rs | e2e claude (with a stand-in for Claude Code) |
| L99 | Messages: "Open a text file to check it", "The grammar check is still running", hint to install Claude Code if it is missing, "No text to check in …" | index.html:1753 | partly | lang/src/grammar.rs `start` | `cargo test -p rc-lang`: `grammar.rs` tests with a stand-in for the Claude CLI (never against the real one). "Open a text file" and the install hint: app crate |
| L100 | Text between `\begin{document}` and `\end{document}` (or all) in parts of up to 6000 characters, cut at a blank line if one lies more than 1500 characters in; parts without real words are left out; 3 parts at a time | index.html:1734, 1762 | done | lang/src/grammar.rs | `cargo test -p rc-lang`: golden `grammar_parts_and_anchors` (6 texts, old code) |
| L101 | Runs `claude -p --output-format json --model sonnet --tools "" --no-session-persistence --strict-mcp-config` in the project folder, prompt (copy verbatim) over stdin; answer is a JSON list of find/replace/why/kind | index.html:1724, 1741 | done | lang/src/grammar.rs | `cargo test -p rc-lang`: `grammar.rs` tests with a stand-in for the Claude CLI (never against the real one) |
| L102 | While running the button says "Checking…" | index.html:1760 | done | app/src/proj.rs, panes.rs | e2e claude (with a stand-in for Claude Code) |
| L103 | Suggestions are underlined wavy: style green #2fb37a, everything else blue #3b8bff | index.html:574, 604 | done | editor/src/view.rs | `tests/ui.rs`: marks (style colour) with picture |
| L104 | Result toast: "n suggestions — click an underlined word", "No mistakes found ✓", "(n parts could not be checked)", or "The grammar check failed — is Claude Code signed in?" | index.html:1778 | partly | lang/src/grammar.rs `message` | `cargo test -p rc-lang`: `grammar.rs` tests with a stand-in for the Claude CLI (never against the real one). Logic only; the visible part belongs to the editor/app crates and is not checked here |
| L105 | Caret in an underlined place: footer "✎ why → „replacement“ (click to apply)"; has priority over the spelling hint | index.html:1705 | partly | lang/src/grammar.rs `footer`, `menu` | `cargo test -p rc-lang`: `grammar.rs` tests with a stand-in for the Claude CLI (never against the real one). Logic only; the visible part belongs to the editor/app crates and is not checked here |
| L106 | Right-click there: "→ replacement" (or "(delete)"), the reason (disabled), "Ignore this suggestion" | index.html:1663 | partly | lang/src/grammar.rs `footer`, `menu` | `cargo test -p rc-lang`: `grammar.rs` tests with a stand-in for the Claude CLI (never against the real one). Logic only; the visible part belongs to the editor/app crates and is not checked here |
| L107 | Suggestions follow edits: found again by their text up to 3000 characters away, otherwise dropped; kept per file while the project is open, not saved | index.html:1781 | partly | lang/src/grammar.rs `validate` | `cargo test -p rc-lang`: golden `grammar_parts_and_anchors` (3 texts, old code). Keeping the list per file: caller |
| L108 | Applying checks the text again, replaces it as one undoable edit and removes the underline | index.html:1876 | done | editor/src/view.rs `apply_grammar` | `tests/ui.rs`: marks |

## Files, buffers, saving, file tree

Paths are relative to the project folder and use `/`. "Toast" = message at the bottom, visible 2.4 s.

### Typing, dirty state, saving

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F01 | Every input updates the buffer text; `dirty` = text differs from `saved` (last text read from or written to disk). Undoing back to the saved text clears the dirty state. | index.html:2509 | done | app/src/proj.rs, project/src/docs.rs, rc-text | unit tests of rc-project and rc-text, e2e extern, save |
| F02 | Footer shows `Unsaved…` while the open text file is dirty, `Saved` otherwise, empty for images/PDF/binary or when no file is open. | index.html:2509, index.html:2604 | done | app/src/proj.rs `changed`, `poll` | e2e save |
| F03 | Autosave: 250 ms after the last keystroke all dirty buffers are saved (timer restarts on each keystroke). While an Overleaf sync runs, saving is postponed and retried every 250 ms. | index.html:2510 | done | app/src/proj.rs `changed`, `poll` | e2e save |
| F04 | After an autosave, auto-compile is scheduled if the Auto switch is on. | index.html:2510 | done | app/src/proj.rs `changed`, `poll` | e2e save |
| F05 | "Typing" means a keystroke within the last 350 ms (`TYPE_GAP`); expensive PDF work waits for such a gap, polled every 50 ms, at most 3000 ms. | index.html:2506, index.html:2508 | done | app/src/proj.rs, tex/src | typing pause goes to the compiler and the PDF; written after the old code, not tried |
| F06 | Saving writes every dirty text buffer of the project (not only the visible file), one after another, UTF-8. | index.html:2604 | done | app/src/proj.rs `changed`, `poll` | e2e save |
| F07 | Before each write the file is re-read; if the disk differs from `saved` it is merged first (three-way), then the merged text is written. Changes by others are never overwritten. | index.html:2604 | done | project/src/files.rs `save` | `crates/project/tests/save.rs` (real files): merging_while_typing; `crates/project/tests/outside.rs`: writes of another program between compare and save, many rounds, LF and CRLF. Windows: file locked for others from compare to write; elsewhere a gap of microseconds remains |
| F08 | After the write `saved` = exactly the text that was written; if the user typed meanwhile the buffer stays dirty. | index.html:2604 | done | project/src/docs.rs | `crates/project/tests/save.rs` (real files): merging_while_typing |
| F09 | Write error: toast `Could not save <file>: <message>`; buffer stays dirty, other files are still saved. | index.html:2604 | done | project/src/docs.rs `DocNote::SaveFailed` | `crates/project/tests/save.rs` (real files): failed_saves_keep_the_text_and_latin1_survives |
| F10 | Known weakness to fix in the port: closing a tab whose save failed (or was postponed by an Overleaf sync) drops the unsaved text. | index.html:2885 | done | app/src/proj.rs `poll`, `closing` | better than old: the tab stays open until its text is on the disk |
| F11 | All save and disk-check operations run through one serial queue (`diskLock`), so a read never overlaps a write; an error in one does not block the queue. | index.html:2583 | done | project/src/files.rs, core/src/fsio.rs | `crates/project/tests/save.rs` (real files): saving_never_empties_a_file. Better: also written through a temporary file, never truncated |
| F12 | Explicit flush (switch file, compile, move, close, project switch, update, Overleaf sync, app close) cancels the 250 ms timer and saves immediately. | index.html:2603 | done | app/src/proj.rs | e2e save, window |
| F13 | Line endings: a file is loaded as is; the text area normalises CRLF/CR to LF for editing. Change marks compare with LF-normalised texts. | index.html:2622 | done | project/src/files.rs `decode`, `encode` | `crates/project/tests/save.rs` (real files). Line endings, BOM and Latin-1 are kept on saving |

### External changes: detection and merge

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F14 | Reading for a check: if the text equals `saved`, done. Otherwise wait 60 ms and re-read, then every 120 ms (max 8 reads) until two consecutive reads are equal and non-empty (half-written files are not taken). | index.html:2586 | done | project/src/files.rs | `crates/project/tests/save.rs` (real files): emptied_for_good_keeps_the_text, outside_changes_show_and_are_marked |
| F15 | A file that suddenly is empty while `saved` was not is never taken over; one toast `<file> was emptied outside Cortex — your text is kept in the editor` (once until the file has content again). | index.html:2586 | done | project/src/docs.rs `DocNote::Emptied` | `crates/project/tests/save.rs` (real files): emptied_for_good_keeps_the_text |
| F16 | If the buffer has no own edits, the disk text replaces it; if disk equals the base or the own text, nothing happens. | index.html:2540 | done | project/src/docs.rs | `crates/project/tests/save.rs` (real files): outside_changes_show_and_are_marked |
| F17 | Own edits plus outside edits: line-based three-way merge (base = `saved`). Non-overlapping hunks of both sides are kept. | index.html:2540 | done | project/src/docs.rs, rc-text `merge3` | `crates/project/tests/save.rs` (real files): merging_while_typing; tests/outside.rs. New: own text also survives when the other program had read the file before our last save |
| F18 | Both sides only inserted at the same place: both are kept, the outside lines first, then the own lines. | index.html:2553 | done | rc-text `merge3` | tests of rc-text |
| F19 | Both sides changed the same lines: the outside version wins, the own lines are copied to the clipboard (several places joined by `…` lines) and a toast says `<who> changed lines in <file> that you were editing — its version was kept, your lines are in the clipboard (Ctrl+V)`. | index.html:2572 | partly | app/src/proj.rs `notes` | merge in unit tests; the copy in the clipboard written after the old code, not tried |
| F20 | When new text is put into the open file, caret, selection and scroll position are kept: positions before the common prefix stay, after the common suffix shift, in between are clamped. | index.html:2561 | done | rc-text `set_text` | e2e extern |
| F21 | In Review mode (Overleaf) outside changes are recorded as suggestions too. | index.html:2572 | done | review-ui/src | see the Overleaf tables |
| F22 | Polling every 1000 ms: open clean text files are checked by mtime only; the file is read only when the mtime is new. | index.html:2682, index.html:2704 | done | project/src/files.rs | `crates/project/tests/save.rs` (real files): visible in less than 1.5 s and never written to the file; tests/outside.rs: a change with the time stamp of our own save is seen too |
| F23 | Every third poll (3 s) also the `.tex/.bib/…` project files that are not open are checked by mtime; a changed one is reported by toast and its old text is remembered. | index.html:2693 | partly | project/src/docs.rs, app/src/proj.rs | unit tests of rc-project; not skipped while the window is hidden |
| F24 | Polling is skipped while: no project, window hidden, Overleaf sync, editor read-only, or typing (< 350 ms). It stops when the project changes during the check. | index.html:2682 | partly | project/src/docs.rs, app/src/proj.rs | unit tests of rc-project; not skipped while the window is hidden |
| F25 | Window gets focus: all open text files are checked at once (unless an Overleaf sync runs). | index.html:4863 | partly | project/src/docs.rs, app/src/proj.rs | unit tests of rc-project; not skipped while the window is hidden |
| F26 | Outside change found: project scan is scheduled (1200 ms) and, if Auto is on and Claude is not busy, an auto-compile. If merging left own edits, the merged text is saved. | index.html:2701, index.html:2594 | done | app/src/proj.rs `notes` | e2e extern; author "Claude": written after the old code, not tried |
| F27 | Author name in messages: `Claude` while the Claude chat is working, otherwise `Another program`. | index.html:2657 | done | app/src/proj.rs `notes` | e2e extern; author "Claude": written after the old code, not tried |

### Marks for outside changes

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F28 | Toast `<who> changed <file> (line N) — marked until you click there` (first changed line; no line number for files that are not open). | index.html:2657 | done | app/src/proj.rs `notes` | e2e extern; author "Claude": written after the old code, not tried |
| F29 | Changed words are marked with an orange background (rgba(217,119,87,.26) light / .36 dark). With equal line counts only the changed part of a line, extended to whole words (letters/digits), is marked. | index.html:2638, index.html:581 | done | app/src/proj.rs, project/src/docs.rs, rc-text | unit tests of rc-project and rc-text, e2e extern, save |
| F30 | Added lines or blocks with a different number of lines are marked as whole lines. | index.html:2638 | done | app/src/proj.rs, project/src/docs.rs, rc-text | unit tests of rc-project and rc-text, e2e extern, save |
| F31 | Deleted text: the line now at that place gets a 2 px dotted orange underline instead of a background. | index.html:2638, index.html:582 | done | app/src/proj.rs, project/src/docs.rs, rc-text | unit tests of rc-project and rc-text, e2e extern, save |
| F32 | A click into a line of a changed place removes all marks of that change group (also its other lines); a click elsewhere keeps them. | index.html:2674 | done | app/src/proj.rs, rc-text | unit tests of rc-text, e2e extern |
| F33 | Marks move along with own typing before them; editing inside a marked place removes its mark. | index.html:2631, index.html:2625 | done | app/src/proj.rs, rc-text | unit tests of rc-text, e2e extern |
| F34 | Marks belong to the file (buffer) and are kept when switching tabs; they are drawn only, never written into the file, the copied text or Overleaf. Own saves are never marked. | index.html:2621 | done | app/src/proj.rs, project/src/docs.rs, rc-text | unit tests of rc-project and rc-text, e2e extern, save |
| F35 | A file changed while it was not open shows its marks as soon as it is opened. | index.html:2659 | done | app/src/proj.rs, project/src/docs.rs, rc-text | unit tests of rc-project and rc-text, e2e extern, save |

### File tree

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F36 | Tree order: folders first, then files, each sorted by name with natural number order; max depth 7 levels (depth 0–6). | index.html:2705 | done | project/src/tree.rs | unit tests in project/src/tree.rs |
| F37 | Hidden in the tree: names starting with `.`; the top-level `build` folder unless "Show build folder" is on; LaTeX by-products (`aux log out toc lof lot fls fdb_latexmk synctex.gz synctex bbl blg bcf run.xml nav snm vrb xdv fmt`) outside `build`. | index.html:2705, index.html:873 | done | project/src/tree.rs | unit tests in project/src/tree.rs |
| F38 | Row: 14 px indentation per level (+6 px), arrow for folders (rotates 90° when open), icon, name with ellipsis, min height 28 px, radius 9 px. | index.html:2727, index.html:158 | done | app/src/files.rs | e2e files, tabs; pictures beside the old app |
| F39 | Icon colours: `.tex` #14b8a6, `.bib` #e0a30b, images (png jpg jpeg gif svg webp) #3b82f6 with an image icon, everything else grey. | index.html:170, index.html:2727 | done | app/src/files.rs | e2e files, tabs; pictures beside the old app |
| F40 | The main document has the badge `MAIN` (accent colour). | index.html:2727 | done | app/src/files.rs | e2e files, tabs; pictures beside the old app |
| F41 | The open file (or last clicked folder) is highlighted with selection background and a 3 px accent bar on the left. | index.html:160, index.html:2727 | done | app/src/files.rs | e2e files, tabs; pictures beside the old app |
| F42 | Hover: row background, 2 px shift to the right, and action buttons appear: star `Set as main document` (only .tex that is not main), pencil `Rename`, bin `Move to Trash`. | index.html:2727, index.html:165 | done | app/src/files.rs | e2e files, tabs; pictures beside the old app |
| F43 | Tooltips on rows: images/PDF `Drag into the editor to insert it as a figure`, .tex `Drag into the editor to insert \input`. | index.html:2727 | done | app/src/files.rs | e2e menus (picture) |
| F44 | Empty states: `Empty project`; without a project `Open or create a project`. | index.html:2727 | partly | app/src/files.rs | written after the old code, not tried |
| F45 | Click on a folder toggles it and makes it the target for new files/uploads; newly shown rows (max 30) fade in one after the other, 14 ms apart. | index.html:2738 | done | app/src/files.rs | e2e files, tabs; pictures beside the old app |
| F46 | Click on a file opens it; its folder becomes the target for new files (root = project root). | index.html:2738 | done | app/src/files.rs | e2e files, tabs; pictures beside the old app |
| F47 | Star: sets the main document, writes `main` to `.cortex.json`, toast `<file> is now the main document`, recompiles. | index.html:2743 | done | app/src/proj.rs | e2e files |
| F48 | Expanded folders are kept while the project is open; on opening a project the main file's folder and top-level `sections`/`chapters` are expanded. | index.html:3903 | done | app/src/proj.rs `finish_restore` | e2e tabs |
| F49 | Scroll position of the tree and the outline is kept while the panel is hidden. | index.html:4646 | partly | app/src/files.rs | written after the old code, not tried |
| F50 | Hint box below the tree: `Drop files here · drag images into the editor` (dashed border). | index.html:772 | partly | app/src/files.rs | written after the old code, not tried; hint box in the pictures |
| F51 | File panel buttons: Hide sidebar, New file, New folder, Upload files, Show project folder, Refresh. Without a project new/upload/show do nothing. | index.html:764, index.html:3085, index.html:3090 | done | app/src/files.rs | new folder in e2e files; the native dialog of "Upload files" written after the old code, not tried |
| F52 | `Show project folder` opens Explorer with the main file selected. | index.html:3089 | partly | app/src/files.rs | written after the old code, not tried; hint box in the pictures |

### Drag & drop in the tree

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F53 | Dragging a row inside the tree moves the file/folder: target is the folder row under the mouse, the folder of a file row, or the root for empty space. | index.html:3093 | done | app/src/files.rs | e2e files (move), unit tests of `drop_ok` |
| F54 | Valid target gets a 2 px dashed accent outline (folder row or whole tree); dropping into the same folder, onto itself or into its own child is refused (no-drop cursor). | index.html:3097, index.html:161 | done | app/src/files.rs | e2e files (move), unit tests of `drop_ok` |
| F55 | Files dropped from Explorer are copied into the folder row under the mouse, else into the current target folder; the folder row is outlined while hovering. | index.html:3118 | partly | app/src/panes.rs, files.rs | the way into the project is tested through `import`; dropping from a real Explorer window not tried |
| F56 | Dragging a file from the tree into the editor inserts at the drop position: images/pdf/eps open the figure dialog, `.tex` becomes `\input{path without .tex}`, other files their path (relative to the main file). | index.html:2897, index.html:2923 | done | app/src/panes.rs `drag` | e2e figure, split |
| F57 | Dragging also works from one project's tree into the other project's editor in side-by-side view (the path travels in the text). | index.html:2896 | done | app/src/panes.rs `drag` | e2e figure, split |
| F58 | A tree file can be dropped on the Claude panel (terminal: path is typed; chat: attached). | index.html:5527 | done | app/src/panes.rs, claude-ui | attach is tested in rc-claude-ui; the drop itself written after the old code, not tried |

### Opening files and buffers

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F59 | Text files: `tex bib sty cls txt md bst bbx cbx csv dat json tikz ltx dtx ins cfg def latexmkrc gitignore yml yaml py m lua` and files without extension; all others are image, pdf or binary. | index.html:2751, index.html:871 | done | app/src/proj.rs | e2e restore, tabs |
| F60 | Unreadable file: toast `Cannot open <file>: <message>`, no tab is opened. | index.html:2751 | done | app/src/proj.rs | e2e restore, tabs |
| F61 | Opening a file saves dirty buffers first, stores caret, selection and scroll of the previous file, adds a tab at the end if new, and restores the target's caret, selection and scroll. | index.html:2791 | done | app/src/proj.rs | e2e restore, tabs |
| F62 | Opening gives the editor keyboard focus and marks the caret line; footer shows `<project> / <path>`. Tab contents fade in when the shown file changes. | index.html:2800 | done | app/src/proj.rs | e2e restore, tabs |
| F63 | Images (png jpg jpeg gif svg webp) are shown centred, scaled down to fit, white background, radius 10 px; no "Show in PDF" button. | index.html:2812, index.html:260 | done | app/src/panes.rs | e2e tabs |
| F64 | PDFs from the tree open as an editor tab with a full PDF viewer of their own (selection, zoom, links), kept alive while the tab is open. | index.html:2820 | done | app/src/panes.rs, pdfview/src | e2e pdf (reference tab, F5), files; reload after a changed file written after the old code, not tried |
| F65 | Such a PDF is reloaded when its tab is shown again and the mtime changed (e.g. build PDF after a compile). | index.html:2822 | done | app/src/panes.rs, pdfview/src | e2e pdf (reference tab, F5), files; reload after a changed file written after the old code, not tried |
| F66 | PDF cannot be read/opened: message `<file> could not be read.` or `could not be opened as a PDF (it may be damaged or still being written).` with buttons `Try again` and `Open in default app`. | index.html:2829 | partly | pdfview/src | written after the old code, not tried |
| F67 | Other binary files: `<file> is not a text file and can't be edited here.` with button `Open in default app`. | index.html:2814 | done | app/src/panes.rs | e2e files |
| F68 | No open file: empty, disabled editor and `—` as path. | index.html:2800 | done | app/src/panes.rs | e2e tabs |

### Remembered tabs per project

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F69 | Per project: open tabs, order, active tab, caret/selection and scroll of each text file are stored in the settings, 150 ms after every tab change, every 5 s, and on exit; written only when something changed. | index.html:2761, index.html:2789 | done | app/src/proj.rs `remember_tabs`, `finish_restore` | e2e restore, save |
| F70 | On opening a project the tabs come back in the same order; missing files are skipped silently, caret is clamped to the text length. | index.html:2776 | done | app/src/proj.rs `remember_tabs`, `finish_restore` | e2e restore, save |
| F71 | If the active file is missing the last restored tab is opened, without any tab the main document. Closing all tabs removes the memory. | index.html:2776, index.html:2773 | done | app/src/proj.rs `remember_tabs`, `finish_restore` | e2e restore, save |

### New, rename, move, delete, import

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F72 | New file/folder dialog: subtitle `Inside “folder”` or `In the project root`; placeholders `chapters/new-section.tex` / `figures`. Sub-paths are allowed, missing folders are created, leading `/` removed. | index.html:2988 | done | app/src/dlg.rs, project/src/ops.rs | e2e files, unit tests of rc-project |
| F73 | New `.tex` files start with `% <path>` and an empty line, others are empty; the file is opened, its folders expanded. Existing file: toast `That file already exists`. | index.html:2988 | done | app/src/dlg.rs, project/src/ops.rs | e2e files, unit tests of rc-project |
| F74 | Rename dialog has the current name preselected; empty or unchanged name does nothing. | index.html:3007 | done | app/src/dlg.rs, project/src/ops.rs | e2e files, unit tests of rc-project |
| F75 | Move/rename: refused into itself (`A folder cannot be moved into itself`) or if the target exists (`“…” already exists – nothing was moved`); target folders are created. | index.html:3013 | done | project/src/ops.rs `move_path` | unit tests in project/src/ops.rs |
| F76 | Move/rename: dirty files are saved first; open tabs, the active file, expanded folders and the main document (`.cortex.json`) follow the new path. | index.html:3013 | done | app/src/dlg.rs, project/src/ops.rs | e2e files, unit tests of rc-project |
| F77 | References are updated after a move: `{old}` or `,old` → new in all project .tex files, with and without extension, folder prefixes, and the short form via `\graphicspath`. Toast `Updated N reference(s) to the moved file`. | index.html:3039 | done | app/src/dlg.rs, project/src/ops.rs | e2e files, unit tests of rc-project |
| F78 | References are not touched when the main file itself moved. | index.html:3030 | done | project/src/ops.rs `move_path` | unit tests in project/src/ops.rs |
| F79 | Delete asks `Move to Trash?` – `“<path>” (and everything inside it) will be moved to the Trash. You can restore it from there.`; uses the Windows Recycle Bin, closes affected tabs. | index.html:3061 | done | app/src/dlg.rs, project/src/ops.rs | e2e files, unit tests of rc-project |
| F80 | The main document cannot be deleted: toast `This is the main document — set another main file first.` A folder that contains it is not protected. | index.html:3061 | done | project/src/ops.rs `can_delete` | unit tests in project/src/ops.rs: main_document_is_protected. Old bug not copied: a folder that contains it is protected too |
| F81 | Upload button (multi-select) and Explorer drop copy files into the target folder, overwriting files with the same name; toast `N file(s) added to <folder>`. | index.html:3074 | done | app/src/proj.rs `import`, project/src/ops.rs | better than old: asks before a file of the same name is replaced; unit tests |
| F82 | Duplicate: creates `<name>-copy.ext`, then `-copy2`, `-copy3` …; toast `Created <path>`. | index.html:4870 | done | project/src/ops.rs `duplicate` | unit tests in project/src/ops.rs |
| F83 | While an Overleaf sync runs, new/rename/move/delete/import are refused: `Overleaf sync is running – please wait`. | index.html:2988 | partly | app/src/proj.rs `syncing` | written after the old code, not tried |

### Insert figure dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F84 | Opens after dropping an image/pdf/eps; extra-wide dialog (940 px), left the fields, right a live preview. | index.html:2929 | done | dialogs/src/figure.rs, app/src/dlg.rs | e2e figure, unit tests of rc-dialogs |
| F85 | Size: slider 10–100 % step 5 coupled with a number field 5–100; default 80, last used value remembered (`figW`). Written as `0.8\textwidth` without trailing zeros, 100 % as `\textwidth`. | index.html:2929, index.html:2958 | done | dialogs/src/figure.rs, app/src/dlg.rs | e2e figure, unit tests of rc-dialogs |
| F86 | Label: checkbox (on), prefilled `fig:<file name in lower case, other characters → ->`; `fig:` is added if missing. | index.html:2932 | done | dialogs/src/figure.rs, app/src/dlg.rs | e2e figure, unit tests of rc-dialogs |
| F87 | Caption: checkbox (on), prefilled `Caption belongs here...` selected and focused after 50 ms; line breaks become spaces. | index.html:2929 | done | dialogs/src/figure.rs, app/src/dlg.rs | e2e figure, unit tests of rc-dialogs |
| F88 | Position: `Exactly here [H]`, `Best position [htbp]`, `Top of the page [t]`; default H if the `float` package is loaded (open files, main file or preamble.tex), else htbp. | index.html:2934 | done | dialogs/src/figure.rs, app/src/dlg.rs | e2e figure, unit tests of rc-dialogs |
| F89 | Preview shows the image or page 1 of a PDF at the chosen width with the note `N % of the text width`; svg/eps: `No preview for this file type`. Below the fields the LaTeX code is shown live. | index.html:2929 | done | dialogs/src/figure.rs, app/src/dlg.rs | e2e figure, unit tests of rc-dialogs |
| F90 | Path in `\includegraphics` is relative to the main file, shortened by the longest matching `\graphicspath` entry. | index.html:2913, index.html:2917 | done | project/src/ops.rs `graphics_ref` | unit tests in project/src/ops.rs |
| F91 | Insert puts the figure block on its own lines with the current indentation, selects the caption text, toast `Figure inserted`; Cancel returns the caret to the drop position. | index.html:2977 | done | dialogs/src/figure.rs, app/src/dlg.rs | e2e figure, unit tests of rc-dialogs |
| F92 | Generated block: `\begin{figure}[pos]`, `\centering`, `\includegraphics[width=…]{…}`, optional `\caption`, optional `\label`, `\end{figure}`; inner lines indented by 2 spaces. | index.html:2955 | done | dialogs/src/figure.rs, app/src/dlg.rs | e2e figure, unit tests of rc-dialogs |

## Compile, log and issues

Note for rustyCortex: the output folder `build` is fixed in the commands below; the port must use a different folder name that cannot clash (see safety limits). Commands run in the main file's folder.

### Triggers

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C01 | Manual compile: Recompile button, Ctrl+S, Ctrl+Enter, context menus, PDF window. All dirty files are saved first. | index.html:3221, index.html:4313 | done | app/src/comp.rs, proj.rs | e2e app, save, settings, files |
| C02 | Auto-compile after typing: total wait = auto-compile delay (default 400 ms, setting 200–3000), i.e. 250 ms save + remainder; every keystroke restarts it. | index.html:2511 | done | app/src/comp.rs, proj.rs | e2e app, save, settings, files |
| C03 | Slow documents: if the last run took more than 2000 ms, the wait is at least 30 % of it, capped at 2000 ms. | index.html:2516 | done | app/src/comp.rs, proj.rs | e2e app, save, settings, files |
| C04 | Unfinished line: auto-compile waits 5000 ms of idle time instead while the caret line is unfinished. | index.html:2517 | done | app/src/comp.rs `unfinished` | unit test `half_typed_lines` |
| C05 | Unfinished means (comment part ignored, editor focused): a lone `\` at the line end, a command that needs an argument at the line end (e.g. `\section`, `\cite`, own commands), an open `{`, or an odd number of `$` (`$$` ignored). Finished: `\item`, `a \\`. | index.html:2521 | done | app/src/comp.rs `unfinished` | unit test `half_typed_lines` |
| C06 | Turning the Auto switch on compiles at once; its state is saved (default on). | index.html:4316 | done | app/src/comp.rs, proj.rs | e2e app, save, settings, files |
| C07 | Opening a project compiles automatically (after the Overleaf fetch if linked), also when Auto is off. | index.html:3914 | done | app/src/comp.rs, proj.rs | e2e app, save, settings, files |
| C08 | Also compiled: after "Set as main document", after saving Settings (project open), after outside changes (Auto on, Claude not busy). | index.html:2743, index.html:4275, index.html:2701 | done | app/src/comp.rs, proj.rs | e2e app, save, settings, files |
| C09 | Only one run at a time: a request during a run is remembered and starts one more run 30 ms after the current one; if Auto is on and the user is typing, the normal delay is used. The remembered run is never a clean build. | index.html:3225, index.html:3351 | done | app/src/comp.rs, tex/src/compile.rs | unit tests of rc-tex |
| C10 | A pending request stops further passes of the running compile. | index.html:3301 | done | tex/src/compile.rs `fast` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): requests_during_a_run |
| C11 | No compile while an Overleaf merge is unresolved: status `Overleaf: resolve conflicts first`. | index.html:3223 | partly | app/src/comp.rs `comp_tick` | written after the old code, not tried |
| C12 | Opening another project kills the running TeX process and discards its results. | index.html:3853, index.html:3228 | done | app/src/comp.rs, tex/src/compile.rs | unit tests of rc-tex |

### Engine and commands

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C13 | Compiler: per project (`engine` in `.cortex.json`), else the default setting: pdflatex, xelatex or lualatex. | index.html:937 | partly | tex/src/compile.rs `CompileRequest::with` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): other_engines (xelatex, lualatex).Settings side: app |
| C14 | Compile flags: `-interaction=nonstopmode -file-line-error -synctex=1 -output-directory=build <main.tex>`. | index.html:3130 | done | tex/src/compile.rs `pass` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): all tests; the output folder is outside the project. |
| C15 | The TeX bin folder from Settings is put in front of PATH for every external program. | index.html:898 | partly | tex/src/tools.rs `tex_command` | no test with a real second TeX folder |
| C16 | Output goes to `build/` next to the main document; project subfolders are mirrored inside it (needed for `\include`), created only when the folder structure changed. | index.html:3131, index.html:3126 | done | tex/src/compile.rs `dirs` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): bibtex_includes_and_places (`\include` below a subfolder); project folder compared before and after. |
| C17 | Mode `latexmk`: `latexmk -pdf\|-xelatex\|-lualatex -f -interaction=nonstopmode -file-line-error -synctex=1 -outdir=build`. | index.html:3241 | done | tex/src/compile.rs `latexmk` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): other_engines, pdfLaTeX only. |
| C18 | Timeouts (process is killed, run continues as failed): 180 s per pass/biber/bibtex/latexmk, 240 s for precompiling the preamble. | index.html:903, index.html:3165 | partly | tex/src/compile.rs, core/src/proc.rs | limits are set, but the stop at the limit uses the same kill as C12, which is not confirmed |

### Fast mode (default)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C19 | Precompiled preamble (pdflatex only): the part before `\begin{document}` or `\endofdump` is dumped with `mylatexformat` into `build/cortex-fmt.fmt`; status `Precompiling preamble…`. | index.html:3160, index.html:3144 | done | tex/src/compile.rs `build_format` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): sample_first_and_following_compiles. |
| C20 | The format is rebuilt when its key changes: preamble without comments, content of files it inputs, mtime of `.sty/.cls` in the project root, engine and main file. Key is kept in `build/.cortex-fmtkey`. | index.html:3157 | done | tex/src/compile.rs `format_key` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): sample_first_and_following_compiles (preamble edit). Better than before: contents instead of mtime, and every project file the preamble read. |
| C21 | A format with errors (exit code, `! ` in its log, missing file) is deleted and never used; the same preamble is not tried again, compile runs normally with a note in the raw log. | index.html:3170 | done | tex/src/compile.rs `build_format` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): broken_preamble_and_errors. |
| C22 | `mylatexformat` not installed: note in the log and no further attempts until Settings are saved, a clean build or another project. | index.html:3173 | partly | tex/src/compile.rs `build_format` | not tested: mylatexformat is installed here |
| C23 | Format file rejected by TeX (other version): falls back to a plain pass in the same run. | index.html:3284 | partly | tex/src/compile.rs `fast` | not tested with a format of another TeX version |
| C24 | Raw log note `Preamble precompiled in N.N s`. | index.html:3178 | done | tex/src/compile.rs `build_format` | by reading only |
| C25 | Fast file lookup (pdflatex): the first pass uses `-recorder`; all TeX folders outside the project are remembered in `build/.cortex-kpse.json` (max 400) and later passes search only those (`TEXMFDBS={}`), which saves about 0.65 s per start on Windows. | index.html:3203, index.html:925 | done | tex/src/compile.rs `pass`, `learn` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): sample_first_and_following_compiles. The gain on Windows is not measured here. |
| C26 | If a file is missing in the fast lookup, the pass is repeated once with the full TeX database; a file missing there too is a real error and not retried again. | index.html:3272 | done | tex/src/compile.rs `pass` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): missing_files_use_the_full_database_once. |
| C27 | Fast lookup is skipped on Windows when the folder list is longer than 5000 characters. | index.html:929 | done | tex/src/compile.rs `pass` | changed on purpose: limit 30000 characters (environment variable instead of command line). Not tried on Windows |
| C28 | Self-healing: no PDF or fatal error → intermediate files (`aux toc lof lot lol out nav snm bcf run.xml fls`, plus `bbl` if the error is in it) are deleted and the pass is repeated once; skipped if the previous run also failed, unless the error is inside such a file. | index.html:3287, index.html:3185 | done | tex/src/compile.rs `fast`, `clean_aux` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): poisoned_toc_heals. |
| C29 | After the first pass the PDF is shown at once, further passes update it. | index.html:3298 | partly | tex/src/compile.rs `show_pdf` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): PDF event after each pass. Logic only; the visible part is the app's and not checked here. |
| C30 | Up to 4 extra passes, only while hashes of `.aux .toc .lof .lot .out .nav .snm .bbl` change or the bibliography must run. | index.html:3301, index.html:3183 | done | tex/src/compile.rs `fast` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): sample_first_and_following_compiles. |
| C31 | Biber runs when a complete `.bcf` changed, `.bbl` is missing, the log asks to rerun Biber, or the contents of the project's `.bib` files changed. Status `Bibliography (biber)…`. | index.html:3306 | done | tex/src/compile.rs `fast` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): sample_first_and_following_compiles, bibtex_includes_and_places (names with spaces and umlauts). New: remembered across restarts. |
| C32 | BibTeX runs when there is `\bibdata` in the `.aux` (no `.bcf`) and citations, style or `.bib` contents changed; run inside `build` with `BIBINPUTS=..`. Status `Bibliography (bibtex)…`. | index.html:3310 | done | tex/src/compile.rs `fast`, `copy_bibs` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): bibtex_includes_and_places. |
| C33 | Repeat passes show status `Updating references…`. | index.html:3316 | done | tex/src/compile.rs `fast` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): sample_first_and_following_compiles. |
| C34 | Clean build (button `Clean`, menus): moves `build` to the Recycle Bin (fallback: deletes its files), forgets format, bibliography state and file list, then compiles. | index.html:3235 | done | tex/src/compile.rs, app/src/comp.rs | `crates/tex/tests/compile.rs` (real TeX); status text in e2e app, settings; the Clean button written after the old code, not tried |

### Status display

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C35 | States of the status pill: grey `Idle`/`Ready`, `run` accent dot pulsing (1 s) with glow, `ok` green, `warn` yellow, `err` red dot plus red tinted pill. The project tab gets the same state. | index.html:3121, index.html:57 | done | app/src/topbar.rs, strip.rs | pictures beside the old app (e2e hover, synctex); the turning ring while it compiles only seen as single pictures |
| C36 | Texts: `Compiling…`, `Compiled in 1.2 s`, `Compiled · 1.2 s · N warning(s)`, `N error(s) · 1.2 s`, `No PDF — <first error>` or `No PDF produced`, `Compile failed`. | index.html:3342, index.html:3336, index.html:3346 | done | tex/src/compile.rs, app/src/comp.rs | `crates/tex/tests/compile.rs` (real TeX); status text in e2e app, settings; the Clean button written after the old code, not tried |
| C37 | The shown time excludes the wait for a typing pause before showing the PDF. | index.html:3327 | done | tex/src/compile.rs `run` | by design: the compile thread never waits for a typing pause |
| C38 | Boxes (over/underfull) are not counted as warnings in the status. | index.html:3330 | done | tex/src/compile.rs `warnings` | unit tests in tex/src/log.rs |
| C39 | No PDF: the log panel opens by itself on the Issues tab and the full reason is the tooltip of the status. | index.html:3338 | done | app/src/comp.rs | e2e more |
| C40 | While compiling the Recompile button has a rotating neon ring (1.3 s), pulsing glow (1.6 s) and a spinning icon (0.9 s); static with reduced motion. | index.html:713, index.html:712 | done | app/src/topbar.rs, strip.rs | pictures beside the old app (e2e hover, synctex); the turning ring while it compiles only seen as single pictures |

### TeX check

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C41 | On start and after a run without PDF (while no working TeX is known) the tools are checked silently: pdflatex, mylatexformat, biber, latexmk, synctex, 20 s each. | index.html:4292, index.html:3344 | done | tex/src/tools.rs, app/src/comp.rs | unit tests of rc-tex |
| C42 | If pdflatex is missing, a banner in the PDF pane says `No TeX installation found. Install MiKTeX or TeX Live (or set the TeX bin folder in Settings), then recompile.`; it disappears once found. | index.html:4304 | partly | app/src/comp.rs, panes.rs | logic in unit tests of rc-tex; the panel and the banner written after the old code, not tried |

### Log and issues panel

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C43 | Log panel slides up from the bottom of the PDF pane (46 % height, 8 px margin, radius 14 px); toggled by Logs button, Ctrl+L, menus; closed by ✕. | index.html:3408, index.html:331 | done | app/src/comp.rs, panes.rs, tex/src/log.rs | e2e hover, pdf; unit tests of rc-tex |
| C44 | Tabs `Issues` and `Raw log`; raw log opens scrolled to the end and shows the last 300000 characters. | index.html:3410 | done | app/src/comp.rs, panes.rs, tex/src/log.rs | e2e hover, pdf; unit tests of rc-tex |
| C45 | While compiling the open raw log is updated live (last 200000 characters). | index.html:3231 | partly | app/src/comp.rs | live text tested in rc-tex; in the open panel written after the old code, not tried |
| C46 | Logs button badge: number of errors (red), else number of warnings (yellow), else none. | index.html:3391 | done | app/src/comp.rs, panes.rs, tex/src/log.rs | e2e hover, pdf; unit tests of rc-tex |
| C47 | Issue list sorted errors, warnings, boxes; each with a coloured tag, message, `file · line N`, and for errors the source context lines. Text can be selected. | index.html:3391, index.html:338 | done | app/src/comp.rs, panes.rs, tex/src/log.rs | e2e hover, pdf; unit tests of rc-tex |
| C48 | Empty list: `No errors or warnings. Clean build.` | index.html:3396 | done | app/src/comp.rs | e2e keys |
| C49 | Click on an issue opens its file (main document if unknown) and jumps to the line. | index.html:3401 | done | app/src/comp.rs, panes.rs, tex/src/log.rs | e2e hover, pdf; unit tests of rc-tex |
| C50 | Errors have a link `Fix with Claude →`; the panel header has `Fix with Claude` when there are errors. It sends message, file, line, 7 source lines and a log excerpt to Claude. | index.html:3391, index.html:5543 | done | app/src/claude.rs | e2e claude (with a stand-in for Claude Code) |
| C51 | Errors `file:line: message` (tex sty cls bib bbl ltx) with the `l.N` context found in the next 5 lines; duplicates (same file, line, message) are removed. | index.html:3362 | done | tex/src/log.rs `parse_log` | unit tests in tex/src/log.rs; `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): broken_preamble_and_errors. |
| C52 | Errors `! message` without file: line taken from `l.N` in the next 12 lines; skipped if the same message was already found. | index.html:3372 | done | tex/src/log.rs `parse_log` | unit tests in tex/src/log.rs |
| C53 | Warnings from LaTeX, packages (`name: ` prefix) and classes, continuation lines `(name) …` joined, line from `on input line N`. | index.html:3376 | done | tex/src/log.rs `parse_log` | unit tests in tex/src/log.rs |
| C54 | Overfull/Underfull hbox/vbox lines become `Box` entries with their first line number. | index.html:3381 | done | tex/src/log.rs `parse_log` | unit tests in tex/src/log.rs |
| C55 | If there is no log and the program was not found: error `The TeX program could not be started. Check Settings → TeX installation.` | index.html:3385 | partly | tex/src/log.rs | unit tests of rc-tex; not tried with a really missing program |
| C56 | Lines with errors/warnings are marked in the editor per file (line without file counts for the main document); errors win over warnings, boxes count as warnings. | index.html:3387, index.html:216 | done | tex/src/log.rs, app/src/comp.rs | unit tests of rc-tex, e2e hover |
| C57 | Paths in logs are converted to project paths (backslashes, `./`, absolute paths inside the project, relative to the main file's folder). | index.html:3354 | done | tex/src/job.rs `rel_file` | unit tests in tex/src/job.rs (Windows paths as text only) |
| C58 | After a run citation numbers for `\cite` suggestions are read from the build. | index.html:3343 | done | tex/src/job.rs `cite_numbers` | `crates/tex/tests/compile.rs` (real TeX, on Linux and on the Windows runner): sample_first_and_following_compiles, Biber only. |
| C59 | Issues panel keeps its scroll position while hidden. | index.html:4646 | partly | app/src/comp.rs | written after the old code, not tried |

## PDF viewer, SyncTeX, reference PDFs, PDF window

The kittest and crates/pdf tests named here also pass on the Windows runner (run 51600758779).

### Showing the compiled PDF

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| P01 | The PDF is loaded only when its mtime changed; "Reload" forces it. | index.html:3438 | partly | app/src/comp.rs | every finished compile loads the PDF again, the time of the file is not compared |
| P02 | Before loading, wait for a typing pause of 350 ms (max 3000 ms) so loading never blocks a keystroke. | index.html:3443, index.html:2508 | partly | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: waits_while_typing; app sets `typing`, not run |
| P03 | Flicker-free reload: the new PDF is laid out in a hidden second layer at the same scroll position; the layers swap when the visible page is drawn (at most 1500 ms wait). | viewer.js:89, viewer.js:106 | done | crates/pdfview/src/doc.rs, crates/pdfview/src/layer.rs | kittest `crates/pdfview/tests/view.rs`: reload_keeps_the_place compares every rendered frame of a reload pixel by pixel; the 1500 ms limit itself is not tested |
| P04 | Position after reload: identical scroll offset if the total height differs by less than 4 px, else the same fraction of the document; horizontal scroll kept; zoom kept. | viewer.js:103 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: reload_keeps_the_place (same length); the rule for another length was only read against the old code |
| P05 | An active search is repeated after a reload. | viewer.js:114 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: smaller_rules |
| P06 | A PDF that arrives while the viewer is hidden (other tab, other pane) is kept (only the newest) and loaded when the viewer becomes visible. | viewer.js:92 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: reload_keeps_the_place (hidden view loads when shown) |
| P07 | Scroll position is kept while the viewer is hidden and restored when shown. | viewer.js:45 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: reference_tabs (page after switching away and back) |
| P08 | Loads are serialised; a broken PDF keeps the previous one visible. | viewer.js:88 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: reload_keeps_the_place (half, wrong and empty file) |
| P09 | No PDF yet: icon with `The PDF appears here after the first compile.` and `Double-click the PDF to jump to the source line.`; opening a project shows a spinner with `Compiling…`; no project: `No project open.` | index.html:809, index.html:3427, index.html:3895 | done | crates/pdfview/src/lib.rs | picture pdf-empty.png, pdf-compiling.png; `No project open.` not photographed |

### View and zoom

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| P10 | Continuous vertical pages, 14 px above, 30 px below, 16 px gap, centred, radius 3 px, soft shadow, background `--proof`. | index.html:317, index.html:318 | done | crates/pdfview/src/layer.rs | picture pdf-pane-dark.png beside the old one: same positions; above zoom levels drawn in tiles the paper corners are square |
| P11 | Default zoom is `Fit width`, applied again 120 ms after the pane was resized as long as the zoom was not changed by hand. | viewer.js:54, viewer.js:28 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: scroll_zoom_page |
| P12 | Toolbar: zoom out, zoom in, zoom %, `Fit width`, page `n / total`, open another PDF, search, Logs with badge, own window, download, default viewer. | index.html:792 | done | crates/pdfview/src/lib.rs | picture pdf-pane-dark.png beside the old one, same order and places. New: a click on `n / total` opens a field for a page number |
| P13 | Zoom buttons and menu change by factor 1.15; range 25 %–500 %. | index.html:3568, viewer.js:119 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: smaller_rules (both buttons); range read against the old code |
| P14 | Ctrl + mouse wheel zooms by 1.1 per notch towards the mouse position (the point under the cursor stays). | viewer.js:36, viewer.js:121 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: scroll_zoom_page (point under the mouse within 1 pt) |
| P15 | Touchpad pinch zooms smoothly by exp(−Δ·0.01), collected once per frame, towards the fingers. | viewer.js:36 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: menus_and_window with artificial events; no real touchpad tried |
| P16 | Zoom label shows rounded percent; page label follows scrolling. | index.html:3420, index.html:3419 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: scroll_zoom_page, pictures |
| P17 | Too narrow toolbar scrolls sideways, also with the mouse wheel, instead of squeezing buttons. | index.html:3572 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: menus_and_window (wheel over the bar reaches the last button) |
| P18 | Toolbar/PDF drag handle `PDF` moves the pane (see layout). | index.html:793 | done | app/src/panes.rs `drag` | e2e panes |

### Text and links

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| P19 | Text is selectable and can be copied (Ctrl+C); selection colour rgba(40,140,255,.42), printed text stays black (multiply). | index.html:322, index.html:321 | done | crates/pdfview/src/doc.rs, crates/pdf/src/text.rs | kittest `crates/pdfview/tests/view.rs`: select_and_copy, picture pdf-selection.png (black text stays black) |
| P20 | A PDF selection stays visible after clicking into the editor or another pane and is dropped by the next click into a PDF. | index.html:4636, index.html:4643 | partly | crates/pdfview/src/doc.rs | next click in a PDF drops it (select_and_copy), it stays when the search field takes the focus (smaller_rules). With the real editor: not tested |
| P21 | Internal links (references, citations, table of contents) jump to their target; hovering shows a blue tint. | viewer.js:63, index.html:326 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: links, picture pdf-link.png. New: after 0.45 s a card shows the target if it is not on the screen |
| P22 | Web and mail links open in the default browser/mail program, never in the app. | viewer.js:63, electron/main.js:55 | partly | crates/pdfview/src/doc.rs, crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: links (`OpenUrl`, only http, https, mailto); opening the browser: wired in the app, only read in the code, not run |
| P23 | Annotations are displayed, not editable. | viewer.js:65 | partly | crates/pdf/src/worker.rs | drawn by PDFium (FPDF_ANNOT); no test file with annotations. Form fields are not drawn specially |

### Search in the PDF

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| P24 | Search bar opens with the search button or Ctrl+F while the PDF pane was used last or the PDF tab is in front; button toggles it. | index.html:3588, index.html:4327 | done | crates/app/src/proj.rs | real app on Linux, one-off script (xvfb): click into the PDF, Ctrl+F opens the bar; button in the own window: kittest menus_and_window. Button toggle not clicked |
| P25 | A one-line selection in the PDF is taken over as search text; the field is focused and selected. | index.html:3588 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: smaller_rules |
| P26 | Search starts 120 ms after typing, ignores case and accents, highlights all hits (yellow), the current one orange. | index.html:3590, viewer.js:139, index.html:324 | done | crates/pdfview/src/lib.rs, crates/pdf/src/text.rs | kittest `crates/pdfview/tests/view.rs`: search_counts_and_wraps, crates/pdf tests (case, accents), pictures pdf-search-*.png |
| P27 | Enter = next, Shift+Enter = previous (wraps around), arrow buttons likewise, Esc or ✕ closes and removes the marks. | index.html:3591, index.html:3589 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: search_counts_and_wraps (keys); buttons not clicked in a test |
| P28 | Counter `3 / 12`; `No match` with red field border; `…` while searching. | index.html:3426 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: search_counts_and_wraps; the red border not photographed |
| P29 | Switching the PDF tab closes the search. | index.html:3487 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: smaller_rules |

### SyncTeX

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| P30 | Double-click in the compiled PDF jumps to the source: `synctex edit -o page:x:y:pdf` (15 s limit), opens the file and centres the line at one third of the height. | index.html:3623, viewer.js:73 | done | crates/app/src/comp.rs, crates/app/src/proj.rs | real app on Linux, one-off script (xvfb): real double-click on a word in the PDF opened chapters/theory.tex, line 9; coordinates against synctex: crates/pdf tests |
| P31 | Exact word: the clicked word plus 4 words before/after are searched in ±6 lines around the SyncTeX line (comment lines ignored, nearest and best context wins); the caret lands on the word, otherwise at the line start. | index.html:3603, viewer.js:10 | done | crates/pdf/src/text.rs, crates/app/src/proj.rs | real app on Linux, one-off script (xvfb): caret landed on the clicked word |
| P32 | Messages: `SyncTeX found no source position here`; `Source: <file>` when the file is not in the project. | index.html:3627, index.html:3630 | partly | crates/app/src/proj.rs | wired in the app, only read in the code, not run |
| P33 | Double-click does not leave a selection. | viewer.js:78 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: smaller_rules |
| P34 | Context menu `Jump to source here` uses the clicked position only (line, no exact word). | index.html:3596 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: menus_and_window (no word hint) |
| P35 | Forward search (Ctrl+Shift+Y, Ctrl+Shift+J, footer button `Show in PDF →`): `synctex view -i line:1:file`, tried with absolute, relative and `./` path. | index.html:3635 | done | crates/app/src/comp.rs | real app on Linux, one-off script (xvfb): Ctrl+Shift+Y marked the right line; Ctrl+Shift+J and the footer button not tried |
| P36 | Forward search brings the PDF to the front (area tab, docked tab, own window, back from a reference PDF), scrolls smoothly so the spot is at one third of the height and shows a 26 px accent bar that fades out within 1.9 s. | index.html:3635, viewer.js:146, index.html:327 | done | app/src/proj.rs, pdfview/src | e2e synctex, pdf |
| P37 | No position: `SyncTeX found no PDF position (compile first)`. | index.html:3644 | partly | crates/app/src/proj.rs | wired in the app, only read in the code, not run |

### Actions

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| P38 | Download PDF: save dialog (starts in Downloads, name `<project>.pdf`), then toast `PDF saved: <name>`; without PDF `No PDF yet — compile first`. | index.html:3575, electron/main.js:200 | partly | crates/app/src/comp.rs | wired in the app, only read in the code, not run |
| P39 | Open in default viewer opens the shown PDF (compiled or reference). | index.html:3573 | partly | crates/app/src/comp.rs | kittest `crates/pdfview/tests/view.rs`: menus_and_window gives `OpenExternal`; wired in the app, only read in the code, not run |
| P40 | F5 reloads what has the focus: PDF in front (`PDF reloaded` / `Reloaded <name>` / `No PDF yet — compile first`), file tree (`File tree reloaded`), image or PDF in the editor, text file from disk (`Reloaded changes from disk` / `File is up to date`). Nothing in the Claude panel; key repeat ignored. | index.html:3535, index.html:3530 | partly | crates/app/src/proj.rs | reloading the PDF: wired in the app, only read in the code, not run |
| P41 | If the viewer cannot start, a banner names the path of the PDF. | index.html:3439 | partly | crates/pdfview/src/lib.rs | message in the pane with the path; not tested |

### Reference PDFs as tabs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| P42 | Other PDFs can be opened as tabs in the PDF pane: button (multi-select file dialog, starts in Documents), menu `Open another PDF…`, or dropping PDF files onto the pane (dashed outline while hovering). | index.html:3512, index.html:3561, electron/main.js:194 | partly | crates/app/src/comp.rs | `open_reference`: kittest reference_tabs; file dialog and dropping: wired in the app, only read in the code, not run |
| P43 | Without a project: toast `Open a project first`. An already open file is only brought to the front. | index.html:3497 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: reference_tabs (no second tab); the toast without a project not tested |
| P44 | The tab bar appears only when there is at least one reference PDF; first tab is always the project's own PDF (green dot), others show the name without `.pdf`, a square dot (grey or own colour), ✕ and the path as tooltip. | index.html:3457, index.html:307 | done | crates/pdfview/src/lib.rs | pictures pdf-forward-dark.png, pdf-reference.png beside the old ones |
| P45 | Click switches; ✕ or middle click closes (not the own PDF); closing the shown one returns to the own PDF. | index.html:3554, index.html:3555, index.html:3503 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: menus_and_window (click, middle click), smaller_rules (✕) |
| P46 | A new build while another PDF is shown makes the green dot glow. | index.html:3450, index.html:310 | done | crates/pdfview/src/lib.rs | picture pdf-fresh.png |
| P47 | Download and own-window buttons are hidden while a reference PDF is shown. | index.html:3464 | done | crates/pdfview/src/lib.rs | picture pdf-reference.png |
| P48 | Each tab has its own viewer with page, zoom and search; it is loaded only when first shown. | index.html:3469 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: reference_tabs |
| P49 | Reference PDFs, their order and page are remembered per project (saved on change and every 5 s) and restored, not loaded, on opening; the own PDF is shown first. Dropped files without a path are not remembered. | index.html:3509, index.html:3511, index.html:3556 | partly | crates/app/src/comp.rs | kittest `crates/pdfview/tests/view.rs`: reference_tabs (`references()` with page); saving and restoring: wired in the app, only read in the code, not run |
| P50 | The shown reference PDF is checked every 2 s; when its file changed it is reloaded after 400 ms without message, page and zoom stay. | index.html:3546, index.html:3519 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: reference_tabs with a real file change |
| P51 | Errors: `Could not read <name>` or `<name> could not be opened as a PDF`, the tab is closed. | index.html:3469 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: reference_tabs. New: `<name> is protected by a password` |
| P52 | No double-click jump in reference PDFs (no SyncTeX). | index.html:3469 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: smaller_rules (double-click selects the word) |

### PDF in its own window

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| P53 | Opens with the toolbar button, or by dragging the PDF handle out of the window (window appears at the mouse, offset −200/−20). Size 820 × 1000, minimum 360 × 300, title `<project> — PDF`; only one per project. | index.html:4725, electron/main.js:217 | partly | app/src/panes.rs `overlays` | e2e pdf (button); dragging out of the window not tried |
| P54 | While it is open, the PDF pane disappears from the main window; new builds, forward search and theme changes go to the window. | index.html:4709, index.html:3446 | done | app/src/panes.rs, comp.rs | e2e pdf |
| P55 | Its toolbar: name, zoom, `Fit width`, `Whole page`, page, search (Ctrl+F), `Recompile`, `Logs`, download, default viewer, `Back to main window`. | pdfwin.html:41 | done | crates/pdfview/src/lib.rs | picture pdf-window.png beside the old one |
| P56 | `Whole page` fits a complete page (only in the own window). | pdfwin.html:43, viewer.js:137 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: menus_and_window |
| P57 | Double-click jumps to the source in the main window and brings that window to the front; `Logs` also focuses it and opens the log. | index.html:4722, index.html:4720 | partly | app/src/comp.rs, proj.rs | jump tested in the pane (e2e synctex); from the own window written after the old code, not tried |
| P58 | Search bar in the window works like in the pane (120 ms delay, Enter/Shift+Enter, Esc, counter). | pdfwin.html:79 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: menus_and_window (Ctrl+F); same code as the pane |
| P59 | Closing the window or `Back to main window` puts the PDF back into the main window; the latter also undocks it from the editor. | index.html:4717, pdfwin.html:89 | done | app/src/comp.rs, panes.rs | e2e pdf; a window belongs to its project tab and closes with it |
| P60 | It closes together with the project, the project switch and the main window; its position is not remembered. | index.html:4730, electron/main.js:89 | done | app/src/comp.rs, panes.rs | e2e pdf; a window belongs to its project tab and closes with it |
| P61 | The window uses the same theme and reloads it live. | pdfwin.html:72 | partly | app/src/g.rs, panes.rs | written after the old code, not tried |
| P62 | Loading state: spinner with `Loading…`. | pdfwin.html:53 | done | crates/pdfview/src/lib.rs | written, not photographed |

## Projects, templates, import, dialogs, settings, updates UI

### Opening and closing projects

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D01 | A project is any folder with a LaTeX document; nothing is copied. Main document from `.cortex.json` (or old `.galley.json`) if that file exists, else it is detected. | index.html:3760 | done | project/src/analyze.rs `find_main` | `crates/project/tests/template.rs` and unit tests in project/src/analyze.rs |
| D02 | Folder missing: `Folder not found: <path>`; no document: `No LaTeX document (\documentclass) found in that folder`; nothing opens. | index.html:3878 | partly | project/src/home.rs `open_project` | unit tests in project/src/home.rs; the toast is the app's |
| D03 | Already open in another tab: that tab is activated instead (never open twice). | index.html:3885 | done | app/src/app.rs `open_project` | e2e strip |
| D04 | Order on opening: load tree → restore tabs → scan → if linked to Overleaf fetch and merge with the editor read-only → compile → start the Claude panel if visible → conflict dialog if a merge is open. | index.html:3905, index.html:3878 | done | app/src/proj.rs, ol.rs | e2e overleaf (fetch, then one compile), restore; the conflict dialog at opening is tested in rc-review-ui |
| D05 | Window/tab title: `<project> — Cortex`; project button tooltip `<path> (Ctrl+O)`. | index.html:3897 | partly | app/src/app.rs | e2e strip (title); there is no project button, the path is the tooltip of the tab |
| D06 | Recent list: newest first, max 30, compared without case on Windows; last project is reopened on start. | index.html:3730, index.html:7009 | partly | project/src/home.rs `add_recent` | unit tests in project/src/home.rs. Logic only; the visible part is the app's and not checked here. |
| D07 | Closing saves all files, closes the PDF window, stops Claude, clears everything and shows Home (the projects dialog without tabs). | index.html:3860 | done | app/src/proj.rs `leave` | e2e strip, pdf, claude |
| D08 | Closing an Overleaf project with changes not yet uploaded asks `Close “<name>”?` with number of changes: `Cancel`, `Close without syncing`, `Sync & close` (closes only when the sync succeeded) or `Resolve now` for open conflicts. | index.html:4820 | done | app/src/ol.rs, app.rs | e2e overleaf |
| D09 | Quitting asks the same for every project with unsent changes. | index.html:4816 | partly | app/src/app.rs `ask_close` | only the close button of the window asks; Alt+F4, the installer and Windows close at once, everything is on the disk. Several projects one after the other not tried |
| D10 | Reset on project change: running compile killed, buffers, issues, PDF, tabs, format state cleared. | index.html:3851 | done | app/src/proj.rs | by design: every project has its own state, dropped with its tab |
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
| D17 | Dialog `Projects` (780 px): search field (focused, filters name and path), list of recent projects plus all folders of the default location; columns name, parent folder, last opened date/time. | index.html:4012 | done | dialogs/src/projects.rs, project/src/home.rs `project_list` | Linux: tests/projects.rs `projects`, screenshots compared with the old app. Search field about 36 instead of 42 px high. e2e home |
| D18 | Row: click opens; `Show in folder`; `Remove from this list (files stay)`. Missing folders are faded with `folder missing`; click says `That folder no longer exists`. | index.html:4012 | partly | dialogs/src/projects.rs | Linux: tests/projects.rs `projects` (clicks) |
| D19 | Empty texts: `No match.` / `No projects yet. Create one, or open an existing LaTeX folder.` | index.html:4025 | partly | dialogs/src/projects.rs | code only, no test |
| D20 | Buttons: `Close project` and `Cancel` (when a project is open), `Import…`, `Open existing project…`, `+ New project`. | index.html:4021 | done | dialogs/src/projects.rs | Linux: tests/projects.rs `projects` (clicks). e2e home |
| D21 | `Open existing project…` opens the native folder dialog, starting in the parent of the current project, else the last location, else Home. | index.html:4038, index.html:3959 | partly | dialogs/src/projects.rs, sys.rs (rfd) | Linux: tests/projects.rs `projects` with a stand-in for the Windows dialog; the real dialog and its start folder were not tried |
| D22 | Own folder browser (only when no native dialog exists): quick places, breadcrumb, folder list, `.tex` files, `+ New folder` inline field. Not reachable in the Windows app. | index.html:3958 | n/a | – | was not reachable in the Windows app; the native dialog is used |

### New project dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D23 | Fields: template (radio cards; `No template` plus every template folder), project name, location with `Browse…`, live line `Will be created at: <path>`. | index.html:4049 | done | dialogs/src/new_project.rs | Linux: tests/projects.rs `new_project`, `new_empty_project_exists_already`, `small_window`, screenshots compared. e2e home |
| D24 | Last used template and location are preselected (`lastTpl`, `lastLoc`, else default location). | index.html:4056 | partly | dialogs/src/new_project.rs, project/src/templates.rs | Linux: tests/projects.rs `new_project` (location) |
| D25 | Folder name: characters `\ / : * ? " < > \|` removed, spaces → `-`, leading dots and trailing dots/spaces removed; empty name uses the title, else `Give the project a name`. | index.html:4110 | done | dialogs/src/new_project.rs, project/src/templates.rs | Linux: tests/projects.rs `new_project`, `new_empty_project_exists_already`; unit tests in project/src/templates.rs. e2e home |
| D26 | Existing folder: `A folder with that name already exists there`; missing location: dialog `Create location?`. | index.html:4116, index.html:4114 | done | dialogs/src/new_project.rs, project/src/templates.rs | Linux: tests/projects.rs `new_project`, `new_empty_project_exists_already`; unit tests in project/src/templates.rs. e2e home |
| D27 | Template fields: Cover page — Header (large), Header (small), Info block (4 rows); Title — Type of document, Title, Subtitle; Author & supervision — Author, Line under the author, Supervisor label/name, Date label/date; Other — Place. Hidden for `No template`. | index.html:4042 | partly | dialogs/src/new_project.rs, project/src/templates.rs | unit tests in project/src/templates.rs; Linux: tests/projects.rs `new_project` fills only one cover field; the rest seen in screenshots |
| D28 | Fields are prefilled from the template's initial values, then from the values used last with that template; Title, Subtitle and Date are never remembered. | index.html:4048, index.html:4082 | partly | dialogs/src/new_project.rs, project/src/templates.rs | unit tests in project/src/templates.rs; Linux: tests/projects.rs `new_project` fills only one cover field; the rest seen in screenshots |
| D29 | Supervisor and Date have a checkbox: it follows the text (text → on, empty → off); ticked while empty writes a red `XXXXXXXXX` placeholder, unticked removes the line (field at 45 % opacity). | index.html:4077, index.html:4129 | partly | dialogs/src/new_project.rs, project/src/templates.rs | unit tests in project/src/templates.rs; Linux: tests/projects.rs `new_project` fills only one cover field; the rest seen in screenshots |
| D30 | Document language Deutsch/English; citation style IEEE, Numeric, Author–year, Alphabetic (only with template); both prefilled from the template. | index.html:4070 | partly | dialogs/src/new_project.rs, project/src/templates.rs | unit tests in project/src/templates.rs; Linux: tests/projects.rs `new_project` fills only one cover field; the rest seen in screenshots |
| D31 | Without template: `main.tex` with `\documentclass[11pt,a4paper]{article}` (plus ngerman babel for Deutsch), `.gitignore` with `build/`, `.cortex.json`. | index.html:4120 | done | dialogs/src/new_project.rs, project/src/templates.rs | Linux: tests/projects.rs `new_project`, `new_empty_project_exists_already`; unit tests in project/src/templates.rs |
| D32 | While creating the button says `Creating…` and is disabled; afterwards the project opens and compiles. Errors: `Could not create project: …`. | index.html:4135 | partly | dialogs/src/new_project.rs | Linux: tests/projects.rs `new_project` (returns the new folder). e2e home: the project opens after creating; `Creating…` and the error text were not tested |
| D33 | No templates found: hint names the folder `~/Cortex/Vorlagen`. | index.html:4103 | partly | dialogs/src/new_project.rs | code only, no test; names `~/RustyCortex/Vorlagen` |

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
| D40 | Dialog `Import project` with three cards: project folder (opened in place), Overleaf .zip, Overleaf project kept in sync (opens the clone dialog). | index.html:3797 | done | dialogs/src/import.rs | Linux: tests/projects.rs `import_folder_and_zip`, screenshots compared. Drawn icons instead of emoji. e2e home, clone (with a local stand-in for Overleaf) |
| D41 | Zip: choose file, then target folder; unpacked into `<zip name>` (`-2`, `-3` … if it exists) with Windows `tar.exe` (120 s); a single top-level folder is used directly. Toasts `Unpacking…`, `Could not unpack the .zip: …`. | index.html:3809 | done | dialogs/src/import.rs, project/src/import.rs `unpack_zip` | Linux: tests/projects.rs `import_folder_and_zip` with a small zip; unit tests in project/src/import.rs. Unpacked in Rust instead of `tar.exe` |
| D42 | Review step: main document (list of all candidates), compiler (`Detected: … (reason)`), option to move old build files in the project root to the Recycle Bin (off), note on what is added. | index.html:3828 | partly | dialogs/src/import.rs, project/src/analyze.rs | Linux: tests/projects.rs `import_folder_and_zip`. Moving old build files to the Recycle Bin was not tried. e2e home (review step) |
| D43 | `Import & open` writes main, engine, source and date to `.cortex.json`, adds `build/` to an existing `.gitignore`, opens and compiles; toast `Imported — compiling with <engine>`. | index.html:3840 | done | dialogs/src/import.rs, project/src/import.rs `finish_import` | Linux: tests/projects.rs `import_folder_and_zip`. No `build/` line in `.gitignore`: the build folder is outside the project, the text says so. e2e home |
| D44 | No document found: `No LaTeX document (\documentclass … \begin{document}) found in <path>`, back to the import dialog. | index.html:3830 | done | dialogs/src/import.rs, project/src/import.rs `no_document` | Linux: tests/projects.rs `import_folder_and_zip`. e2e home |

### Dialog behaviour

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D45 | Two dialog layers: the second (questions, confirmations, dictionary) lies above the first. Backdrop 45 % dark with 6 px blur; width 560/780/940 px, max 90 % of the height, radius 20 px. | index.html:3932, index.html:523 | partly | dialogs/src/frame.rs | screenshots compared, dark and light. The backdrop is dark but not blurred. e2e home, settings |
| D46 | Opening: spring pop (0.26 s); closing: 0.2 s fade of a copy, the app is usable at once; none with reduced motion. | index.html:3925, index.html:652 | partly | dialogs/src/frame.rs | code only, the movement was not looked at |
| D47 | Click on the backdrop closes (first layer only if a project is open); Esc closes the first layer. In Settings both mean Cancel. | index.html:3938, index.html:3939, index.html:4321 | partly | dialogs/src/frame.rs | Linux: tests/ask.rs, tests/settings.rs, tests/projects.rs (Esc; backdrop only for the question). e2e home, settings (Esc) |
| D48 | Esc with a second-layer dialog open: closes it only in input questions; other second-layer dialogs stay open (in the Home dialog host it closes). | index.html:4321, index.html:3941 | partly | dialogs/src/frame.rs | Linux: tests/settings.rs `dictionary`. Differs: Esc closes every upper dialog, in a confirmation it means Cancel. e2e settings |
| D49 | Text question: field focused and selected, Enter = OK, Esc = Cancel, empty = Cancel. | index.html:3941 | done | dialogs/src/ask.rs `Ask` | Linux: tests/ask.rs `rename`. e2e files |
| D50 | Confirmation: OK button has the focus (Enter confirms). | index.html:3950 | done | dialogs/src/ask.rs `Confirm` | Linux: tests/ask.rs `confirm` clicks the button. e2e home |
| D51 | Toast: bottom centre, 2.4 s, one at a time (a new one replaces the old). | index.html:875, index.html:561 | done | ui/src (toast) | e2e files, settings, keys (text); time and place in pictures |

### Settings dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D52 | Opened with Ctrl+, , the gear button or menus; 940 px wide with a vertical tab list: Appearance, Editor, Compiling, Overleaf, Updates, Projects; the last tab is remembered until the app closes. | index.html:4197, index.html:4180 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `pictures`, screenshots of all tabs compared. e2e settings |
| D53 | Appearance changes apply live to all project tabs; `Cancel`, Esc and backdrop restore mode, styles, scheme and font size. Everything else is applied with `Save`. | index.html:4199, index.html:4267 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`. e2e settings |
| D54 | `Save` stores everything, resets the format state, rescans and recompiles the open project; other tabs refresh what depends on settings. | index.html:4268 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `save_takes_the_form`. e2e settings |
| D55 | Settings are kept in `~/Cortex/settings.json` (JSON, one object shared by all tabs). | index.html:888 | done | core/src/settings.rs | e2e settings; the folder is `~/RustyCortex` |
| D56 | Appearance · Mode `theme`: Dark, Light, Match Windows; default `dark`. With Match Windows the look follows the system live. | index.html:4203, uitheme.js:46 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`, screenshots; following Windows live was not tried |
| D57 | Appearance · Dark style `uiDark`: slate (default), jade, ember, rose, graphite, as cards with preview, name and description. | uitheme.js:4, index.html:4200 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`, screenshots. e2e settings |
| D58 | Appearance · Light style `uiLight`: stone (default), mist, linen, daylight. | uitheme.js:9 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`, screenshots. e2e settings |
| D59 | Clicking a dark style while the mode is Light switches the mode to Dark and the other way round; not with Match Windows. | index.html:4256 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `look_is_live_and_cancel_restores`, screenshots. e2e settings |
| D60 | Style colours (background, panel, ink, accent, error, warning, ok, shadows …) are defined per style. | theme.css:68, theme.css:105 | done | ui/src/theme.rs | unit tests of rc-ui; pictures beside the old app |
| D61 | Appearance · Editor colour scheme `edScheme`: cortex (default), calm, github, dracula, monokai, solarized, nord, mono, each with dark and light colours; dracula, monokai, solarized (dark) and solarized (light) bring their own editor background. | uitheme.js:15, index.html:4207 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested |
| D62 | Appearance · Editor font size `edFont`: 11–20 px, step 0.5, default 13.5; line height 1.6. | index.html:4208 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested |
| D63 | Appearance: live preview of LaTeX source in the chosen scheme. | index.html:4210 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested |
| D64 | Editor · LaTeX autocomplete `ac`: default on. | index.html:4216 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row |
| D65 | Editor · Word suggestions while typing `words`: default on. | index.html:4217 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row |
| D66 | Editor · Autocorrect `autocorrect`: default on; also toggled by the language chip in the footer. | index.html:4218 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `save_takes_the_form`. Checkboxes stand one per row |
| D67 | Editor · Capitalise German nouns `nouns`: default on. | index.html:4219 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row |
| D68 | Editor · Underline unknown words `spell`: default on. | index.html:4220 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row |
| D69 | Editor · Color bracket pairs `brackets`: default on. | index.html:4221 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `save_takes_the_form`. Checkboxes stand one per row |
| D70 | Editor · Dictionary language `dictLang`: auto (from document, default), de, en. | index.html:4223 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row |
| D71 | Editor · `My dictionary… (N)` opens the dictionary dialog. | index.html:4224 | done | dialogs/src/settings.rs, dictionary.rs | Linux: tests/settings.rs `pictures`. e2e settings |
| D72 | Editor · Indent width `tabSize`: 4 (default) or 2 spaces. | index.html:4225 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs (`save_takes_the_form`: Autocorrect and brackets), others seen in screenshots only. Checkboxes stand one per row |
| D73 | Compiling · Compile mode `mode`: fast (default) or latexmk. | index.html:4229 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested |
| D74 | Compiling · Default compiler `engine`: pdflatex (default), xelatex, lualatex. | index.html:4230 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `choices_in_lists`; not changed in the app |
| D75 | Compiling · Compiler for the open project: `Same as default` (default) or one of the three; stored in `.cortex.json`, only shown with a project. | index.html:4231 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `choices_in_lists`. e2e settings |
| D76 | Compiling · Auto-compile delay `delay`: 200–3000 ms, step 100, default 400. | index.html:4232 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `save_takes_the_form` |
| D77 | Compiling · TeX bin folder `texbin`: default empty; placeholder `C:\texlive\2026\bin\windows`. | index.html:4233 | partly | dialogs/src/settings.rs | screenshots compared; changing the value not tested |
| D78 | Compiling · Show build folder in file tree `showBuild`: default off. | index.html:4235 | done | dialogs/src/settings.rs | Linux: tests/settings.rs `save_takes_the_form`. e2e settings |
| D79 | Overleaf · Git token: status text, `Enter token…`, `Remove`; stored encrypted with the Windows account. | index.html:4237 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `overleaf_updates_tools`: buttons report to the app; token store and sign-in are in rc-overleaf. Not offered: the tab says that Overleaf is not part of this version yet |
| D80 | Overleaf · Show Overleaf comments and changes in the editor `olShow`: default on. | index.html:4238, index.html:6008 | partly | dialogs/src/settings.rs | screenshot only. Not offered: the tab says that Overleaf is not part of this version yet |
| D81 | Overleaf · account: `Sign in…` / `Sign out` with status. | index.html:4240 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `overleaf_updates_tools`: buttons report to the app; token store and sign-in are in rc-overleaf. Not offered: the tab says that Overleaf is not part of this version yet |
| D82 | Projects · Default location for new projects `root`: default `~/Cortex/Projects`; empty input returns to the default. | index.html:4244 | partly | dialogs/src/settings.rs | screenshot only; default is `~/RustyCortex/Projects` |
| D83 | Projects · TeX installation: `Check installation` lists ✓/✗ with version for pdflatex, mylatexformat, biber, latexmk, synctex. It takes over the TeX bin folder at once, even without Save. | index.html:4263, index.html:4292 | partly | dialogs/src/settings.rs | Linux: tests/settings.rs `overleaf_updates_tools` (check runs and reports). e2e settings; not tried on Windows |
| D84 | Settings without a control: `auto` (on, top bar), `fastFiles` (on), `figW` (80), `splitSide` ({hidden:false, w:240}), `layouts`, `edTabs`, `pdfRefs`, `tabColors`, `tplValues`, `lastTpl`, `lastLoc`, `recent`, `last`, `claudeOpen`, `cpMode` (acceptEdits), `cpModel`, `cpEffort`, `olMode`, `tabs`, `activeTab`, `splitW`, `cfgVer`. | index.html:883, index.html:4469, index.html:3261 | done | core/src/settings.rs | unit tests; e2e restore, split, tabs, figure |
| D85 | Missing settings get their default on start; invalid settings file is ignored. | index.html:6967 | done | core/src/settings.rs `parse` | unit test `keeps_unknown_and_survives_odd_values`; better than old: one odd value does not throw away the rest |
| D86 | Old data is migrated once: `~/Galley` → `~/Cortex` including paths, old default delay 600 → 400 ms. | index.html:6962, index.html:6970 | n/a | – | rustyCortex imports a copy from ~/Cortex at its first start instead (see 95 and `import_from`); ~/Galley is older than that |

### Updates tab

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D87 | Shows the current version, one button and a status text; not available in non-Windows/portable builds (reason shown, button disabled). | index.html:4152, index.html:4140 | partly | update/src/lib.rs, dialogs/src/settings.rs | Linux: update/src/lib.rs unit tests with a made-up server, no network; tests/settings.rs `overleaf_updates_tools`. Only own releases (`rusty-v…` with checksum) count, there are none yet; always the full installer |
| D88 | Button states: `Check for updates` / `Checking…` / `Check again` (`✓ Cortex is up to date.`) / `Download update` (`Version X is available (N MB).` or `(full installer)`) / `Downloading…` with percent and 4 px bar / `Restart & update` / `Try again` with red error text. | index.html:4146 | partly | update/src/lib.rs, dialogs/src/settings.rs | Linux: update/src/lib.rs unit tests with a made-up server, no network; tests/settings.rs `overleaf_updates_tools`. Only own releases (`rusty-v…` with checksum) count, there are none yet; always the full installer. e2e settings shows only “Restart & update” |
| D89 | Check runs 10 s after start by itself; download only on click; restart only on click. | electron/main.js:94, index.html:4152 | partly | update/src/lib.rs `quiet_check`, `install` | Linux: update/src/lib.rs unit tests with a made-up server, no network. the installer was never run on Windows, the 10 s check is off in tests |
| D90 | Toasts when Settings are not open: `Cortex X is available — Settings → Updates` and `Cortex X is ready — restart in Settings → Updates`, once per window. | index.html:4168 | partly | update/src/lib.rs `poll` | Linux: update/src/lib.rs unit tests with a made-up server, no network. the toast was not seen in the app |
| D91 | Before the restart the files of all project tabs are saved. | index.html:4162 | partly | dialogs/src/settings.rs `SettingsEvent::InstallUpdate` | e2e settings (files are saved first; a failed installation keeps the window open); unit test `never_installs_with_unsaved_files`; a real installation was never run |

### My dictionary dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D92 | Add field (Enter or `Add`; several words separated by space, comma or semicolon), search field, words as chips with ✕ to remove, sorted; `No words yet.` when empty. Changes are saved immediately. | index.html:4278 | done | dialogs/src/dictionary.rs | Linux: tests/settings.rs `dictionary`, screenshots compared; search and empty text not tested. e2e settings |
| D93 | Words are stored in lower case, one per line, in `~/Cortex/dictionary.txt`; never underlined or autocorrected and offered as suggestions. | index.html:2094, index.html:2095 | done | app/src/settings_ui.rs, dialogs/src/dictionary.rs | e2e settings; the folder is `~/RustyCortex` |
| D94 | `Done` closes and updates the counter in Settings. Also reachable from the general context menu. | index.html:4289 | partly | dialogs/src/dictionary.rs | Linux: tests/settings.rs `dictionary`, screenshots compared; search and empty text not tested. e2e settings (counter); the context menu entry was not clicked |

### Start

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| D95 | Start screen states for missing file access or missing desktop bridge (`gate`) exist only for the artifact version; not needed natively. | index.html:6926 | n/a | – | the page without a desktop program does not exist here |
| D96 | On start: read settings, apply theme, load dictionary, check TeX, load the word list, reopen the last projects or show Home. | index.html:6959 | done | app/src/app.rs, proj.rs | e2e home; Home is always shown first, as in the old app with project tabs |
| D97 | Main window default 1440 × 900, minimum 960 × 600 requested by the page (the Windows size logic is in the main process). | index.html:6946 | done | app/src/winstate.rs, main.rs | unit tests of winstate.rs |

## Layout, panes, tabs, top bar, shortcuts, context menus

### Panes and splits

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y01 | Five panes: files (`side`), editor (`ed`), PDF (`pv`), Claude (`cl`), Review (`rv`). Default order left to right: files 240 px, editor weight 58, Review 300 px (closed), PDF weight 42, Claude 360 px (closed). | index.html:4388 | done | app/src/layout.rs | unit tests of layout.rs, e2e panes |
| Y02 | The layout is a tree of rows and columns like in VS Code; sizes are weights (share free space) or fixed px (files, Claude, Review keep their width when the window changes). If all neighbours are fixed, the last one fills. | index.html:4385, index.html:4486 | done | app/src/layout.rs | unit tests of layout.rs, e2e panes |
| Y03 | Layout is stored per project (0.4 s after a change); side-by-side view keeps its own sizes per project; without a project a shared default is used. | index.html:4449, index.html:4468 | done | app/src/layout.rs | unit tests of layout.rs, e2e panes |
| Y04 | Older flat layouts (order + widths) are converted; damaged layouts start over with the default; missing panes are added (Review right of the editor). | index.html:4448, index.html:4462 | done | app/src/layout.rs | unit tests of layout.rs, e2e panes |
| Y05 | Dividers 9 px wide with a 1 px line; hover/drag shows an accent grip (4 × 36 px); cursor column/row resize. | index.html:110, index.html:113 | done | app/src/panes.rs `gutter`, layout.rs | unit test `dividers`, e2e panes |
| Y06 | Dragging a divider changes the px size of a fixed neighbour, or trades weight between two flexible ones; minimum 170 px (rows) / 90 px (columns). | index.html:4595 | done | app/src/panes.rs `gutter`, layout.rs | unit test `dividers`, e2e panes |
| Y07 | Minimum of flexible panes: 200 px wide in rows, 110 px high in columns. | index.html:4486 | done | app/src/layout.rs | unit tests of layout.rs, e2e panes |
| Y08 | The pane in use has a 1.5 px accent outline (follows click and keyboard focus), only while the window has focus. | index.html:4353, index.html:313 | done | app/src/panes.rs `body` | pictures; every pane keeps its state in the project |
| Y09 | A pane that opens slides in from the right (14 px, 0.35 s). | index.html:109, theme.css:61 | done | app/src/panes.rs `body` | e2e claude, overleaf (opens); the movement itself not looked at |
| Y10 | Scroll positions, keyboard focus and content survive every re-arrangement. | index.html:4546, index.html:4646 | done | app/src/panes.rs `body` | pictures; every pane keeps its state in the project |
| Y11 | `Reset panel sizes and positions` (top bar, menu): layout of this project back to default, toast `Panels reset to their normal size and position`. | index.html:4591 | done | app/src/panes.rs `gutter`, layout.rs | unit test `dividers`, e2e panes |

### Moving panes by drag & drop

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y12 | Panes are dragged by their header grip (Files, Review, Claude, PDF handle), by their tab in a shared area, or by the docked PDF tab. | index.html:122, index.html:4668 | done | app/src/panes.rs `drag`, `strip_ui` | e2e panes, pictures drop-tab.png, drop-merge.png |
| Y13 | Drop zones on every other pane: left and right 28 % of the width, top and bottom halves of the middle (30 % height each where a middle zone exists), middle = tab. | index.html:131, index.html:137 | done | app/src/panes.rs `drag`, `strip_ui` | e2e panes, pictures drop-tab.png, drop-merge.png |
| Y14 | The target half is shown as a dashed accent area with the text `Place left`, `Place right`, `Place above`, `Place below` or `Open as tab here` (0.18 s animated). | index.html:4676, index.html:139 | done | app/src/panes.rs `drag`, `strip_ui` | e2e panes, pictures drop-tab.png, drop-merge.png |
| Y15 | Drop on an edge puts the pane beside/above/below; in the same direction it becomes a neighbour and halves the flexible target's weight, otherwise the target's slot is split in two. | index.html:4433, index.html:4691 | done | app/src/layout.rs | unit tests of layout.rs, e2e panes |
| Y16 | Drop in the middle of files, PDF, Claude or Review merges both into one area with tabs. The editor is never part of such an area. | index.html:4415, index.html:4395 | done | app/src/layout.rs | unit tests of layout.rs, e2e panes |
| Y17 | Middle of the editor accepts only the PDF (makes it an editor tab). | index.html:4690, index.html:4671 | done | app/src/panes.rs `drag`, `strip_ui` | e2e panes, pictures drop-tab.png, drop-merge.png |
| Y18 | A pane dragged onto the edge of its own shared area is placed beside the rest of it. | index.html:4692 | done | app/src/panes.rs `drag`, `strip_ui` | e2e panes, pictures drop-tab.png, drop-merge.png |
| Y19 | PDF dropped outside the window opens in its own window at the mouse; other panes: toast `Only the PDF can be opened in its own window`. | index.html:4703 | partly | app/src/panes.rs `drag` | written after the old code, not tried |
| Y20 | Esc, losing the window focus or a mouse move without button ends the drag without change. | index.html:4680 | done | app/src/panes.rs `drag` | e2e more (Esc) |

### Areas with several panes as tabs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y21 | Strip of pills on top (icon + `Files`, `Review`, `PDF`, `Claude`), front pane highlighted; click switches and focuses the pane. The strip appears only when at least two panes of the area are open. | index.html:4473, index.html:4501 | done | app/src/panes.rs `drag`, `strip_ui` | e2e panes, pictures drop-tab.png, drop-merge.png |
| Y22 | Pills can be dragged out again (tooltip `Drag onto the edge of a panel to place it there`). An area with one pane left becomes a normal pane. | index.html:4506, index.html:4398 | done | app/src/layout.rs | unit tests of layout.rs, e2e panes |
| Y23 | Shortcuts bring a hidden pane of an area to the front instead of closing it; a second press closes it (Claude, Review). | index.html:4426, index.html:4479, index.html:5051 | done | app/src/proj.rs `front`, claude.rs | e2e claude, keys; the terminal keeps Ctrl+J while it has the focus, as in the old app |
| Y24 | Front pane and areas survive a restart; the Claude terminal starts only when its tab comes to the front for the first time. | index.html:4551 | done | app/src/proj.rs `front`, claude.rs | Claude in e2e claude; the shared area written after the old code, not tried |
| Y25 | Ctrl+B hides the whole area the file panel is in. | index.html:4422 | done | app/src/proj.rs `front`, claude.rs | Claude in e2e claude; the shared area written after the old code, not tried |

### File sidebar

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y26 | Ctrl+B, the top-bar button, the panel's ‹ button and menus hide/show the file sidebar; top-bar button is highlighted while visible; state per project layout. | index.html:4555, index.html:4631 | done | app/src/panes.rs `peek` | e2e panes |
| Y27 | Hidden sidebar peeks in when the mouse touches the left window edge (6 px strip): slides over the editor in 0.22 s with its last width (260 px fallback), nothing else moves. | index.html:4565, index.html:147, index.html:149 | done | app/src/panes.rs `peek` | e2e panes |
| Y28 | It slides away 600 ms after the mouse left it or the window (mouse position is polled every 200 ms); stays while its context menu or a dialog is open. | index.html:4575, index.html:4576 | done | app/src/panes.rs `peek` | e2e panes |
| Y29 | No peeking without a project or in side-by-side view. | index.html:4559 | done | app/src/panes.rs `peek` | e2e panes |

### PDF as editor tab (docked)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y30 | Docked PDF is a tab `PDF` in the editor's tab row with green dot and accent colour; clicking it shows the PDF instead of the editor incl. footer and search bar. | index.html:2868, index.html:270 | done | app/src/panes.rs `tabs_row` | e2e panes, split |
| Y31 | Button `⇥` on the tab (`Show the PDF beside the editor again`) undocks; clicking a file tab goes back to the editor with its scroll position. | index.html:2868, index.html:4653, index.html:4661 | done | app/src/panes.rs `tabs_row` | e2e panes, split |
| Y32 | In side-by-side view the PDF is always docked (without the undock button). | index.html:4467 | done | app/src/panes.rs `tabs_row` | e2e panes, split |

### Editor tabs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y33 | Tab row: pinned bibliography icon, docked PDF, open files in opening order, search button (sticky right, `Find & replace`). Tab: file name, max width 220 px, tooltip = path. | index.html:2864, index.html:182 | done | app/src/panes.rs `tabs_row` | e2e tabs |
| Y34 | Active tab: editor background, bold, 2 px accent underline; new tabs slide up (0.25 s). | index.html:186, index.html:183 | done | app/src/panes.rs `tabs_row` | e2e tabs |
| Y35 | Unsaved files have a 7 px yellow dot after the name; typing only toggles the dot, the row is not rebuilt. | index.html:191, index.html:2872 | done | app/src/panes.rs `tabs_row` | e2e tabs |
| Y36 | ✕ appears on hover and on the active tab. Closing saves first; if it was active the last tab in the row is shown, or the empty editor. | index.html:2885, index.html:189 | done | app/src/panes.rs `tabs_row` | e2e tabs |
| Y37 | Pinned bibliography tab (book icon, always visible at the left): the `.bib` loaded by the main file, else the first `.bib` of the project; faded and inactive with `No .bib file in this project`. It has no ✕. | index.html:2839, index.html:2870 | done | app/src/panes.rs `tabs_row` | e2e tabs |
| Y38 | Mouse wheel over the tab row scrolls it sideways; the active tab is scrolled into view, not under the search button. | index.html:2879, index.html:2876 | done | app/src/panes.rs `tabs_row` | e2e more (pictures) |
| Y39 | Tab colours: 7 px dot, chosen in the context menu, stored per project: Blue #4f8cff, Orange #f0883e, Purple #a371f7, Pink #db61a2, Yellow #d4a72c, Red #e5534b, Gray #8b949e. The compiled PDF is always green. | index.html:2852, index.html:2855 | done | app/src/panes.rs `tabs_row` | e2e tabs |
| Y40 | Tabs cannot be reordered by dragging and have no middle-click close (only reference PDF tabs do). | index.html:2881 | partly | app/src/panes.rs `tabs_row` | written after the old code, not tried |

### Top bar

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y41 | Height 46 px, draws the window's drag area; content from left: sidebar button, project tabs/project button, Auto switch, Recompile + Clean, Edit/Review switch, Overleaf button, Comments, status, Claude, reset layout, settings. | index.html:738, index.html:22 | done | app/src/topbar.rs | pictures beside the old app; e2e overleaf, claude |
| Y42 | Project button (without project tabs) shows the name or `No project` and opens the projects dialog. | index.html:4311 | partly | app/src/strip.rs | the project tabs are always there, so the button is never needed |
| Y43 | Tooltips: Recompile `Recompile (Ctrl+Enter / Ctrl+S)`, Clean `Remove the build files and compile from scratch`, Auto `Compile automatically while typing`, Claude `Claude (Ctrl+J)`, sidebar `Show/hide files (Ctrl+B)`. | index.html:746, index.html:747 | done | app/src/topbar.rs | pictures beside the old app; e2e overleaf, claude |
| Y44 | Auto is a green switch 32 × 19 px. | index.html:744, theme.css:47 | done | app/src/topbar.rs | pictures beside the old app; e2e overleaf, claude |
| Y45 | Window ≤ 1100 px: status max 160 px, Overleaf subtitle hidden; ≤ 1000 px: Edit/Review labels hidden; ≤ 900 px: all labels hidden, status only a dot, project tabs max 140 px. | index.html:90, index.html:74, index.html:91 | partly | app/src/topbar.rs | picture at 1000 px (e2e more) and of the Windows runner at 1024 px; 900 px not tried |
| Y46 | Claude button is highlighted while its panel is open, Comments while Review is open. | index.html:4548 | done | app/src/topbar.rs | pictures beside the old app; e2e overleaf, claude |

### Shortcuts: application

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y47 | Ctrl+S: save and compile. | index.html:4335 | done | app/src/proj.rs `shortcut` | e2e save, claude, hover, panes |
| Y48 | Ctrl+Enter: save and compile. | index.html:4335 | done | app/src/proj.rs `shortcut` | e2e save, claude, hover, panes |
| Y49 | Ctrl+F: find in the editor; find in the PDF when the PDF pane was used last or its tab is in front. Ctrl+Shift+F: always the editor's find (the PDF's if its editor tab is in front). | index.html:4336, index.html:4327 | done | app/src/proj.rs `shortcut` | e2e keys |
| Y50 | Ctrl+O: projects dialog. | index.html:4337 | done | app/src/app.rs `shortcut` | e2e home, settings |
| Y51 | Ctrl+Shift+N: new project. | index.html:4340 | done | app/src/app.rs `shortcut` | e2e home, settings |
| Y52 | Ctrl+, : settings. | index.html:4338 | done | app/src/app.rs `shortcut` | e2e home, settings |
| Y53 | Ctrl+L: show/hide logs. | index.html:4339 | done | app/src/proj.rs `shortcut` | e2e save, claude, hover, panes |
| Y54 | Ctrl+B: show/hide the file sidebar. | index.html:4342 | done | app/src/proj.rs `shortcut` | e2e save, claude, hover, panes |
| Y55 | Ctrl+J: show/hide the Claude panel (brings it to the front if it is behind another tab). | index.html:4343 | done | app/src/proj.rs `shortcut` | e2e save, claude, hover, panes |
| Y56 | Ctrl+Shift+Y and Ctrl+Shift+J: show the caret line in the PDF. | index.html:4341 | done | app/src/proj.rs `shortcut` | e2e keys, pdf |
| Y57 | Ctrl+Shift+R: show/hide the Review panel. | index.html:4332 | done | app/src/ol.rs | e2e overleaf |
| Y58 | Ctrl+Shift+M: new Overleaf comment on the selection. | index.html:4333 | partly | app/src/ol.rs, review-ui | written after the old code, not tried in the app |
| Y59 | Ctrl+Shift+G: grammar check with Claude. | index.html:4331 | done | app/src/proj.rs | e2e claude |
| Y60 | F5: reload what has the focus (see PDF list); not with Alt, key repeat ignored. | index.html:4320 | done | app/src/proj.rs `reload` | e2e pdf |
| Y61 | F12: developer tools (also in the PDF window). | index.html:4319 | n/a | – | no browser inside, so no developer tools |
| Y62 | Ctrl+A: selects only inside the focused field, or the raw log/issue list if that was clicked last; never the whole window. | index.html:4374, index.html:4372 | done | app/src/comp.rs `select_raw` | e2e keys (raw log) |
| Y63 | Ctrl+H, Ctrl+Shift+H: Home. | index.html:4325 | done | app/src/app.rs `shortcut` | e2e strip, overleaf |
| Y64 | Ctrl+T: Home when the editor does not have the focus (in the editor: `\text{…}`). | index.html:4326, index.html:1619 | done | app/src/app.rs `shortcut` | e2e keys |
| Y65 | Ctrl+W: close the project tab (asks for unsent Overleaf changes); an open Home dialog is only closed. | index.html:4326, shell.html:301 | done | app/src/app.rs `shortcut` | e2e strip, overleaf |
| Y66 | Ctrl+1 … Ctrl+8: project tab by position, Ctrl+9: last project tab. | index.html:4326, shell.html:309 | done | app/src/app.rs `shortcut` | e2e strip, overleaf |
| Y67 | Ctrl+Shift+Tab: switcher between projects (most recently used first), release Ctrl opens. | index.html:4324, shell.html:301 | done | app/src/app.rs `shortcut` | e2e strip, overleaf |
| Y68 | Esc: closes dialog, find bar, PDF search, tab overview, pane drag, suggestion list, depending on the focus. | index.html:4321 | done | app/src/app.rs, panes.rs, rc-editor | e2e tabs, settings, split |
| Y69 | Shift does not matter for Ctrl+S, Ctrl+Enter, Ctrl+O, Ctrl+L, Ctrl+, ; Ctrl+N without Shift does nothing. | index.html:4328 | done | app/src/app.rs, proj.rs `shortcut` | e2e keys (Ctrl+Shift+L, Ctrl+N) |
| Y70 | macOS only: application menu (File, View); on Windows there is no menu bar and all shortcuts are handled by the window. | index.html:6976 | n/a | – | macOS is not built; no menu bar on Windows, as in the old app |
| Y71 | Editor-only shortcuts, listed in the editor inventory: Ctrl+Shift+B bold, Ctrl+I italic, Ctrl+T text, Ctrl+/ comment, Tab/Shift+Tab indent, undo/redo, clipboard. | index.html:1617, index.html:1620 | partly | app/src/proj.rs, app.rs `shortcut` | written after the old code, not tried as a set; editor keys are tested in rc-editor |

### Ctrl+Tab overview

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y72 | Ctrl+Tab opens a centred overview (320–520 px, max 70 % height, light dim, 2 px blur) of all tabs grouped `Editor tabs · <project>`, `PDF tabs`, `Panels` (Claude, Review, Files), `Projects` (other projects, Home). | index.html:4768, index.html:662 | done | app/src/switcher.rs, proj.rs `overview` | e2e tabs, unit test; the blur behind it is left out; Y78/Y79 written after the old code, not tried |
| Y73 | The first press selects the tab used before the current one, so a quick Ctrl+Tab flips between two tabs; used order is noted 250 ms after a change (max 80). | index.html:4786, index.html:4359 | done | app/src/switcher.rs, proj.rs `overview` | e2e tabs, unit test; the blur behind it is left out; Y78/Y79 written after the old code, not tried |
| Y74 | While Ctrl is held: Tab next, Shift+Tab back (wraps, key repeat ignored), release Ctrl opens, Esc or losing the window focus cancels. | index.html:4744, index.html:4801, index.html:4813 | done | app/src/switcher.rs, proj.rs `overview` | e2e tabs, unit test; the blur behind it is left out; Y78/Y79 written after the old code, not tried |
| Y75 | Mouse: hover marks an entry, click opens it, click outside cancels. | index.html:4798 | done | app/src/switcher.rs, proj.rs `overview` | e2e tabs, unit test; the blur behind it is left out; Y78/Y79 written after the old code, not tried |
| Y76 | Entries show type badge, name, unsaved dot, subtitle (folder/path) and colour dot; footer hint `Tab: next · Shift+Tab: back · release Ctrl to open · Esc: cancel`. | index.html:4791 | done | app/src/switcher.rs, proj.rs `overview` | e2e tabs, unit test; the blur behind it is left out; Y78/Y79 written after the old code, not tried |
| Y77 | Type badges differ in colour, shape and glyph: TeX teal italic, built PDF red page, external PDF dashed red with ↗, Claude orange circle ✳, Review gold, Files/Project violet folder, Home slate house, Bib yellow book, image blue, other files grey with extension. | index.html:4753, index.html:671 | done | app/src/switcher.rs, proj.rs `overview` | e2e tabs, unit test; the blur behind it is left out; Y78/Y79 written after the old code, not tried |
| Y78 | `PDF tabs` appear only with reference PDFs or when the PDF shares an area; `Files` only when it shares an area; `Review` only for Overleaf projects. With fewer than 2 entries nothing opens. | index.html:4360, index.html:4783 | done | app/src/switcher.rs, proj.rs `overview` | e2e tabs, unit test; the blur behind it is left out; Y78/Y79 written after the old code, not tried |
| Y79 | Opening a panel entry shows it wherever it is (also closed or folded) and focuses it. | index.html:4805 | done | app/src/switcher.rs, proj.rs `overview` | e2e tabs, unit test; the blur behind it is left out; Y78/Y79 written after the old code, not tried |

### Side-by-side view of two projects

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y80 | Two projects share one window: one toolbar and one file panel at the left edge (of the active project), each project shows its editor half; the PDF is a tab there. Clicking a half makes it active. | index.html:4847, index.html:4849 | done | app/src/app.rs `split_ui` | e2e split; toasts are centred in the window, not in the half |
| Y81 | The shared file panel (default 240 px) is resized at its right edge: 170 px to 35 % of the window; width and hidden state apply to both projects. | index.html:4615, index.html:4469 | done | app/src/app.rs `split_ui` | e2e split; toasts are centred in the window, not in the half |
| Y82 | Dialogs, the Ctrl+Tab overview and popups cover the whole window, not only their half; toasts are centred in their half. | index.html:4622, index.html:154 | done | app/src/app.rs `split_ui` | e2e split; toasts are centred in the window, not in the half |
| Y83 | After leaving the view the normal layout of each project is back and the PDF is fitted to the width again (300 ms). | index.html:4847 | done | app/src/app.rs `split_ui` | e2e split; toasts are centred in the window, not in the half |

### Context menus (native menus)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y84 | Text fields keep the system menu; no menu over dialogs or the suggestion list; the editor has its own menu (editor inventory). `Show in Explorer` is the Windows label. | index.html:5013, index.html:4868 | done | app/src/files.rs, panes.rs | entries compared with the old menus; written after the old code, not tried one by one |
| Y85 | Folder in the tree: New file here…, New folder here… \| Rename…, Move to Trash \| Copy path, Show in Explorer. | index.html:4906 | done | app/src/files.rs | e2e menus, files |
| Y86 | File in the tree: Open, Set as main document (.tex, not main), Insert \input{…} at cursor / Insert \includegraphics{…} at cursor \| Rename…, Duplicate, Move to Trash (disabled for main) \| Copy path, Open with default app, Show in Explorer. | index.html:4916 | done | app/src/files.rs | e2e menus, files; Open with default app and Show in Explorer not tried |
| Y87 | `Insert …` writes `\input{path}` or `\includegraphics[width=0.8\linewidth]{path}` at the caret; without an open text file: `Open a .tex file first`. | index.html:4875 | done | app/src/files.rs | e2e menus (\input) |
| Y88 | Empty area of the file panel: New file…, New folder…, Refresh \| Show in Explorer (project), Show/Hide build folder \| Hide file sidebar \| Close project. | index.html:4933 | done | app/src/files.rs | e2e menus |
| Y89 | Outline entry: Go to section \| Hide file sidebar. | index.html:4930 | done | app/src/files.rs | e2e menus |
| Y90 | Editor tab: Close, Close others, Close all \| Reveal in file tree, Copy path, Show in Explorer \| Change color ▸ (7 colours, No color; current one marked). | index.html:4948, index.html:2860 | done | app/src/panes.rs, proj.rs `close_file` | e2e tabs; better than old: nothing typed is lost |
| Y91 | `Close others` and `Close all` drop the tabs without saving first; an edit younger than the 250 ms autosave can be lost — fix this in the port. | index.html:4881 | done | app/src/panes.rs, proj.rs `close_file` | e2e tabs; better than old: nothing typed is lost |
| Y92 | Pinned bibliography tab: Change color ▸ \| Copy path. | index.html:4946 | done | app/src/panes.rs | e2e menus |
| Y93 | Docked PDF tab: only the disabled entry `Compiled PDF — always green`. | index.html:4946 | done | app/src/files.rs, panes.rs | entries compared with the old menus; written after the old code, not tried one by one |
| Y94 | Claude panel: Copy (enabled with selection) \| Attach files…, Fix compile error with Claude, New chat, Open Claude Code terminal / Back to the chat, Hide panel. | index.html:4959 | done | claude-ui | see 80-claude |
| Y95 | Project button: Projects…, New project… \| Show in Explorer, Close project. | index.html:4965 | n/a | – | the project button never shows in the old Windows app either (project tabs replace it); its entries are in the general menu |
| Y96 | Raw log: Copy, Select all \| Copy whole log. | index.html:4970 | done | app/src/comp.rs | e2e hover (Copy message); the others written after the old code, not tried |
| Y97 | Issue: Go to line, Copy message (with `(file:line)`) \| Recompile. | index.html:4973 | done | app/src/comp.rs | e2e hover |
| Y98 | Compiled PDF: Jump to source here (on a page) \| Zoom in, Zoom out, Fit width, Find in PDF… \| Reload PDF (F5), Open another PDF…, Back to my PDF / Close this PDF (if another is shown) \| Download PDF…, Open PDF in default viewer, Show PDF in folder (disabled without PDF) \| Recompile, Clean build, Show/Hide logs. | index.html:4994 | done | pdfview/src | kittests of rc-pdfview |
| Y99 | Reference PDF: Zoom in, Zoom out, Fit width, Find in PDF… (on a page) \| Reload from disk (F5), Open another PDF…, Back to my PDF, Close this PDF \| Open PDF in default viewer, Show in Explorer, Copy path (backslashes on Windows) \| Change color ▸ (on its tab). | index.html:4983 | done | pdfview/src | kittests of rc-pdfview |
| Y100 | Everywhere else (general menu): Recompile, Clean build (recompile from scratch) \| Projects…, New project…, Close project \| Show/Hide file sidebar, Reset panel sizes, Show/Hide logs, My dictionary…, Settings…. | index.html:4886 | done | app/src/files.rs `general_at` | e2e menus |
| Y101 | `Copy …` entries confirm with the toast `Copied`. `Copy path` in the tree copies the path relative to the project. | index.html:4869 | done | app/src/g.rs | e2e menus |

### Motion and look

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y102 | Animations 140–260 ms with a spring or ease curve, never on the typing path; all off with the system setting "reduce motion". | index.html:644, theme.css:65 | partly | ui/src, app/src | written after the old values; not compared in motion; the blur behind switcher and overview is left out |
| Y103 | Buttons lift 1 px on hover and shrink to 96 % when pressed; keyboard focus shows a 2 px accent ring. | index.html:704, theme.css:43 | partly | ui/src, app/src | most animations; opening panes and changing project tabs are without one |
| Y104 | Fonts: Inter (UI, 13.5 px) and JetBrains Mono (code), both bundled; scrollbars 11 px, thin rounded thumb. | theme.css:14, theme.css:24 | done | ui/src | bundled, pictures |

## Claude Code panel (terminal tabs and chat)

Two views in one panel: **terminal view** (default at every start: real `claude` CLI in pseudo-terminals) and **chat view** (own UI on Claude Code's stream-json protocol). Both end with the project tab.


### Panel and availability

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A01 | Ctrl+J toggles the panel; if it is open but hidden behind another tab of its pane or collapsed, the shortcut brings it to the front instead. | index.html:5049 | partly | app/src/claude.rs `toggle_claude` | Read only. |
| A02 | Toolbar button "Claude" (orange ✳ logo, tooltip "Claude (Ctrl+J)", label hidden at ≤ 900 px) toggles it; highlighted while open. | index.html:753, 5565, 4548 | partly | app/src/topbar.rs | Read only. |
| A03 | Header: draggable grip with logo + "Claude" (moves the panel to another pane), chat title button (chat view only), "New chat" (+), terminal/chat switch (`>_` icon, lit in terminal view), ✕ "Hide (Ctrl+J)". | index.html:831 | done | claude-ui/src/panel.rs `header` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons, unfold_menu_offline; pictures compared with the old app. Moving the panel to another pane is the app's part (layout). |
| A04 | Open/closed state is saved (`claudeOpen`) and restored when a project opens; the CLI starts only when the panel is really visible for the first time. | index.html:5052, 4551 | partly | app/src/claude.rs, claude-ui/src/panel.rs `ui` | The panel starts the program only when it is drawn (terminal_tabs); saving the state was read only. |
| A05 | Opening moves the keyboard focus to the terminal (terminal view) or the input box (chat view). | index.html:5048 | done | claude-ui/src/panel.rs `focus` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs, chat_input |
| A06 | No project: note "Open a project first — Claude then works in its folder." | index.html:5058, 5594 | done | claude-ui/src/panel.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): notes_and_fix, picture |
| A07 | CLI search order: `~/.local/bin/claude.exe`, `%APPDATA%/npm/claude.cmd`, `%LOCALAPPDATA%/Programs/claude/claude.exe`, then `where claude`; repeated on each new chat until found. | electron/main.js:284; index.html:5606 | partly | term/src/cli.rs `find` | Same places and order; only the Linux places were tried. |
| A08 | CLI missing: amber note "Claude Code is not installed. Install it once (PowerShell), then click + …" with the command `irm https://claude.ai/install.ps1 \| iex` (selectable). In terminal view a plain cmd tab opens instead. | index.html:5060, 5607, 5627 | partly | claude-ui/src/panel.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): notes_and_fix; pictures compared with the old app. The plain shell tab was tried on Linux, not with cmd. |
| A09 | Offline (DNS lookup of api.anthropic.com fails): note "No internet connection. Claude needs the internet — everything else in Cortex keeps working offline." | index.html:5061; electron/main.js:291 | done | claude-ui/src/panel.rs, term/src/cli.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): unfold_menu_offline (offline is simulated), picture. The text says "rustyCortex". |
| A10 | Switch button changes between terminal and chat view; terminals keep running, the chat process too. The view is not saved. | index.html:5567 | done | claude-ui/src/panel.rs `set_terminal` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): unfold_menu_offline |
| A11 | Context menu in the panel: Copy (enabled with a selection), Attach files…, Fix compile error with Claude, New chat, "Back to the chat" / "Open Claude Code terminal", Hide panel. | index.html:4956 | partly | claude-ui/src/panel.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): unfold_menu_offline shows the menu; not every entry was clicked. |
| A12 | Opening another project in the same view, or closing the tab, ends all terminals and the chat process (whole process tree). | index.html:5595, 5718; electron/main.js:281 | partly | claude-ui/src/panel.rs `stop_all`, term/src/terminal.rs `kill` | `crates/term/tests/pty.rs` (Linux and Windows runner): kill_ends_the_tree; `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): notes_and_fix (project closed). Process tree on Windows not looked at separately. |

### Terminal view: terminal

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A13 | Real pseudo-terminal (ConPTY) with colours, 5000 lines scrollback, blinking cursor, JetBrains Mono 13 px, line height 1.15. TERM `xterm-256color`, truecolor. | index.html:5614; electron/main.js:266 | partly | term/src/terminal.rs, claude-ui/src/view.rs | `crates/term/tests/pty.rs` (Linux and Windows runner), `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): heavy_output (100 000 lines in about 1 s, debug build), pictures compared with the old app. ConPTY itself runs in the first test; the drawn terminal was tried on Linux only. |
| A14 | Colours come from the app theme (panel background, ink, accent cursor, selection grey 35 %) and change live with it. | index.html:5043, 4737 | partly | claude-ui/src/view.rs | Dark and light pictures; the change while running was not tried. |
| A15 | On Windows a tab runs `cmd.exe /k "<claude.exe>"` (so the shell stays after Claude ends) in the project folder; other systems use the login shell. TeX folders are in PATH. | index.html:5632 | done | term/src/terminal.rs `SpawnOpts` | `crates/term/tests/pty.rs` (Linux and Windows runner): claude_command_line (path with blanks and brackets). |
| A16 | Fit: columns/rows follow the panel; the pty is resized only when the size really changed and 150 ms after the last change (a burst of resizes makes Claude Code print its last message twice). | index.html:5582 | done | term/src/terminal.rs `resize` | `crates/term/tests/pty.rs` (Linux and Windows runner): resize_reaches_the_program_once_settled |
| A17 | Never fewer than 2×2 cells; hidden panel or tab is not resized. | index.html:5584; electron/main.js:277 | partly | term/src/terminal.rs, claude-ui/src/view.rs | Same limits; read only for the hidden tab. |
| A18 | Process ended: grey line "[session ended]"; the tab stays until closed. | index.html:5633 | done | term/src/terminal.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs |
| A19 | Ctrl+C with a selection copies it, without selection it is sent (interrupt). | index.html:5619 | done | claude-ui/src/view.rs, claude-ui/src/keys.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): selection_wheel_links; keys.rs like_xterm |
| A20 | Ctrl+V pastes clipboard text as bracketed paste (CRLF → LF). Without text in a Claude tab it sends Alt+V (`ESC v`; elsewhere Ctrl+V) so Claude Code takes the picture from the clipboard itself. | index.html:5620 | partly | claude-ui/src/view.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs (text). The key for a picture is sent the same way, but was not tried with the real program. |
| A21 | With the terminal focused, every key it can encode goes only to the terminal: Esc, arrows, Tab, Shift+Tab, Ctrl+A…Z and Ctrl+3…8. So Ctrl+J, Ctrl+T, Ctrl+W, Ctrl+B, Ctrl+Tab and Ctrl+Shift+Tab do not trigger the app there (xterm.js 6 stops these events; read from its source, not tried in the app). Ctrl+Shift+H / R / M / G, Ctrl+1, 2, 9 still reach the app. | index.html:5618, 4318 | done | claude-ui/src/keys.rs `takes` | keys.rs: app_shortcuts, like_xterm; `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs. On Windows AltGr counts as Ctrl+Alt: Ctrl+Alt+letter without a character is not sent. |
| A22 | Shift+PageUp / PageDown scroll the terminal's scrollback; typing jumps back to the bottom. | index.html:5614 | done | claude-ui/src/view.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): selection_wheel_links |
| A23 | Mouse selection, wheel scrolling, double-click word selection, and mouse reporting to programs, as xterm.js provides. | index.html:5614 | done | claude-ui/src/view.rs, claude-ui/src/keys.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): selection_wheel_links (word, wheel, full-screen programs, mouse reports); keys.rs reports. Extra: Ctrl+click opens an address. |

### Terminal view: tabs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A24 | Tab bar with any number of tabs of two kinds: Claude Code (round orange ✳) and shell (dark square, green `>_`); width up to 190 px, scrolls horizontally, active tab scrolled into view. | index.html:5658, 387 | done | claude-ui/src/panel.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs; pictures compared with the old app |
| A25 | First opening starts exactly one Claude tab, even if two triggers arrive at once. | index.html:5591 | done | claude-ui/src/panel.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs, notes_and_fix ("Fix" together with the first opening gives one tab) |
| A26 | Click selects and focuses; ✕ (visible on hover / active tab) or middle click closes and kills its process tree; the neighbour becomes active. | index.html:5678, 5683, 5648 | done | claude-ui/src/panel.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs (click, middle click) |
| A27 | Double click opens the "Rename tab" dialog. Tooltip: "<name> — Claude Code / terminal", "Double-click to rename · middle-click to close". | index.html:5684, 5660 | done | claude-ui/src/panel.rs `rename_dialog` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs, picture |
| A28 | "+" at the end opens a menu: "New Claude Code chat"; submenu "Continue a Claude Code chat" with the 12 latest chats (title cut at 60 characters, age) or "No earlier chats"; "New terminal (cmd)". | index.html:5669 | partly | claude-ui/src/panel.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs shows the menu; the submenu was read only. On Linux the last entry says "(shell)". |
| A29 | Continuing a chat starts `claude --resume <id>`; the tab is named after its title. | index.html:5626, 5673 | partly | claude-ui/src/panel.rs, term/src/terminal.rs | `crates/term/tests/pty.rs` (Linux and Windows runner): claude_command_line checks `--resume`; the way from the menu was read only. |
| A30 | "+" in the panel header opens a new Claude tab directly. | index.html:5522 | done | claude-ui/src/panel.rs `new_chat` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons, while_claude_works |
| A31 | Tab names: "New chat" for Claude, "cmd · <project>", "cmd · <project> 2" … for shells. | index.html:5628, 5636 | done | claude-ui/src/panel.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs |
| A32 | A Claude tab names itself once from the first typed or pasted prompt: at least 3 characters with a letter, not starting with `/` or `!`. Backspace, Ctrl+U, Ctrl+C and escape sequences are followed. A manual name is never replaced. | index.html:5690 | done | term/src/names.rs | names.rs unit tests; `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs |
| A33 | Short name rule: first sentence, German/English filler words at the start removed, at most 4 words / 28 characters, no trailing filler word, hard limit 32, first letter capital, fallback "Chat". | index.html:5703 | done | term/src/names.rs | names.rs unit tests |
| A34 | All tabs closed: "No terminal open" with buttons "✳ Claude Code" and ">_ Terminal". | index.html:5662 | done | claude-ui/src/panel.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs, picture |

### Files into the panel

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A35 | Dragging files from Explorer or from the file tree over the panel shows a dashed overlay "Drop to attach". | index.html:5525, 375 | partly | claude-ui/src/panel.rs `drop_at`, app/src/claude.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): notes_and_fix, picture. Dragging from Explorer was not tried. |
| A36 | Terminal view: dropped / attached files are typed as paths (backslashes, quoted when they contain spaces, trailing space, not submitted) into the active Claude tab, else the first Claude tab, else the active tab. | index.html:5536, 5717 | partly | claude-ui/src/panel.rs `attach` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): terminal_tabs (one Claude tab; quotes, blanks). Backslashes on Windows not tried. |
| A37 | No running tab: toast "Open a Claude Code tab first, then drop the files again". | index.html:5539 | done | claude-ui/src/panel.rs `attach` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): while_claude_works |
| A38 | Chat view: files become attachments. Paperclip button and "Attach files…" open a native multi-file dialog; same rules in both views. | index.html:5523, 5532 | partly | claude-ui/src/chatui.rs, app/src/claude.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input, chat_buttons. The native dialog was not tried. |

### Fix with Claude

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A39 | Triggers: "Fix error" button in the panel, buttons at error entries in the log / issue cards, context menu. Opens the panel if needed. | index.html:5543, 5564, 3400, 3403 | partly | app/src/claude.rs `fix`, app/src/comp.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons (button in the panel). The step in the app itself was read, not tried by the panel's tests. |
| A40 | Prompt contains message, file, line, 3 source lines around it, a log excerpt (max. 2500 characters), main document and build folder. The Rust app must name its own build folder here. | index.html:5549, 5552 | done | term/src/chat.rs `FixInfo` | `crates/term/tests/chat.rs` (Linux and Windows runner): attachments_and_fix_prompt |
| A41 | No error: toast "No compile error to fix". | index.html:5546 | partly | app/src/claude.rs `fix` | Read only. |
| A42 | Terminal view: uses the active or first Claude tab, else opens one named "Fix compile error" (waits up to 5 s for the pty + 1.2 s for start-up), pastes and submits. | index.html:5554 | done | claude-ui/src/panel.rs `fix` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): notes_and_fix |
| A43 | Chat view: sent as a message; while Claude works: toast "Claude is still working — try again when it is done". | index.html:5562 | done | claude-ui/src/panel.rs `fix` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): while_claude_works |

### Chat view: start, history

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A44 | Welcome screen: large logo, "Claude in <project>", three suggestions (Fix the compile errors, Check spelling & grammar, Make a LaTeX table from data) that send on click. | index.html:5069 | done | claude-ui/src/chatui.rs `welcome` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons; pictures compared with the old app |
| A45 | Below: "Continue a chat" with the 4 latest chats and "All N chats…". | index.html:5073 | partly | claude-ui/src/chatui.rs `welcome` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_pictures_and_cards (pictures compared with the old app); a click on these rows was not tried. |
| A46 | Title button shows the chat title (first 80 characters of the first message, "New chat" before) and opens the history list. | index.html:5085, 5486 | done | claude-ui/src/panel.rs, claude-ui/src/chatui.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_pictures_and_cards |
| A47 | History popup: search field (focused), "＋ New chat", chats with age (now, min, h, d), current one highlighted; Enter opens the first, Escape or click outside closes; "No match" / "No earlier chats in this project". | index.html:5086 | done | claude-ui/src/chatui.rs `history` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_pictures_and_cards (search, Enter); pictures compared with the old app. Closing with Esc or a click outside was read only. |
| A48 | Chats come from Claude Code's own store `~/.claude/projects/<path with non-alphanumerics as ->/*.jsonl`, including those from terminal, VS Code and subfolders (confirmed by the recorded cwd); 60 newest. | electron/main.js:294, 313 | done | term/src/sessions.rs `list` | `crates/term/tests/chat.rs` (Linux and Windows runner): stored_chats |
| A49 | Chat title: custom title, else summary, else first prompt (120 characters); chats without a real prompt are left out; only the first 4 MB per file are read. | electron/main.js:320 | done | term/src/sessions.rs | `crates/term/tests/chat.rs` (Linux and Windows runner): stored_chats; the 4 MB limit was read only. |
| A50 | Opening a chat shows its messages, tool cards and attachments (no animation, edits collapsed), then "Chat continued — Claude remembers everything above."; the next message resumes it with `--resume`. | index.html:5104 | done | term/src/sessions.rs `transcript`, term/src/chat.rs `open` | `crates/term/tests/chat.rs` (Linux and Windows runner): stored_chats; `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_pictures_and_cards |
| A51 | While Claude works opening another chat is refused: "Claude is still working — stop it first". | index.html:5106 | done | claude-ui/src/chatui.rs `open_session` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): while_claude_works |
| A52 | "New chat" button, `/clear` and `/new` stop the process and show the welcome screen. | index.html:5138, 5481 | done | claude-ui/src/panel.rs `new_chat` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input, chat_buttons |

### Chat view: messages

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A53 | User bubble right aligned (max. 88 %, accent gradient, white), images as 56 px thumbnails, other files as chips. | index.html:5161, 409 | done | claude-ui/src/list.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input, picture |
| A54 | Answers stream in as Markdown: code blocks, inline code, bold, italic, headings 1–3, bullet and numbered lists, http(s) links (open in the browser). | index.html:5165, 5353 | done | claude-ui/src/md.rs, claude-ui/src/list.rs | md.rs unit tests; pictures compared with the old app. Opening a link was read only. |
| A55 | View follows the text only when it is less than 160 px from the bottom. | index.html:5158 | partly | claude-ui/src/list.rs `follow` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): long_chat scrolls away and back; the 160 px limit was read only. |
| A56 | Three bouncing dots while Claude works. | index.html:5154 | done | claude-ui/src/list.rs | Pictures compared with the old app |
| A57 | Thinking: collapsed block "Thinking…" with pulsing dot, afterwards "Thought for N s", text can be unfolded. | index.html:5221 | done | claude-ui/src/list.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): unfold_menu_offline, picture |
| A58 | Tool call card: status dot (pulsing, green, red), label (Read, Edit, Write, Run, Search, Find files, Plan, Fetch, Web search, Agent, Edit notebook; MCP names without prefix), relative path / command; click unfolds (max. 320 px high). | index.html:5187, 5200 | done | claude-ui/src/list.rs, term/src/chat.rs `tool_label` | `crates/term/tests/chat.rs` (Linux and Windows runner): a_whole_turn_with_permission; pictures compared with the old app |
| A59 | Edits show a red/green diff and are unfolded at once; Write shows the first 60 lines; Plan shows ✓ › ○ items; Run shows command and description; others JSON up to 3000 characters. | index.html:5189, 5204 | partly | claude-ui/src/list.rs `tool_body` | Edit and Run: pictures compared with the old app. Write, plan list and other tools were read only. |
| A60 | Output of commands and errors is shown up to 4000 characters. | index.html:5212 | partly | claude-ui/src/list.rs, term/src/chat.rs | `crates/term/tests/chat.rs` (Linux and Windows runner): a_whole_turn_with_permission (output kept); the limit was read only. |
| A61 | After an edit or command of Claude: changed files are merged into open editors at once (also while typing), the tree is refreshed and a compile starts 700 ms later. | index.html:5216 | partly | term/src/chat.rs `Touched`, app/src/claude.rs | `crates/term/tests/chat.rs` (Linux and Windows runner) and `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): the event comes. The step in the app itself was read, not tried by the panel's tests. |
| A62 | Errors in a red box, notes centred small; text in the chat can be selected and copied. | index.html:5160, 419 | done | claude-ui/src/list.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): long_chat_stays_fast_and_text_can_be_copied |

### Chat view: input

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A63 | Input grows from 44 to 220 px; Enter sends, Shift+Enter new line, no sending while an IME composes; placeholder "Ask Claude… (paste images, text or files with Ctrl+V)". | index.html:5467, 5476, 842 | done | claude-ui/src/chatui.rs `edit_field` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input; pictures compared with the old app. The box also grows with the two-line hint, which the old app cuts off. |
| A64 | Send button disabled while empty; while Claude works and the input is empty it is a red Stop button. | index.html:5151, 5157, 5478 | done | claude-ui/src/chatui.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons; pictures compared with the old app. Stop: while_claude_works. |
| A65 | Messages can be sent while Claude works; they are queued. | index.html:5493 | done | term/src/chat.rs `send` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): while_claude_works |
| A66 | Stop: button or Escape. Asks the CLI to interrupt (3 s), else kills it; the panel is free again after 4 s at the latest. Open question cards become "Cancelled". | index.html:5243, 5475 | done | term/src/chat.rs `interrupt` | `crates/term/tests/chat.rs` (Linux and Windows runner): stop_crash_and_resume; `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input (Esc). The 4 s limit was read only. |
| A67 | Each message (not `/commands`) silently adds the open file, caret line, main document and build folder; this line is hidden in the history. | index.html:5488, 5115 | done | term/src/chat.rs `context_line` | `crates/term/tests/chat.rs` (Linux and Windows runner): a_whole_turn_with_permission, stored_chats |
| A68 | "/" at the start opens a command list: clear, compact and the CLI's own commands (after the first start), names starting with the text first, 40 at most. | index.html:5441 | done | claude-ui/src/chatui.rs `update_pop` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_pictures_and_cards; pictures compared with the old app |
| A69 | "@" opens a list of project files (30 at most, file name matches first) and inserts the path. | index.html:5447 | done | claude-ui/src/chatui.rs `update_pop` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_pictures_and_cards; pictures compared with the old app |
| A70 | In the list: Up/Down wrap, Enter or Tab take, Escape or losing focus (120 ms) closes, click takes. | index.html:5465, 5470 | done | claude-ui/src/chatui.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_pictures_and_cards (Down, Tab, Enter), chat_buttons (click). Esc and losing the focus were read only. |

### Chat view: attachments

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A71 | Attachments show as chips (30 px thumbnail or file type badge, name, ✕) above the input; kept in memory, no temporary files. | index.html:5412 | done | claude-ui/src/chatui.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input, picture; the ✕ was not clicked. |
| A72 | Allowed: PNG/JPEG/GIF/WebP, PDF, text files (by extension, or < 400 kB without NUL bytes in the first 4000); else toast "<name>: this file type cannot be sent to Claude". | index.html:5418 | done | term/src/chat.rs `Attachment::from_bytes` | `crates/term/tests/chat.rs` (Linux and Windows runner): attachments_and_fix_prompt; `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input. New limit: 32 MB per file, with a message. |
| A73 | Ctrl+V takes images, files copied in Explorer, and text. | index.html:5428 | partly | claude-ui/src/chatui.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input (text, picture). Files copied in Explorer were not tried. |
| A74 | Pasted text over 4000 characters or 60 lines becomes an attachment "Pasted text (N lines)". | index.html:5433 | done | claude-ui/src/chatui.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input |
| A75 | Sending only attachments sends "See the attachment." | index.html:5492 | done | term/src/chat.rs `send` | `crates/term/tests/chat.rs` (Linux and Windows runner): attachments_and_fix_prompt |

### Chat view: permissions, questions, plans

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A76 | Permission card "Allow <tool>?" with path / command and diff; buttons Allow (focused), the suggestion of the CLI, and Deny. | index.html:5271 | partly | claude-ui/src/chatui.rs `card_foot` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_pictures_and_cards, chat_buttons; pictures compared with the old app. On purpose: "Allow" gets the focus only when the user is in the chat or nowhere, so that Enter meant for the editor approves nothing. |
| A77 | Suggestion texts: "Allow all edits this session", "Allow everything this session", "Allow & switch mode", "Always allow <Tool(rule)>" (rule cut at 28 characters), "Don’t ask again". A mode change updates the mode picker. | index.html:5250, 5291 | done | term/src/chat.rs `suggestion_text` | `crates/term/tests/chat.rs` (Linux and Windows runner): a_whole_turn_with_permission (rule); the other texts were read only. |
| A78 | Text in the input box when denying is sent as the reason: "Denied: <reason>". | index.html:5284 | done | term/src/chat.rs, claude-ui/src/chatui.rs | `crates/term/tests/chat.rs` (Linux and Windows runner): deny_with_reason_question_and_plan; `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons |
| A79 | Answered cards lose their buttons and show the result (green or red). Requests cancelled by the CLI show "Cancelled". | index.html:5262, 5342 | done | claude-ui/src/chatui.rs, claude-ui/src/list.rs | `crates/term/tests/chat.rs` (Linux and Windows runner): deny_with_reason_question_and_plan; pictures compared with the old app |
| A80 | Question card: one or more questions with option buttons (single or multiple choice), a free "Other answer…" field each, "Send answer" / "Skip"; nothing chosen → toast "Pick an answer first". | index.html:5296 | done | claude-ui/src/chatui.rs `card_foot` | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons; pictures compared with the old app. Several questions or multiple choice were read only. |
| A81 | Plan card "Claude’s plan" (Markdown): "Start — edit automatically", "Start — ask before edits", "Keep planning" (input text = feedback). | index.html:5317 | done | claude-ui/src/chatui.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons; `crates/term/tests/chat.rs` (Linux and Windows runner): deny_with_reason_question_and_plan |

### Chat view: mode, model, effort, statistics

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A82 | Mode picker: Ask before edits, Edit automatically (default), Plan mode, Full access; takes effect at once and shows an explaining toast; saved. | index.html:846, 5515, 5041 | done | claude-ui/src/chatui.rs, app/src/claude.rs | `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons; `crates/term/tests/chat.rs` (Linux and Windows runner) |
| A83 | Model picker: Default, Opus, Sonnet, Haiku before the first start, then the list reported by the CLI (cached in the settings); changes live, toast "Model: …". | index.html:5040, 5405, 5504 | done | claude-ui/src/chatui.rs, term/src/chat.rs `set_model` | `crates/term/tests/chat.rs` (Linux and Windows runner): stop_crash_and_resume; `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_input (list stored). The picker itself was not clicked. |
| A84 | Effort picker: Auto, Low, Medium, High, Extra-high, Max; restarts the CLI with `--resume` before the next message; toast "Effort: …" with "(from the next message)" while working. | index.html:848, 5510 | done | claude-ui/src/chatui.rs, term/src/chat.rs `set_effort` | `crates/term/tests/chat.rs` (Linux and Windows runner): stop_crash_and_resume; `crates/claude-ui/tests/panel.rs` (Linux, stand-in program): chat_buttons |
| A85 | Below the input: "<n>k context · 5h limit <n>%" from the CLI's usage and rate limit events. | index.html:5333 | done | term/src/chat.rs, claude-ui/src/chatui.rs | `crates/term/tests/chat.rs` (Linux and Windows runner): a_whole_turn_with_permission; pictures compared with the old app |

### Chat view: protocol and failures

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A86 | Runs `claude -p --input-format stream-json --output-format stream-json --verbose --include-partial-messages --permission-prompt-tool stdio --permission-mode <mode> [--model] [--effort] [--resume]` in the project folder; starts with the first message. | index.html:5385 | partly | term/src/chat.rs `args` | `crates/term/tests/chat.rs` (Linux and Windows runner) with a stand-in that speaks the same protocol. The real program was never started, on purpose. |
| A87 | Handshake `initialize` (30 s) delivers models and commands; other control requests time out after 8 s. | index.html:5232, 5404 | partly | term/src/chat.rs | `crates/term/tests/chat.rs` (Linux and Windows runner): models and commands arrive; the time limits were read only. |
| A88 | CLI ends unexpectedly: red message "Claude Code stopped (exit n): <last 600 characters of its error output>"; the next message starts it again with the same chat. | index.html:5397 | done | term/src/chat.rs | `crates/term/tests/chat.rs` (Linux and Windows runner): stop_crash_and_resume |
| A89 | Plan mode denials add the note "Plan mode: Claude did not change anything. …". | index.html:5381 | partly | term/src/chat.rs | Read only. |
| A90 | Unknown control requests are answered with "Not supported by Cortex" instead of hanging. | index.html:5273 | done | term/src/chat.rs | `crates/term/tests/chat.rs` (Linux and Windows runner): deny_with_reason_question_and_plan. The answer says "Not supported by rustyCortex". |

## Overleaf synchronisation (Git bridge)

**How it was checked:** the tests named below ran on Linux and on the Windows runner (run 51649310498; `special_cases` and `comment_needs_sync` were added later and ran only on Linux so far). "Read only" = the code was compared with the old one, nothing ran. Everything ran against local stand-ins, never the real Overleaf.

Overleaf projects are Git clones of `https://git.overleaf.com/<id>`; the real service is never used for testing (local bare repository, `tests/overleaf.test.js`).


### Toolbar button and state

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O01 | The Overleaf group (button + ▾) is only visible for projects with the Git remote `overleaf`; it appears by itself after the first status check. | index.html:5735, 750 | done | review-ui/src/bar.rs `group`, app/src/topbar.rs | app/e2e/overleaf.json; `crates/review-ui/src/tests.rs`: panel_and_toolbar |
| O02 | Main button: sync icon, "Overleaf", status line under it; the status line is hidden below 1100 px window width, the whole text below 900 px (icon only). | index.html:59, 66 | done | review-ui/src/bar.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar, light_and_narrow (1050 and 850 px); pictures compared with the old app |
| O03 | States: green "Up to date · <age>"; accent "N changes to upload" with number badge; amber "Last sync failed — retry" with "!"; amber "Conflicts to resolve" with "!". | index.html:5728 | done | review-ui/src/bar.rs | `crates/review-ui/src/tests.rs`: windows, panel_and_toolbar; pictures compared with the old app. "Last sync failed" was read only. |
| O04 | Age text: just now (< 45 s), N min ago, N h ago, then the date; "never". | index.html:5727 | done | review-ui/src/date.rs | review-ui `date::tests` |
| O05 | While syncing: "Syncing…", icon spins, button disabled. | index.html:5745, 5822 | partly | review-ui/src/bar.rs | Disabled state and text: picture overleaf-syncing. The turning icon was read only. |
| O06 | Status is offline (git status + commits ahead of the last known remote) and is refreshed when a project opens, after a sync and every 20 s while the window has focus — not after each save, so the count can lag up to 20 s. | electron/overleaf.js:227; index.html:5735, 6585 | partly | review-ui/src/engine.rs, review-ui/src/flows.rs `status` | Opening and after a sync: `crates/review-ui/src/tests.rs`: sync. The 20 s interval was read only. |
| O07 | Tooltip: "Sync now: download your colleagues’ changes from Overleaf and upload yours", or with conflicts "Some files collide with your colleagues’ changes — click to resolve". | index.html:5746 | partly | review-ui/src/bar.rs | Read only. |
| O08 | ▾ opens an info card (right aligned, 6 px below): project name and id, status, last sync (date and time), not uploaded files / change sets, last error code and age, folder. | index.html:5750 | done | review-ui/src/bar.rs info card | `crates/review-ui/src/tests.rs`: panel_and_toolbar; pictures compared with the old app. The line for the last error was read only. |
| O09 | Info card: switch "Show Overleaf comments and changes", text on the current mode (Edit / Review), buttons "Sync now" or "Resolve conflicts", "Open in Overleaf", "Show folder". | index.html:5763 | done | review-ui/src/bar.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar (switch, Show folder); the other buttons were read only. |
| O10 | Info card closes on a second click on ▾ or a click elsewhere, and updates while open. | index.html:5752, 5770 | partly | review-ui/src/bar.rs | Closing after a button: `crates/review-ui/src/tests.rs`: panel_and_toolbar; the rest was read only. |

### Sync run

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O11 | Click on Overleaf: save all files → commit local changes → fetch → merge → push. Never force push, reset or rebase. | index.html:5812; electron/overleaf.js:238 | done | overleaf/src/git.rs `sync`, review-ui/src/flows.rs `sync` | `crates/review-ui/src/tests.rs`: sync, app/e2e/overleaf.json |
| O12 | Opening a linked project syncs first ("Fetching latest changes from Overleaf…", editor locked), then compiles the merged state. | index.html:3911 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sync, app/e2e/overleaf.json |
| O13 | Unreachable at opening: grey status "Overleaf: offline – working locally" and a toast; compile runs normally. Other errors show the error dialog. | index.html:5850 | partly | review-ui/src/flows.rs | The error dialog at opening: `crates/review-ui/src/tests.rs`: offline; the offline message itself was read only (git side: `crates/overleaf/tests/git.rs`: offline). |
| O14 | Without a token: click opens the token dialog and continues afterwards; at opening only the status text "Overleaf: no token saved – click the Overleaf button to set one up". | index.html:5815 | done | review-ui/src/flows.rs, review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows (click, dialog, goes on). Status text at opening read only. |
| O15 | During the sync the editor has a scrim (55 % panel colour) with spinner and text; typing, Enter, Tab, Backspace, Delete, paste, cut, drop, undo are blocked, copying and scrolling work. | index.html:5790, 5799, 81 | partly | review-ui/src/bar.rs `scrim`, app/src/panes.rs | Picture overleaf-syncing; that every single input is blocked was read only (editor read-only mode has its own tests). |
| O16 | While syncing: autosave waits, outside-change checks pause, new/rename/move/delete/import of files is refused with toast "Overleaf sync is running – please wait". | index.html:2510, 2683, 2989 | partly | app/src/proj.rs, app/src/ol.rs | Read only. |
| O17 | All open files are re-read before the editor unlocks; caret, scroll position and tabs stay; files deleted by a colleague close; images reload. Changes from Overleaf are not marked as "changed by another program". | index.html:5773 | done | review-ui/src/flows.rs `take_over` | `crates/review-ui/src/tests.rs`: sync, conflicts; closing of deleted files was read only. |
| O18 | Result toast: "Overleaf: N files updated from Overleaf, your changes uploaded" (parts as needed) or "Overleaf: everything is up to date" (not at opening); status "Synced with Overleaf". | index.html:5841 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sync |
| O19 | Compile starts after a sync that changed files. | index.html:5846 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sync, app/e2e/overleaf.json |
| O20 | Waiting review suggestions are sent first; if that fails nothing is synced (else Git would upload them as normal edits): review dialog, at opening a toast. | index.html:5819, 5829 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sign_in, light_and_narrow; at opening read only. |
| O21 | After a sync the review data are fetched again. | index.html:5854 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sync |
| O22 | Closing or switching the project during a sync: the result is not applied to the other project. | index.html:5831 | done | review-ui/src/flow.rs | Every project has its own engine, results cannot reach another one (read only). |

### Conflicts

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O23 | Conflicts are never resolved by themselves. Dialog "Your changes and Overleaf collide" lists each file with its reason: changed by you and on Overleaf / deleted on Overleaf, changed by you / deleted by you, changed on Overleaf (+ "binary file"). | index.html:5929 | done | overleaf/src/git.rs, review-ui/src/dialogs.rs | `crates/overleaf/tests/git.rs`: keep_mine, deleted_on_one_side, both_versions_of_a_picture; `crates/review-ui/src/tests.rs`: windows; pictures compared with the old app |
| O24 | Per file: "Keep mine" / "Keep deleted", "Take Overleaf’s" / "Accept deletion"; text files also "Compare", "Edit myself", "Mark as resolved"; binary files "Keep both" (saves Overleaf's as `name.overleaf.ext`). | index.html:5937; electron/overleaf.js:303 | done | overleaf/src/git.rs `resolve`, review-ui/src/dialogs.rs | `crates/overleaf/tests/git.rs`: keep_mine, take_theirs, merged_by_hand, both_versions_of_a_picture, deleted_on_one_side; `crates/review-ui/src/tests.rs`: windows |
| O25 | Decided files show "✓ your version kept" etc.; counter "N files left to decide."; "Finish sync" is enabled only when all are decided and then uploads. | index.html:5941, 5954 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows |
| O26 | "Compare": two columns "Your version" / "Overleaf’s version", differing lines red / green. | index.html:5967 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows; pictures compared with the old app |
| O27 | "Edit myself" closes the dialog and opens the file with `<<<<<<< ======= >>>>>>>` marks; toast explains the next step. | index.html:5949 | partly | review-ui/src/dialogs.rs, review-ui/src/engine.rs | Read only. |
| O28 | "Mark as resolved" and "Finish sync" are refused while conflict marks remain in a file. | electron/overleaf.js:247, 309 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: merged_by_hand |
| O29 | "Abort sync" returns exactly to the committed local state, toast "Sync aborted — your files are as before. Colleagues’ changes stay on Overleaf.", recompile. | index.html:5960; electron/overleaf.js:325 | done | overleaf/src/git.rs `abort`, review-ui/src/flows.rs | `crates/overleaf/tests/git.rs`: abort_gives_my_state_back; `crates/review-ui/src/tests.rs`: conflicts |
| O30 | "Later" keeps the state; the button stays amber, compiling is blocked with "Overleaf: resolve conflicts first"; opening such a project shows the dialog again. | index.html:5959, 3223, 3917 | done | review-ui/src/engine.rs, review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: windows, conflicts; opening such a project again was read only. |

### Error and token dialogs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O31 | Error dialog "Overleaf sync did not work": plain message, "Your files in Cortex are unchanged and nothing was deleted.", foldable "Technical details", Close, "Try again", and for token problems "Enter new token…". | index.html:5857 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows; pictures compared with the old app |
| O32 | Separate messages for: Git missing, no token, token rejected, project not found, offline, timeout, rejected, file too large (50 MB), folder exists, not linked, already running, unresolved, marks left, invalid link. | electron/overleaf.js:34, 52 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: messages_of_git, no_token, unknown_project, offline, one_sync_at_a_time, clone_refuses_a_folder_with_files |
| O33 | Token dialog "Overleaf Git token": password field (`olp_…`), explanation, "Open Overleaf settings" (browser), Cancel, Save; Enter saves; invalid format shows an error in the dialog. | index.html:5876 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows, clone_dialog; the error for a bad format was read only. |
| O34 | Token rule: 10–200 characters of letters, digits, `_ . -`; stored only encrypted with Windows DPAPI in the app's data folder; written through a temporary file; refused when no encryption is available. | electron/overleaf.js:341 | done | overleaf/src/store.rs (`~/RustyCortex/.state`) | `store::tests` (rules, encryption; Windows DPAPI: run 51649310498) |

### Download a project ("Get from Overleaf")

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O35 | Dialog "Sync a project with Overleaf": project link, folder name, location with "Choose…", buttons Back and "Download project"; Enter in the link field starts. | index.html:5894 | done | review-ui/src/dialogs.rs `CloneDlg` | `crates/review-ui/src/tests.rs`: clone_dialog; app/e2e/clone.json; "Choose…" read only. |
| O36 | Accepts the 24-digit id, `overleaf.com/project/…`, `/read/…` and the Git link; checked while typing with a red hint. Folder name is preset to "Overleaf-<last 6 of id>" until edited. | index.html:5910; electron/overleaf.js:64 | done | overleaf/src/git.rs `parse_ref`, review-ui/src/dialogs.rs | `crates/overleaf/tests/git.rs`: project_links; `crates/review-ui/src/tests.rs`: clone_dialog |
| O37 | Git missing: error dialog with the download address. No token: token dialog first, then it continues. | index.html:5896, 5918 | partly | review-ui/src/dialogs.rs | No token: `crates/review-ui/src/tests.rs`: clone_dialog. Git missing: read only. |
| O38 | Progress: button "Downloading…", "Connecting to Overleaf…"; then the import review opens the project (main file selection). | index.html:5919, 5923 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: clone_dialog; app/e2e/clone.json (up to the opened project) |
| O39 | Clones into `<folder>.cortex-clone-<pid>` and renames when complete (up to 12 retries, waiting at most 1.5 s each, because of virus scanners); a failed clone leaves nothing behind; a non-empty target is refused untouched. | electron/overleaf.js:209, 73 | done | overleaf/src/git.rs `clone_project` | `crates/overleaf/tests/git.rs`: clone_sets_everything_up, clone_refuses_a_folder_with_files, unknown_project; repeated renaming read only. |

### Closing with unsynced changes

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O40 | Closing a linked project (tab or window) with unsaved, uncommitted, unpushed or conflicting state: files are saved and waiting suggestions sent first, then the dialog "Close “X”?" appears if something is left. | index.html:4816, 4820 | done | review-ui/src/flows.rs `close`, app/src/ol.rs | `crates/review-ui/src/tests.rs`: close, app/e2e/overleaf.json (tab). The window is asked only by the ✕ button; see 95. |
| O41 | Buttons: Cancel, "Close without syncing", "Sync & close" (closes only if everything was uploaded) or "Resolve now" with conflicts. | index.html:4837 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: close, windows; app/e2e/overleaf.json. "Resolve now" read only. |

### Settings → Overleaf

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O42 | Token row: "✓ Token saved (encrypted)" / "No token saved", "Enter token…" / "Replace token…", "Remove". | index.html:5976, 4236 | done | dialogs/src/settings.rs | app/e2e/clone.json (enter, saved, remove) |
| O43 | Checkbox "Show Overleaf comments and changes in the editor" is applied with Save only. | index.html:5989 | partly | dialogs/src/settings.rs | Read only. |
| O44 | Account row: "Checking…", "✓ Signed in to Overleaf as <mail>", "Not signed in", or unknown when offline; "Sign in…" / "Sign in again…", "Sign out". The help text there still claims that Cortex switches Track changes on for the account; the code no longer does (correct it). | index.html:5991, 4240 | partly | dialogs/src/settings.rs, review-ui/src/services.rs | app/e2e/clone.json: "Not signed in", failed sign-in. Signed in, signing out and offline were read only. The wrong help text about Track changes is corrected (deliberate difference). |

### Git details (safety)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O45 | Git is found in PATH, else in `Program Files\Git\cmd` or the per-user install; runs hidden, without prompts, English messages, long paths, unquoted UTF-8 names. | electron/overleaf.js:91, 113 | partly | overleaf/src/git.rs | PATH: all tests; other folders, hidden window and English messages were read only. |
| O46 | The token reaches git only through environment configuration (`GIT_CONFIG_*`, http.extraHeader), never argv, disk or remote URL; it is replaced by ••• in messages and logs. | electron/overleaf.js:118 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: clone_sets_everything_up, offline (no token on disk, in messages or log) |
| O47 | Time limits: 180 s for network commands, 60 s for local ones; the process tree is killed then. | electron/overleaf.js:28, 104 | partly | overleaf/src/git.rs | Read only. |
| O48 | `.git/info/exclude` gets `build/`, `.cortex.json`, `.cortex-*`, `.galley.json`; `.gitignore` stays untouched. The Rust app must add its own build folder and metadata files as well and keep the old entries. | electron/overleaf.js:26, 157 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: clone_sets_everything_up, edits_reach_overleaf_but_build_files_never |
| O49 | `core.autocrlf=false` so files stay byte-identical; author name / mail only set when missing. | electron/overleaf.js:163 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: clone_sets_everything_up, only_downloading_makes_no_merge_commit |
| O50 | Commit messages "Cortex: changes from <user>" and "Cortex: merge changes from Overleaf". | electron/overleaf.js:182, 266 | done | overleaf/src/git.rs | Texts are the same as in Cortex ("Cortex: …"); read only. |
| O51 | Before each sync a backup ref `refs/cortex/backup/<time>` is set; the newest 30 are kept. | electron/overleaf.js:170 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: backup_refs_hold_my_state_and_are_limited |
| O52 | Nothing local to upload: fast-forward without a merge commit. | electron/overleaf.js:261 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: only_downloading_makes_no_merge_commit |
| O53 | Push rejected (colleague was faster): fetch, merge and push again, up to 2 more times. | electron/overleaf.js:284 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: a_colleague_is_faster |
| O54 | One sync per folder at a time (path case-insensitive), a second is refused. | electron/overleaf.js:202 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: one_sync_at_a_time |
| O55 | Remote branch: remote HEAD, else master, else main. | electron/overleaf.js:147 | partly | overleaf/src/git.rs | Remote HEAD / master in every test; "main" was read only. |
| O56 | `.git/cortex-sync.json` keeps projectId, lastSync, lastError; shared with the old app when both open the same project (format must stay compatible). | electron/overleaf.js:168 | partly | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: clone_sets_everything_up. Not tried with a project of the old app side by side. |
| O57 | Log file `overleaf.log` (rotated at 1 MB) with commands and exit codes, no content. | electron/main.js:499 | partly | overleaf/src/lib.rs `log` (`~/RustyCortex/.state/overleaf.log`) | No content in the log: `crates/review-ui/src/tests.rs`: review_mode; rotation read only. |

### Tests to port

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O58 | Reference parsing and classification of git messages. | tests/overleaf.test.js:38, 47 | done | overleaf/tests/git.rs | project_links, messages_of_git |
| O59 | Clone: files, excludes, no token on disk, no temp folder; non-empty refused; empty folder allowed; no token. | tests/overleaf.test.js:56, 68, 76, 83 | done | overleaf/tests/git.rs | clone_sets_everything_up, clone_refuses_a_folder_with_files, clone_into_an_empty_folder, no_token |
| O60 | Sync: no-op; edits reach the remote without build files; merge of different files and different lines; push race; offline without token leak; unknown project; second sync refused. | tests/overleaf.test.js:89, 95, 110, 121, 208, 217, 229, 235 | done | overleaf/tests/git.rs | nothing_to_do, edits_reach_overleaf_but_build_files_never, different_files_and_lines_are_merged, a_colleague_is_faster, offline, unknown_project, one_sync_at_a_time; new: late_changes_are_not_overwritten |
| O61 | Conflicts: abort, backup ref, mine, theirs, manual with marks, binary both, deleted by colleague. | tests/overleaf.test.js:140, 150, 157, 167, 175, 185, 197 | done | overleaf/tests/git.rs | abort_gives_my_state_back, backup_refs_hold_my_state_and_are_limited, keep_mine, take_theirs, merged_by_hand, both_versions_of_a_picture, deleted_on_one_side |
| O62 | Status of plain folder and counts; token store encrypted, rejects junk, refuses without encryption. | tests/overleaf.test.js:241, 247, 254 | done | overleaf/tests/git.rs, overleaf/src/store.rs | plain_folder, status_counts, store::tests |

## Overleaf review: comments and tracked changes

**How it was checked:** the tests named below ran on Linux and on the Windows runner (run 51649310498; `special_cases` and `comment_needs_sync` were added later and ran only on Linux so far). "Read only" = the code was compared with the old one, nothing ran. Everything ran against local stand-ins, never the real Overleaf.

Reads and writes Overleaf's comments and tracked changes through the web session (not Git). **All positions are UTF-16 code units** (JavaScript strings); a Rust text buffer in bytes or chars must convert. Test only against the stand-in `tests/fake-overleaf.js`.


### Sign-in

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| R01 | "Sign in to Overleaf" opens its own window (1000×800, at least 420×500) with overleaf.com/login; Google, ORCID, Apple, Microsoft and institution logins work, also as pop-ups. Cortex never sees the password. The only webview allowed in the Rust app. | electron/main.js:540 | partly | overleaf/src/login.rs (own process, WebView2) | Real window on Windows against the local stand-in: `crates/overleaf/tests/login.rs` (run 51649310498). Never tried with overleaf.com or a real Google / ORCID / Apple / Microsoft sign-in. |
| R02 | Sign-in counts as done when the page `/project` is reached; the window closes, toast "Signed in to Overleaf as <mail>". Closing it earlier: "Not signed in to Overleaf". A second click brings the open window to the front. | electron/main.js:548, 541; index.html:5869 | done | overleaf/src/login.rs, review-ui/src/flows.rs `sign_in` | Real window on Windows against the local stand-in: `crates/overleaf/tests/login.rs` (run 51649310498). Texts: `crates/review-ui/src/tests.rs`: sign_in. |
| R03 | Pop-ups to other hosts open in the normal browser; non-https navigation is blocked; no permissions (camera, …) are granted. | electron/main.js:552, 518 | partly | overleaf/src/login.rs | The rules for addresses: `login::tests::rules`; the window itself uses them (read only). |
| R04 | The session (cookies) is kept in its own store across restarts and is used by the HTTP client; "Sign out" deletes cookies, storage and cache. Rust: cookies must be handed from the webview to the HTTP client. | electron/main.js:516, 565 | done | overleaf/src/cookies.rs, overleaf/src/login.rs `forget` | `cookies::tests::kept_over_a_restart`, `login::tests::signing_out_removes_the_data`. Real window on Windows against the local stand-in: `crates/overleaf/tests/login.rs` (run 51649310498). |
| R05 | Sign-in state is known offline from the session cookie; the mail address is remembered in `overleaf-web.json`. | electron/main.js:528 | done | review-ui/src/services.rs | `crates/review-ui/src/tests.rs`: sign_in; after a restart read only. |

### Marks in the editor

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| R06 | Commented text: yellow background; the selected comment stronger. Resolved comments are not marked. | index.html:588, 6083 | done | editor/src/view.rs, review-ui/src/engine.rs `marks` | `crates/editor/tests/ui.rs` (editor-hover-review), `crates/review-ui/src/tests.rs`: actions; pictures compared with the old app |
| R07 | Inserted text (tracked): green background + 2 px underline; selected stronger. | index.html:590 | done | editor/src/view.rs | As R06 |
| R08 | Deleted text (tracked) is not in the file: a red 2 px mark with a small triangle at its place, and the struck-through text as a pill 12 px after the end of that screen line; several deletions of a row stand side by side. | index.html:592, 6097 | done | editor/src/view.rs `deletions` | As R06 |
| R09 | Pill text: at most 200 characters, line breaks as ↵, cut at 30 characters width (60 when selected). | index.html:6109, 597 | partly | editor/src/view.rs `deletions` | Picture only; the lengths were read only. |
| R10 | Marks take no mouse events, never change the text, copy or caret; only visible lines are painted; correct with wrapped lines, folding and zoom. | index.html:592, 6086 | partly | editor/src/view.rs | Read only for folding and zoom. |
| R11 | Marks move along while typing without a delay; typing inside a comment extends it. | index.html:6060; review.js:64 | done | review-ui/src/state.rs | `crates/review-ui/src/tests.rs`: marks, speed (5,000 lines, debug build: about 1 ms per key); `crates/text/src/{review,marks,diff}.rs` tests |
| R12 | Text of an item completely removed: mark disappears ("Unlocated"); it returns within 700 ms when the text comes back (undo, paste). | index.html:6072, 6077 | done | review-ui/src/state.rs | `crates/review-ui/src/tests.rs`: marks |
| R13 | Placing after changes: by line diff, else by the text and up to 30 characters of context within 3000 characters; an uncertain place is never marked. | review.js:10, 23 | done | text/src/review.rs `anchor` | `crates/text/src/{review,marks,diff}.rs` tests |
| R14 | Colours in light and dark themes; six author colours, the same person always gets the same one. | index.html:587; review.js:253 | done | review-ui/src/engine.rs, text/src/review.rs `slots` | `crates/text/src/{review,marks,diff}.rs` tests: colours; pictures light and dark |
| R15 | "Show Overleaf comments and changes" (info card or Settings) hides / shows them; your own unsent suggestions stay visible. | index.html:6014, 6085 | done | review-ui/src/bar.rs, review-ui/src/engine.rs | `crates/review-ui/src/tests.rs`: marks, panel_and_toolbar; that own suggestions stay was read only. |

### Hover card

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| R16 | Mouse on a mark shows a card: author with colour dot, age (exact time as tooltip), text (up to 500 characters), reply count for comments; up to 4 items at one place. | index.html:6120, 6865 | done | editor/src/hover.rs | `crates/editor/tests/ui.rs` (picture editor-hover-review) |
| R17 | A deletion mark reacts within 8 px beside and 3 px above / below it. | index.html:6117 | partly | editor/src/hover.rs, editor/src/view.rs | Read only. |
| R18 | Own unsent change: "Your suggestion · <state>". | index.html:6124 | partly | review-ui/src/engine.rs `marks`, editor/src/hover.rs | Read only. |
| R19 | "Show in Review panel" opens the panel at that card. | index.html:6125, 6898 | partly | editor/src/hover.rs, review-ui/src/engine.rs `reveal` | `reveal`: `crates/review-ui/src/tests.rs`: special_cases; the click was read only. |

### Edit / Review switch

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| R20 | Switch in the toolbar (only linked projects): "Edit" (edits go up with the next sync) and "Review" (every change is a suggestion); Review is green when active; labels hidden below 1000 px. | index.html:749, 68 | done | review-ui/src/bar.rs `mode` | `crates/review-ui/src/tests.rs`: light_and_narrow; pictures compared with the old app |
| R21 | The mode is stored per project folder (`olMode`). | index.html:6261, 6275 | done | review-ui/src/flows.rs `set_ol_mode` | `crates/review-ui/src/tests.rs`: review_mode |
| R22 | Switching to Review: toast "Review: your changes are now suggestions (tracked changes) in Overleaf"; without sign-in a dialog offers "Sign in…". | index.html:6260 | done | review-ui/src/flows.rs `set_mode` | `crates/review-ui/src/tests.rs`: review_mode, sign_in |
| R23 | In Review mode your insertions and deletions are marked at once like Overleaf's (word-wise: a replaced word is one deletion + one insertion; only the letters where a word just grew or shrank). | index.html:6155; review.js:143, 229 | done | text/src/{review,marks,diff}.rs | `crates/text/src/{review,marks,diff}.rs` tests: diff_words_exact_and_large, pending_and_ops; `crates/review-ui/src/tests.rs`: review_mode |
| R24 | Edits by Claude or other programs count as suggestions too; so do undo, redo, replace-all, paste and formatting. | index.html:2575, 1517 | done | review-ui/src/state.rs | `crates/review-ui/src/tests.rs`: review_mode (undo), special_cases (another program); the other ways all go through the same buffer. |
| R25 | Sending: 1.2 s after the last key, at the latest 6 s after the first one; one request at a time; does not block typing. | index.html:6182 | partly | review-ui/src/state.rs, review-ui/src/flows.rs `flush` | Sending and typing at the same time: `crates/review-ui/src/tests.rs`: review_mode, speed; the times were read only. |
| R26 | Badge on the switch: number of files with unsent suggestions, amber on problems; tooltip gives the reason. | index.html:6173 | partly | review-ui/src/bar.rs | Picture overleaf-own; tooltip read only. |
| R27 | States per change: "Sending…", "Not sent yet", "Waiting for sign-in", "Waiting — will retry", "Not sent (Edit mode)". | index.html:6172 | done | review-ui/src/state.rs `state_of` | `crates/review-ui/src/tests.rs`: review_mode, sign_in; "Not sent (Edit mode)" read only. |
| R28 | Failure: retry after 20, 40, 80, then every 120 s; no retry while not signed in. | index.html:6215 | partly | review-ui/src/flows.rs `flush` | First repeat after 20 s: `crates/review-ui/src/tests.rs`: special_cases; the later ones read only. |
| R29 | Unsent suggestions survive a restart and offline work (`.cortex-review-local.json` with the text before the first unsent edit) and go out at the next opening. | index.html:6141, 6147 | done | review-ui/src/disk.rs | `crates/review-ui/src/tests.rs`: review_mode |
| R30 | Undoing an own deletion removes the tracked deletion in Overleaf instead of adding an insertion. | review.js:243 | done | text/src/review.rs, overleaf/src/web.rs | `crates/review-ui/src/tests.rs`: review_mode; `crates/overleaf/src/web_tests.rs` (local stand-in): track_deletions_and_undo |
| R31 | A colleague changed the file meanwhile: both edits are merged character-wise; on a real conflict yours stays as a suggestion and a toast asks to check. | index.html:6210; review.js:199 | done | overleaf/src/web.rs `track`, text/src/diff.rs | `crates/review-ui/src/tests.rs`: special_cases; `crates/overleaf/src/web_tests.rs` (local stand-in): track_with_a_colleague; the toast on a conflict was read only. |
| R32 | File not on Overleaf yet: toast "… is not on Overleaf yet — it will be uploaded with the next sync". | index.html:6202 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: special_cases |
| R33 | Switching back to Edit sends what is waiting first; if that fails: dialog "Your suggestions are not on Overleaf yet" with "Make them normal edits" or cancel. | index.html:6268 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sign_in |
| R34 | Sync with unsent suggestions: dialog with Cancel, "Upload as normal edits", "Try again", "Sign in…" / "Sign in again…"; nothing is uploaded before the decision. | index.html:6279 | done | review-ui/src/flows.rs, review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: sign_in, light_and_narrow; "Upload as normal edits" and "Try again" read only. |

### Review panel

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| R35 | Toolbar button "Comments" with the number of open comments (only linked projects) and Ctrl+Shift+R toggle the panel; if hidden behind another tab it comes to the front. Not linked: toast "Review shows Overleaf comments and changes — this project is not connected to Overleaf". | index.html:6300, 6305, 4332 | done | review-ui/src/bar.rs, app/src/ol.rs | app/e2e/overleaf.json (Ctrl+Shift+R), `crates/review-ui/src/tests.rs`: panel_and_toolbar; the toast read only. |
| R36 | Header: grip "Review" (moves the panel), export, refresh (disabled while loading), ✕ "Hide (Ctrl+Shift+R)". | index.html:817 | done | review-ui/src/panel.rs, app/src/ol.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar; dragging the panel was read only. |
| R37 | Tabs "Current file" and "Overview". | index.html:822 | done | review-ui/src/panel.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar |
| R38 | Filters: Open / Resolved / Open + resolved; All types / Comments / Changes; All authors / one author. With "Resolved" no changes are shown. | index.html:823, 6313 | partly | review-ui/src/panel.rs, review-ui/src/state.rs `pass` | Open, Resolved, all: `crates/review-ui/src/tests.rs`: panel_and_toolbar, special_cases; type and author read only. |
| R39 | Status line: "Loading from Overleaf…", "Updated 3 min ago" (+ "read-only access"), "Not signed in to Overleaf" with button, "… · saved copy", "Offline · showing the saved copy", "Not loaded yet — press Refresh"; refreshed every 60 s. | index.html:6343, 6582 | partly | review-ui/src/panel.rs | "Updated": pictures; the other states and the 60 s were read only. |
| R40 | Data load at opening a project (saved copy first), after each sync and with Refresh; saved in `.cortex-review.json` (never uploaded) for offline use. | index.html:6015, 6021 | done | review-ui/src/flows.rs `refresh`, review-ui/src/disk.rs | `crates/review-ui/src/tests.rs`: all; reading the saved copy offline was read only. |
| R41 | Cards are ordered by position; items without a place come last under "Unlocated — the text was changed or removed here". | index.html:6319, 6362 | partly | review-ui/src/panel.rs | Order: pictures; "Unlocated" read only. |
| R42 | Overview: collapsible file headers with "2 comments, 1 change"; "Accept all N" / "Reject all N" per file and "Accept all N changes in the project". | index.html:6366 | done | review-ui/src/panel.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar, actions; pictures compared with the old app |
| R43 | Empty texts: "Comments and tracked changes of the Overleaf project appear here.", "No matching comments or changes in this file.", "… in the project." | index.html:6364 | partly | review-ui/src/panel.rs | Read only. |
| R44 | Comment card: quoted text (160 characters), all messages with author, dot and age, "Resolved by … · age", buttons; 3 px coloured left edge; resolved cards 75 % opacity. | index.html:6335 | done | review-ui/src/panel.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar; pictures compared with the old app |
| R45 | Change card: author, age, Inserted / Deleted, text (400 characters; green underlined or red struck through), Accept, Reject. | index.html:6330 | done | review-ui/src/panel.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar; pictures compared with the old app |
| R46 | Unavailable buttons are disabled with a reason: "Needs a connection to Overleaf — press Refresh", "This file uses a newer Overleaf format that Cortex can only show", "Your Overleaf account may not do this in this project". | index.html:6342 | partly | review-ui/src/state.rs, review-ui/src/panel.rs | The rights: `crates/review-ui/src/tests.rs`: special_cases; the texts were read only. |
| R47 | Redrawing keeps drafts, focus, caret in text boxes and the scroll position. | index.html:6351, 6376 | partly | review-ui/src/panel.rs | Drafts are kept in the state and egui keeps focus and caret; read only. |
| R48 | Click on a card jumps to the place in the editor (opens the file, leaves the PDF tab) and selects the text; unlocated: toast "This text was changed or removed in your version". Text in cards can be selected without jumping. | index.html:6387, 6569 | done | review-ui/src/flows.rs `go_to` | `crates/review-ui/src/tests.rs`: panel_and_toolbar (also into another file); unlocated read only. |
| R49 | Caret in a marked text (click or arrow keys, 120 ms) selects its card; the list follows editor scrolling (140 ms) unless the mouse or focus is in the panel. | index.html:6397 | partly | review-ui/src/state.rs | Caret selects the card: `crates/review-ui/src/tests.rs`: marks; following the scrolling read only. |
| R50 | Selecting an item hidden by a filter resets the filters. | index.html:6383 | done | review-ui/src/state.rs `select` | `crates/review-ui/src/tests.rs`: special_cases |

### Comment actions

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| R51 | Reply box in the selected open comment: Enter sends, Shift+Enter new line, Escape leaves; grows to 180 px. | index.html:6339, 6560 | done | review-ui/src/panel.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar; the height read only. |
| R52 | "Resolve" / "Reopen". | index.html:6432 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: actions |
| R53 | Menu on a message: Edit (own only), "Delete reply…" (own), "Delete comment…" (whole thread); deletions ask "Delete this comment? … cannot be undone." | index.html:6577, 6433 | done | review-ui/src/panel.rs, review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar, actions |
| R54 | All actions show at once and are taken back with a message when Overleaf refuses ("Reply not sent — Overleaf is not reachable"); the typed text is kept. | index.html:6411, 6425 | done | review-ui/src/flows.rs `thread` | `crates/review-ui/src/tests.rs`: actions |
| R55 | New comment: Ctrl+Shift+M, button "Add comment", or context menu "Add Overleaf comment…" on a selection; a compose card with the quoted text opens on top and gets the focus. | index.html:6508, 4333, 6542 | done | review-ui/src/flows.rs `new_comment`, app/src/ol.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar (button), review_mode; Ctrl+Shift+M and the menu read only. |
| R56 | Nothing selected: toast "Select the text you want to comment on first". Read-only account: toast. | index.html:6510 | partly | review-ui/src/flows.rs | Nothing selected: `crates/review-ui/src/tests.rs`: special_cases; read-only account read only. |
| R57 | Commented text stays marked while composing and moves with typing; if it was removed: "The text for this comment was removed". Escape or Cancel closes. | index.html:6064, 6520, 6564 | done | review-ui/src/state.rs, review-ui/src/panel.rs | `crates/review-ui/src/tests.rs`: special_cases, panel_and_toolbar |
| R58 | File differs from Overleaf: "Sync with Overleaf first?" → "Sync and comment", then the comment is placed. | index.html:6530 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: comment_needs_sync |
| R59 | A new comment appears at once ("Comment added in Overleaf"). | index.html:6524 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: review_mode, comment_needs_sync |

### Accept and reject

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| R60 | Accept one, a selection, a file or the project; the text stays, the mark disappears; toast "N changes accepted". | index.html:6442 | done | review-ui/src/flows.rs `accept` | `crates/review-ui/src/tests.rs`: actions |
| R61 | "Accept all" / "Reject all" ask first and respect the filters. | index.html:6501 | done | review-ui/src/flows.rs `bulk` | `crates/review-ui/src/tests.rs`: actions (accept all); reject all and the filters read only. |
| R62 | Reject in Edit mode: needs a synced state (asks "Sync with Overleaf first?"), rejects in Overleaf, then fetches the text by sync (up to 3 tries, 2.5 s apart) and compiles. | index.html:6462, 6466 | done | review-ui/src/flows.rs `reject` | `crates/review-ui/src/tests.rs`: actions; waiting and asking again read only. |
| R63 | Reject in Review mode: the editor text changes at once, no Git sync. | index.html:6484 | done | review-ui/src/flows.rs `reject` | `crates/review-ui/src/tests.rs`: special_cases |
| R64 | Own unsent change: Accept makes it a normal edit ("uploaded as a normal edit with the next sync"), Reject undoes it in the text ("N changes undone"). | index.html:6238, 6244 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: actions |
| R65 | Rights: owner / editor accept and reject; reviewer comments and suggests; viewer reads only. | index.html:6296 | done | review-ui/src/state.rs, overleaf/src/web.rs | `crates/review-ui/src/tests.rs`: special_cases; `crates/overleaf/src/web_tests.rs` (local stand-in): review_refusals, reject_refusals, track_refusals |
| R66 | Editor context menu on a mark: "Show comment" / "Show change (inserted by X)", "Accept change", "Reject change" (up to 3 items); with a selection "Accept / Reject N changes in selection". | index.html:6535 | partly | review-ui/src/engine.rs `menu`, app/src/ol.rs | Read only. |

### Export

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| R67 | CSV of all comments and changes: File;Line;Type;Text;Author;Time (UTC);Message;Resolved — semicolon, UTF-8 with BOM, CRLF, one row per message; cells starting with `= + - @` are prefixed with `'`. | review.js:259 | done | overleaf/src/model.rs `csv` | `model::tests::csv_quoting_order_no_formulas` |
| R68 | Save dialog with "<project> review.csv", toast "Saved: …". | index.html:6548 | done | review-ui/src/flows.rs `export` | `crates/review-ui/src/tests.rs`: actions |

### Protocol (electron/overleaf-web.js)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| R69 | Reads user id, CSRF token, mail and real-time address from the page's meta tags; the CSRF token is reused for 4 minutes and renewed once after a 403. | electron/overleaf-web.js:27, 152, 162 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in): review_with_file_position_author_and_time, thread_errors; the 4 minutes read only. |
| R70 | Real-time service: socket.io 0.9 over HTTP long polling (handshake, `type:id:endpoint:data`, heartbeats, acks; 15 s ack limit). | electron/overleaf-web.js:92 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in); also against tests/fake-overleaf.js where Node is installed: against_the_old_stand_in. The 15 s limit read only. |
| R71 | Documents are read with `joinDoc` (lines, version, ranges; text arrives as UTF-8 bytes in a string); at most 80 documents per refresh. | electron/overleaf-web.js:185, 217 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in): review_with_file_position_author_and_time; the limit of 80 read only. |
| R72 | REST: threads, ranges, messages (post, edit, delete own), resolve, reopen, delete thread, accept changes. | electron/overleaf-web.js:236, 258 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in): thread_actions, accept, thread_errors |
| R73 | Edits: `applyOtUpdate` with operations from the end to the start; tracked ones carry a seed of 18 hex characters. | electron/overleaf-web.js:267, 308 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in): track_an_insertion, track_deletions_and_undo |
| R74 | Refused update: read again and retry once. Lost answer: read back whether it arrived; never sent twice. | electron/overleaf-web.js:277, 299 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in): track_lost_answers_and_retries, reject_retries_once_and_never_twice |
| R75 | Comment: message first, then the mark; if the mark fails the message is deleted again. | electron/overleaf-web.js:339 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in): new_comment, comment_failures |
| R76 | Reject rebuilds the original text exactly, also for a replaced word at the same place. | electron/overleaf-web.js:60 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in): reject, reject_everything |
| R77 | Newer document format: shown read-only from `/ranges`, never edited. | electron/overleaf-web.js:201, 25 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in): newer_format_is_read_only |
| R78 | Every failure comes back as a state (not signed in, unreachable, unsupported, gone, out of sync), never as a crash; logs contain neither texts nor cookies. | electron/overleaf-web.js:24; electron/main.js:579 | done | overleaf/src/web.rs | `crates/overleaf/src/web_tests.rs` (local stand-in): review_refusals, reject_refusals, comment_failures; log: `crates/review-ui/src/tests.rs`: review_mode |
| R79 | Algorithms to port with their tests: anchor, shift, lineHunks, seqDiff (Myers), diff, merge3, contains, pending, trackOps, slots, csv. | review.js:273; tests/review.test.js:12 | done | text/src/{review,marks,diff}.rs | `crates/text/src/{review,marks,diff}.rs` tests |
| R80 | Protocol tests against the stand-in: reading, thread actions, accept, reject, comment, track, colleague edits, lost answers, rights. | tests/overleaf-web.test.js:16, 40, 59, 66, 82, 124, 158, 167 | done | overleaf/src/web_tests.rs | All of `web_tests.rs` |
| R81 | End-to-end: Review mode typing / undo / comment / sync; quitting with an unsent edit while offline; the next start sends it. | tests/e2e-review.js:3 | done | review-ui/src/tests.rs | review_mode (without the app around it); app/e2e/overleaf.json has no web session. |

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
