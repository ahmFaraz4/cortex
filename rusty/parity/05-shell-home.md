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
| S29 | Too many tabs: the strip scrolls horizontally without a visible scrollbar and shrinks before the toolbar buttons do. | index.html:33 | partly | app/src/strip.rs | written after the old code, not tried |
| S30 | Click on a tab activates it. | shell.html:102 | done | app/src/strip.rs, app.rs | e2e strip |
| S31 | Middle click on a tab closes it. | shell.html:104 | done | app/src/strip.rs, app.rs | e2e strip |
| S32 | Ctrl+click toggles a tab in the selection (accent border + 10 % accent fill, visible from two selected tabs on); an empty selection falls back to the active tab. The active tab does not change. | shell.html:99 | done | app/src/app.rs `tab_menu`, strip.rs | e2e split |
| S33 | Shift+click selects the range from the active tab to the clicked one. | shell.html:100 | partly | app/src/app.rs | written after the old code, not tried |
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
| S43 | On a tab: "Close tab" and, with more than one tab, "Close other tabs" (each runs the normal close check). | shell.html:123 | partly | app/src/app.rs | written after the old code, not tried |

### Opening, switching, closing

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S44 | Start: always Home, no project opens by itself; Home has the keyboard focus in the search field. | shell.html:352; home.html:539 | done | app/src/app.rs `open_project` | e2e app, strip |
| S45 | Opening a project already open in a tab (path compared case-insensitively, `\` = `/`) switches to that tab; a double click never opens it twice. | shell.html:66, 190 | done | app/src/app.rs `open_project` | e2e app, strip |
| S46 | Opening a path that does not exist shows Home with the "Project folder not found" dialog. | shell.html:191, 197 | done | app/src/app.rs, home.rs | e2e home |
| S47 | Opening a folder without a main .tex file closes the new tab again and shows the toast "No LaTeX document (\documentclass) found in that folder" on Home. | index.html:3890 | done | app/src/app.rs, project/src/home.rs | unit tests of rc-project; the tab is only made when the project could be read |
| S48 | A project tab always holds a project: without one the tab closes itself and the dialogs live on Home / above the current view. | shell.html:159; index.html:7011 | done | app/src/app.rs, project/src/home.rs | unit tests of rc-project; the tab is only made when the project could be read |
| S49 | Switching tabs fades the new view in (220 ms opacity), then puts the keyboard focus into its editor after 30 ms. Not in split view (no transition). | shell.html:22, 177 | partly | app/src/app.rs `activate` | focus goes to the editor; the fade of 220 ms is left out |
| S50 | Activating a tab closes an open overlay dialog (Settings previews are put back = Cancel). | shell.html:175, 222 | done | app/src/app.rs `cancel_dialogs` | e2e settings |
| S51 | Close tab: saves all unsaved files, stores the open editor tabs, closes the project's separate PDF window, ends its terminals and Claude process. | shell.html:234; index.html:4851 | done | app/src/proj.rs `leave`, app.rs `drop_tab` | e2e strip, save, pdf |
| S52 | Closing an Overleaf project with unsynced changes first activates the tab and asks (see 90-overleaf-sync, closing). | shell.html:233 | done | app/src/ol.rs, app.rs `asking` | e2e overleaf (tab); several projects one after the other: written after the old code, not tried. Only reachable when Overleaf is switched on in the build |
| S53 | After closing the active tab the next tab at the same position (or the last one) becomes active; closing the last tab shows Home. | shell.html:238 | done | app/src/proj.rs `leave`, app.rs `drop_tab` | e2e strip, save, pdf |
| S54 | Closing a tab while Home is shown keeps Home. | shell.html:238 | partly | app/src/app.rs `drop_tab` | written after the old code, not tried |
| S55 | Closing one side of the split ends the split. | shell.html:235 | partly | app/src/app.rs `drop_tab` | written after the old code, not tried |
| S56 | Closing the window: every project with unsynced Overleaf changes is activated in turn (120 ms pause) and asks; "Cancel" in any of them keeps the window open. | shell.html:336 | done | app/src/ol.rs, app.rs `asking` | e2e overleaf (tab); several projects one after the other: written after the old code, not tried. Only reachable when Overleaf is switched on in the build |

### Keyboard (shell level, from anywhere)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S57 | Ctrl+T, Ctrl+H and Ctrl+Shift+H: Home (on Home itself Ctrl+T / Ctrl+Shift+H refresh the list; plain Ctrl+H is only handled in a project). | shell.html:310; index.html:4325; home.html:527 | done | app/src/app.rs `shortcut` | e2e strip |
| S58 | Ctrl+W: close the active project tab; does nothing on Home. | shell.html:311 | done | app/src/app.rs `shortcut` | e2e strip |
| S59 | Ctrl+1 … Ctrl+8: project tab n; Ctrl+9: last project tab. | shell.html:309 | done | app/src/app.rs `shortcut` | e2e strip |
| S60 | A shell shortcut while an overlay dialog is open cancels the dialog first; Ctrl+W then only closes the dialog. | shell.html:302 | done | app/src/app.rs `shortcut` | e2e settings |
| S61 | F12 toggles the developer tools (Electron only; a native build needs no equivalent, or a diagnostics view). | index.html:4319; home.html:534 | missing | – | there is no browser inside, so no developer tools |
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
| S92 | Two columns: left 260 px column (brand, actions, setup), right the project list; top toolbar 46 px with the tab strip. | home.html:14, 33 | partly | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, dark and light, compared with the old app. The tab strip is the app's. The app does not use it yet. |
| S93 | Brand: 38 px logo, "Cortex", small line "LaTeX with live PDF · v<version>". | home.html:134, 551 | partly | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, dark and light, compared with the old app. The tab strip is the app's. The app does not use it yet. |
| S94 | "New project / From a template" (primary, accent colour) opens the New project dialog. | home.html:136, 482 | partly | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter` (the click is reported). The app does not use it yet. |
| S95 | "Open folder / Any folder with a .tex file" opens the native folder dialog, starting in the last used location (`lastLoc`, else the projects root), and opens the folder. | home.html:137, 488 | partly | dialogs/src/home.rs, sys.rs | Linux: tests/home.rs `open_search_filter` reports the click; the app shows the Windows dialog. The app does not use it yet. |
| S96 | "Get from Overleaf / Paste a project link" opens the Overleaf clone dialog. | home.html:138, 484 | partly | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter` (the click is reported). The app does not use it yet. |
| S97 | Setup list at the bottom: Templates, Settings, TeX state, update state. "Templates" opens the New project dialog. | home.html:140, 483; index.html:4858 | partly | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter` (the click is reported). The app does not use it yet. |
| S98 | TeX check at start: runs `pdflatex --version` (with the configured TeX bin folder first in PATH, 15 s limit). Shows "Checking TeX…" with pulsing dot, then "TeX Live <year>" / "TeX Live found" / "MiKTeX found" (green dot) or "TeX not found" (red dot, tooltip with advice). Click opens Settings. | home.html:494 | partly | dialogs/src/home.rs | screenshot with a found TeX Live; other states and Windows not tried. The app does not use it yet. |
| S99 | Update row (hidden when updates are not supported): "Up to date", "Checking for updates…", "Update <v> available" (amber), "Downloading update n%", "Update ready, restart to install" (amber), "Update check failed" (red, tooltip = error); follows live; click opens Settings. | home.html:511 | partly | dialogs/src/home.rs, update/src/lib.rs | code only, the row was not looked at in all states. The app does not use it yet. |
| S100 | Buttons press with scale .98; hover backgrounds; `prefers-reduced-motion` turns all transitions off. | home.html:42, 126 | partly | dialogs/src/home.rs | end states in screenshots; the movement was not looked at. The app does not use it yet. |

### Home: project list

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S101 | Heading "Recent projects"; list newest first, at most 30 entries, each with a drawn page thumbnail (40×48 px), name (bold), path in mono font with `~` for the home folder. | home.html:253, 276, 304 | partly | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, compared with the old app. The app does not use it yet. |
| S102 | Right side of a row: badge "Overleaf" (green, sync icon) or "Local" (grey) or "Folder not found" (amber, row at 60 % opacity), below it the last opened time. | home.html:269 | partly | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, compared with the old app. The app does not use it yet. |
| S103 | Time format: "Today, 14:05", "Yesterday, 14:05", within 7 days "Mon, 3 Dec", older "3 Dec", other years with year (en-GB, 24 h). | home.html:240 | partly | dialogs/src/home.rs | Linux: unit test `dates` in home.rs. The app does not use it yet. |
| S104 | Overleaf link is recognised from `.git/cortex-sync.json` → `projectId`. | home.html:225 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `save_pdf`, `open_search_filter`. The app does not use it yet. |
| S105 | Hover or keyboard focus on a row: the meta text fades out to the left (10 px) and the icon buttons slide in one after another (35 ms apart, 25 ms on the way out). | home.html:80, 86 | partly | dialogs/src/home.rs | end states in screenshots; the movement was not looked at. The app does not use it yet. |
| S106 | The label of the icon under the mouse (or focused) appears above the icons inside the row (no floating tooltip); it vanishes when the row is left. | home.html:328 | partly | dialogs/src/home.rs | Linux: tests/home.rs `pictures`, compared with the old app. The app does not use it yet. |
| S107 | Click or Enter / Space on a row opens the project; Tab moves through rows and their buttons. | home.html:314, 323 | partly | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter` with the mouse; keyboard not tested. The app does not use it yet. |
| S108 | Icon "Download PDF": native save dialog (starts in Downloads, name "<project>.pdf" with invalid characters replaced by `_`), copies the built PDF, toast "PDF saved: <name>". | home.html:289 | partly | dialogs/src/home.rs, sys.rs | Linux: tests/home.rs `save_pdf` with a stand-in for the Windows dialog. The app does not use it yet. |
| S109 | No built PDF: icon at 30 % opacity, label "No PDF built yet"; click shows that text as toast. | home.html:274, 318 | partly | dialogs/src/home.rs | code only, no test. The app does not use it yet. |
| S110 | Built PDF lookup: main file from `.cortex.json` / `.galley.json`, else guessed; `<main dir>/build/<main>.pdf`; else the only PDF in `build/`. | home.html:206 | partly | project/src/home.rs `info` | unit tests in project/src/home.rs, only with a PDF of the old app in `build/`; the build folder is now outside the project |
| S111 | Main file guess: first 40 .tex files in the folder having `\documentclass` and `\begin{document}`; +25 points for usual names (main, thesis, bericht, report, paper, arbeit, …), +3 per `\input`/`\include{`; highest wins. | home.html:195 | done | project/src/analyze.rs `find_main` | unit tests in project/src/analyze.rs. Uses the finer rules of D12–D14, like opening does |
| S112 | Icon "Open local folder" opens the folder in Explorer. | home.html:293 | partly | dialogs/src/home.rs | code only, no test. The app does not use it yet. |
| S113 | Icon "Open Overleaf project" opens `https://www.overleaf.com/project/<id>` in the browser; disabled look and label "Not linked to Overleaf" otherwise. | home.html:274, 294 | partly | dialogs/src/home.rs, sys.rs | Linux: tests/home.rs `save_pdf` with a stand-in for the Windows dialog. The app does not use it yet. |
| S114 | Icon "Copy project" opens the copy dialog. | home.html:295 | done | dialogs/src/home.rs | e2e home |
| S115 | Icon "Archive (remove from list)" (red on hover) moves the project to the archive, toast "… archived. Its files stay on disk." | home.html:296 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `archive_and_back`; unit tests in project/src/home.rs. The app does not use it yet. |
| S116 | Row with a missing folder: click opens the relocate dialog; icons "Locate moved or renamed folder" and "Remove from list". | home.html:272, 319 | partly | dialogs/src/home.rs | Linux: tests/home.rs `missing_folder` (click on the row); the icons are code only, no test. The app does not use it yet. |
| S117 | Filter chips All / Overleaf / Local; exactly one pressed. | home.html:153, 338 | partly | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter`; Ctrl+F not tested. The app does not use it yet. |
| S118 | Search field (Ctrl+F focuses and selects it) filters live by name or path, case-insensitive; combines with the chips. Focused automatically when Home appears unless a dialog is open. | home.html:255, 339, 531, 539 | partly | dialogs/src/home.rs | Linux: tests/home.rs `open_search_filter`; Ctrl+F not tested. The app does not use it yet. |
| S119 | Empty states: "No projects match.", "Nothing archived.", "No recent projects yet. Create a new project or open a folder." | home.html:265 | partly | dialogs/src/home.rs | code only, no test. The app does not use it yet. |
| S120 | "Show archived" / "Back to recent projects" switches the list; heading "Archived projects"; rows show "Archived · <date>" and only "Restore to recent list". | home.html:262, 270, 340 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `archive_and_back`; unit tests in project/src/home.rs. The app does not use it yet. |
| S121 | Click on an archived row does not open it: toast "Restore the project to open it again." | home.html:320 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `archive_and_back`; unit tests in project/src/home.rs. The app does not use it yet. |
| S122 | Restore puts the project back at its old time position; a project that is opened again leaves the archive by itself. | home.html:302, 234 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `archive_and_back`; unit tests in project/src/home.rs. The app does not use it yet. |
| S123 | Project facts are cached and re-read every time Home is shown or a dialog closes. | home.html:194, 538 | partly | dialogs/src/home.rs `shown` | code only; the app has to call `shown`. The app does not use it yet. |
| S124 | Shortcuts on Home: Ctrl+Shift+N new project, Ctrl+O open folder, Ctrl+, Settings, Ctrl+F search, plus the shell shortcuts. | home.html:522 | done | app/src/app.rs `shortcut`, home.rs | e2e home (Ctrl+Shift+N, Ctrl+O); Ctrl+F written after the old code, not tried |
| S125 | Toast: dark pill at the bottom centre, 2.8 s, a new one replaces the old. | home.html:191 | done | ui/src (toast) | e2e home |

### Home: copy project dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S126 | Name field preset to "<name> copy" (or "copy 2", "copy 3", … if taken), selected; hint "Created in <parent>. Overleaf link and build files are not copied." | home.html:351 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `copy`; unit tests in project/src/home.rs. The app does not use it yet. |
| S127 | Enter copies, Escape / Cancel / click on the backdrop closes (not while copying). | home.html:361, 382 | partly | dialogs/src/home.rs, frame.rs | Linux: tests/home.rs `copy` (Enter, Cancel). The app does not use it yet. |
| S128 | Invalid characters `\/:*?"<>\|` and trailing dots/spaces are removed; empty name → "Please enter a name."; existing target → "… already exists there. Choose another name." | home.html:367 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `copy`; unit tests in project/src/home.rs. The app does not use it yet. |
| S129 | Copies every file except `.git` and `build` folders at any depth; button shows "Copying… n" with the file count; all controls locked. | home.html:344, 371 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `copy`; unit tests in project/src/home.rs. The app does not use it yet. |
| S130 | Success: copy is added at the top of the recent list, toast "Copied to … (n files)"; the copy is not opened. Failure: error text in the dialog, controls usable again. | home.html:375 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `copy`; unit tests in project/src/home.rs. The app does not use it yet. |

### Home: moved or renamed folder

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| S131 | Dialog "Project folder not found" with old path; buttons "Remove from list" (left), "Cancel", "Choose folder…" (focused). Escape and backdrop cancel. | home.html:432 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `missing_folder`; unit tests in project/src/home.rs. The app does not use it yet. |
| S132 | Suggests up to 6 neighbouring folders that hold a LaTeX document and are not in the lists yet (max. 60 checked), similar names first; one click takes it. | home.html:402, 471 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `missing_folder`; unit tests in project/src/home.rs. The app does not use it yet. |
| S133 | "Choose folder…" starts at the nearest still existing parent folder. A folder without `\documentclass` (or `.cortex.json`) is refused with a message in the dialog. | home.html:392, 446 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `missing_folder`; unit tests in project/src/home.rs. The app does not use it yet. |
| S134 | Taking the new place moves everything stored under the old path: recent entry, archive + date, open tabs, last project, PDF reference tabs (paths inside the folder too) and layouts (normal and split). Then the project opens (unless archived). | home.html:417, 449 | partly | dialogs/src/home.rs, project/src/home.rs | Linux: tests/home.rs `missing_folder`; unit tests in project/src/home.rs. The app does not use it yet. |
| S135 | The folder exists again meanwhile: no dialog, the project just opens. Several missing folders are asked one after another. | home.html:390, 436 | partly | dialogs/src/home.rs `relocate` | code only; several missing folders one after another is the app's. The app does not use it yet. |
