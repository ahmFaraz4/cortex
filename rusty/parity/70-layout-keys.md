## Layout, panes, tabs, top bar, shortcuts, context menus

### Panes and splits

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y01 | Five panes: files (`side`), editor (`ed`), PDF (`pv`), Claude (`cl`), Review (`rv`). Default order left to right: files 240 px, editor weight 58, Review 300 px (closed), PDF weight 42, Claude 360 px (closed). | index.html:4388 | missing | – | – |
| Y02 | The layout is a tree of rows and columns like in VS Code; sizes are weights (share free space) or fixed px (files, Claude, Review keep their width when the window changes). If all neighbours are fixed, the last one fills. | index.html:4385, index.html:4486 | missing | – | – |
| Y03 | Layout is stored per project (0.4 s after a change); side-by-side view keeps its own sizes per project; without a project a shared default is used. | index.html:4449, index.html:4468 | missing | – | – |
| Y04 | Older flat layouts (order + widths) are converted; damaged layouts start over with the default; missing panes are added (Review right of the editor). | index.html:4448, index.html:4462 | missing | – | – |
| Y05 | Dividers 9 px wide with a 1 px line; hover/drag shows an accent grip (4 × 36 px); cursor column/row resize. | index.html:110, index.html:113 | missing | – | – |
| Y06 | Dragging a divider changes the px size of a fixed neighbour, or trades weight between two flexible ones; minimum 170 px (rows) / 90 px (columns). | index.html:4595 | missing | – | – |
| Y07 | Minimum of flexible panes: 200 px wide in rows, 110 px high in columns. | index.html:4486 | missing | – | – |
| Y08 | The pane in use has a 1.5 px accent outline (follows click and keyboard focus), only while the window has focus. | index.html:4353, index.html:313 | missing | – | – |
| Y09 | A pane that opens slides in from the right (14 px, 0.35 s). | index.html:109, theme.css:61 | missing | – | – |
| Y10 | Scroll positions, keyboard focus and content survive every re-arrangement. | index.html:4546, index.html:4646 | missing | – | – |
| Y11 | `Reset panel sizes and positions` (top bar, menu): layout of this project back to default, toast `Panels reset to their normal size and position`. | index.html:4591 | missing | – | – |

### Moving panes by drag & drop

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y12 | Panes are dragged by their header grip (Files, Review, Claude, PDF handle), by their tab in a shared area, or by the docked PDF tab. | index.html:122, index.html:4668 | missing | – | – |
| Y13 | Drop zones on every other pane: left and right 28 % of the width, top and bottom halves of the middle (30 % height each where a middle zone exists), middle = tab. | index.html:131, index.html:137 | missing | – | – |
| Y14 | The target half is shown as a dashed accent area with the text `Place left`, `Place right`, `Place above`, `Place below` or `Open as tab here` (0.18 s animated). | index.html:4676, index.html:139 | missing | – | – |
| Y15 | Drop on an edge puts the pane beside/above/below; in the same direction it becomes a neighbour and halves the flexible target's weight, otherwise the target's slot is split in two. | index.html:4433, index.html:4691 | missing | – | – |
| Y16 | Drop in the middle of files, PDF, Claude or Review merges both into one area with tabs. The editor is never part of such an area. | index.html:4415, index.html:4395 | missing | – | – |
| Y17 | Middle of the editor accepts only the PDF (makes it an editor tab). | index.html:4690, index.html:4671 | missing | – | – |
| Y18 | A pane dragged onto the edge of its own shared area is placed beside the rest of it. | index.html:4692 | missing | – | – |
| Y19 | PDF dropped outside the window opens in its own window at the mouse; other panes: toast `Only the PDF can be opened in its own window`. | index.html:4703 | missing | – | – |
| Y20 | Esc, losing the window focus or a mouse move without button ends the drag without change. | index.html:4680 | missing | – | – |

### Areas with several panes as tabs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y21 | Strip of pills on top (icon + `Files`, `Review`, `PDF`, `Claude`), front pane highlighted; click switches and focuses the pane. The strip appears only when at least two panes of the area are open. | index.html:4473, index.html:4501 | missing | – | – |
| Y22 | Pills can be dragged out again (tooltip `Drag onto the edge of a panel to place it there`). An area with one pane left becomes a normal pane. | index.html:4506, index.html:4398 | missing | – | – |
| Y23 | Shortcuts bring a hidden pane of an area to the front instead of closing it; a second press closes it (Claude, Review). | index.html:4426, index.html:4479, index.html:5051 | missing | – | – |
| Y24 | Front pane and areas survive a restart; the Claude terminal starts only when its tab comes to the front for the first time. | index.html:4551 | missing | – | – |
| Y25 | Ctrl+B hides the whole area the file panel is in. | index.html:4422 | missing | – | – |

### File sidebar

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y26 | Ctrl+B, the top-bar button, the panel's ‹ button and menus hide/show the file sidebar; top-bar button is highlighted while visible; state per project layout. | index.html:4555, index.html:4631 | missing | – | – |
| Y27 | Hidden sidebar peeks in when the mouse touches the left window edge (6 px strip): slides over the editor in 0.22 s with its last width (260 px fallback), nothing else moves. | index.html:4565, index.html:147, index.html:149 | missing | – | – |
| Y28 | It slides away 600 ms after the mouse left it or the window (mouse position is polled every 200 ms); stays while its context menu or a dialog is open. | index.html:4575, index.html:4576 | missing | – | – |
| Y29 | No peeking without a project or in side-by-side view. | index.html:4559 | missing | – | – |

### PDF as editor tab (docked)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y30 | Docked PDF is a tab `PDF` in the editor's tab row with green dot and accent colour; clicking it shows the PDF instead of the editor incl. footer and search bar. | index.html:2868, index.html:270 | missing | – | – |
| Y31 | Button `⇥` on the tab (`Show the PDF beside the editor again`) undocks; clicking a file tab goes back to the editor with its scroll position. | index.html:2868, index.html:4653, index.html:4661 | missing | – | – |
| Y32 | In side-by-side view the PDF is always docked (without the undock button). | index.html:4467 | missing | – | – |

### Editor tabs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y33 | Tab row: pinned bibliography icon, docked PDF, open files in opening order, search button (sticky right, `Find & replace`). Tab: file name, max width 220 px, tooltip = path. | index.html:2864, index.html:182 | missing | – | – |
| Y34 | Active tab: editor background, bold, 2 px accent underline; new tabs slide up (0.25 s). | index.html:186, index.html:183 | missing | – | – |
| Y35 | Unsaved files have a 7 px yellow dot after the name; typing only toggles the dot, the row is not rebuilt. | index.html:191, index.html:2872 | missing | – | – |
| Y36 | ✕ appears on hover and on the active tab. Closing saves first; if it was active the last tab in the row is shown, or the empty editor. | index.html:2885, index.html:189 | missing | – | – |
| Y37 | Pinned bibliography tab (book icon, always visible at the left): the `.bib` loaded by the main file, else the first `.bib` of the project; faded and inactive with `No .bib file in this project`. It has no ✕. | index.html:2839, index.html:2870 | missing | – | – |
| Y38 | Mouse wheel over the tab row scrolls it sideways; the active tab is scrolled into view, not under the search button. | index.html:2879, index.html:2876 | missing | – | – |
| Y39 | Tab colours: 7 px dot, chosen in the context menu, stored per project: Blue #4f8cff, Orange #f0883e, Purple #a371f7, Pink #db61a2, Yellow #d4a72c, Red #e5534b, Gray #8b949e. The compiled PDF is always green. | index.html:2852, index.html:2855 | missing | – | – |
| Y40 | Tabs cannot be reordered by dragging and have no middle-click close (only reference PDF tabs do). | index.html:2881 | missing | – | – |

### Top bar

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y41 | Height 46 px, draws the window's drag area; content from left: sidebar button, project tabs/project button, Auto switch, Recompile + Clean, Edit/Review switch, Overleaf button, Comments, status, Claude, reset layout, settings. | index.html:738, index.html:22 | missing | – | – |
| Y42 | Project button (without project tabs) shows the name or `No project` and opens the projects dialog. | index.html:4311 | missing | – | – |
| Y43 | Tooltips: Recompile `Recompile (Ctrl+Enter / Ctrl+S)`, Clean `Remove the build files and compile from scratch`, Auto `Compile automatically while typing`, Claude `Claude (Ctrl+J)`, sidebar `Show/hide files (Ctrl+B)`. | index.html:746, index.html:747 | missing | – | – |
| Y44 | Auto is a green switch 32 × 19 px. | index.html:744, theme.css:47 | missing | – | – |
| Y45 | Window ≤ 1100 px: status max 160 px, Overleaf subtitle hidden; ≤ 1000 px: Edit/Review labels hidden; ≤ 900 px: all labels hidden, status only a dot, project tabs max 140 px. | index.html:90, index.html:74, index.html:91 | missing | – | – |
| Y46 | Claude button is highlighted while its panel is open, Comments while Review is open. | index.html:4548 | missing | – | – |

### Shortcuts: application

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y47 | Ctrl+S: save and compile. | index.html:4335 | missing | – | – |
| Y48 | Ctrl+Enter: save and compile. | index.html:4335 | missing | – | – |
| Y49 | Ctrl+F: find in the editor; find in the PDF when the PDF pane was used last or its tab is in front. Ctrl+Shift+F: always the editor's find (the PDF's if its editor tab is in front). | index.html:4336, index.html:4327 | missing | – | – |
| Y50 | Ctrl+O: projects dialog. | index.html:4337 | missing | – | – |
| Y51 | Ctrl+Shift+N: new project. | index.html:4340 | missing | – | – |
| Y52 | Ctrl+, : settings. | index.html:4338 | missing | – | – |
| Y53 | Ctrl+L: show/hide logs. | index.html:4339 | missing | – | – |
| Y54 | Ctrl+B: show/hide the file sidebar. | index.html:4342 | missing | – | – |
| Y55 | Ctrl+J: show/hide the Claude panel (brings it to the front if it is behind another tab). | index.html:4343 | missing | – | – |
| Y56 | Ctrl+Shift+Y and Ctrl+Shift+J: show the caret line in the PDF. | index.html:4341 | missing | – | – |
| Y57 | Ctrl+Shift+R: show/hide the Review panel. | index.html:4332 | missing | – | – |
| Y58 | Ctrl+Shift+M: new Overleaf comment on the selection. | index.html:4333 | missing | – | – |
| Y59 | Ctrl+Shift+G: grammar check with Claude. | index.html:4331 | missing | – | – |
| Y60 | F5: reload what has the focus (see PDF list); not with Alt, key repeat ignored. | index.html:4320 | missing | – | – |
| Y61 | F12: developer tools (also in the PDF window). | index.html:4319 | missing | – | – |
| Y62 | Ctrl+A: selects only inside the focused field, or the raw log/issue list if that was clicked last; never the whole window. | index.html:4374, index.html:4372 | missing | – | – |
| Y63 | Ctrl+H, Ctrl+Shift+H: Home. | index.html:4325 | missing | – | – |
| Y64 | Ctrl+T: Home when the editor does not have the focus (in the editor: `\text{…}`). | index.html:4326, index.html:1619 | missing | – | – |
| Y65 | Ctrl+W: close the project tab (asks for unsent Overleaf changes); an open Home dialog is only closed. | index.html:4326, shell.html:301 | missing | – | – |
| Y66 | Ctrl+1 … Ctrl+8: project tab by position, Ctrl+9: last project tab. | index.html:4326, shell.html:309 | missing | – | – |
| Y67 | Ctrl+Shift+Tab: switcher between projects (most recently used first), release Ctrl opens. | index.html:4324, shell.html:301 | missing | – | – |
| Y68 | Esc: closes dialog, find bar, PDF search, tab overview, pane drag, suggestion list, depending on the focus. | index.html:4321 | missing | – | – |
| Y69 | Shift does not matter for Ctrl+S, Ctrl+Enter, Ctrl+O, Ctrl+L, Ctrl+, ; Ctrl+N without Shift does nothing. | index.html:4328 | missing | – | – |
| Y70 | macOS only: application menu (File, View); on Windows there is no menu bar and all shortcuts are handled by the window. | index.html:6976 | missing | – | – |
| Y71 | Editor-only shortcuts, listed in the editor inventory: Ctrl+Shift+B bold, Ctrl+I italic, Ctrl+T text, Ctrl+/ comment, Tab/Shift+Tab indent, undo/redo, clipboard. | index.html:1617, index.html:1620 | missing | – | – |

### Ctrl+Tab overview

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y72 | Ctrl+Tab opens a centred overview (320–520 px, max 70 % height, light dim, 2 px blur) of all tabs grouped `Editor tabs · <project>`, `PDF tabs`, `Panels` (Claude, Review, Files), `Projects` (other projects, Home). | index.html:4768, index.html:662 | missing | – | – |
| Y73 | The first press selects the tab used before the current one, so a quick Ctrl+Tab flips between two tabs; used order is noted 250 ms after a change (max 80). | index.html:4786, index.html:4359 | missing | – | – |
| Y74 | While Ctrl is held: Tab next, Shift+Tab back (wraps, key repeat ignored), release Ctrl opens, Esc or losing the window focus cancels. | index.html:4744, index.html:4801, index.html:4813 | missing | – | – |
| Y75 | Mouse: hover marks an entry, click opens it, click outside cancels. | index.html:4798 | missing | – | – |
| Y76 | Entries show type badge, name, unsaved dot, subtitle (folder/path) and colour dot; footer hint `Tab: next · Shift+Tab: back · release Ctrl to open · Esc: cancel`. | index.html:4791 | missing | – | – |
| Y77 | Type badges differ in colour, shape and glyph: TeX teal italic, built PDF red page, external PDF dashed red with ↗, Claude orange circle ✳, Review gold, Files/Project violet folder, Home slate house, Bib yellow book, image blue, other files grey with extension. | index.html:4753, index.html:671 | missing | – | – |
| Y78 | `PDF tabs` appear only with reference PDFs or when the PDF shares an area; `Files` only when it shares an area; `Review` only for Overleaf projects. With fewer than 2 entries nothing opens. | index.html:4360, index.html:4783 | missing | – | – |
| Y79 | Opening a panel entry shows it wherever it is (also closed or folded) and focuses it. | index.html:4805 | missing | – | – |

### Side-by-side view of two projects

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y80 | Two projects share one window: one toolbar and one file panel at the left edge (of the active project), each project shows its editor half; the PDF is a tab there. Clicking a half makes it active. | index.html:4847, index.html:4849 | missing | – | – |
| Y81 | The shared file panel (default 240 px) is resized at its right edge: 170 px to 35 % of the window; width and hidden state apply to both projects. | index.html:4615, index.html:4469 | missing | – | – |
| Y82 | Dialogs, the Ctrl+Tab overview and popups cover the whole window, not only their half; toasts are centred in their half. | index.html:4622, index.html:154 | missing | – | – |
| Y83 | After leaving the view the normal layout of each project is back and the PDF is fitted to the width again (300 ms). | index.html:4847 | missing | – | – |

### Context menus (native menus)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y84 | Text fields keep the system menu; no menu over dialogs or the suggestion list; the editor has its own menu (editor inventory). `Show in Explorer` is the Windows label. | index.html:5013, index.html:4868 | missing | – | – |
| Y85 | Folder in the tree: New file here…, New folder here… \| Rename…, Move to Trash \| Copy path, Show in Explorer. | index.html:4906 | missing | – | – |
| Y86 | File in the tree: Open, Set as main document (.tex, not main), Insert \input{…} at cursor / Insert \includegraphics{…} at cursor \| Rename…, Duplicate, Move to Trash (disabled for main) \| Copy path, Open with default app, Show in Explorer. | index.html:4916 | missing | – | – |
| Y87 | `Insert …` writes `\input{path}` or `\includegraphics[width=0.8\linewidth]{path}` at the caret; without an open text file: `Open a .tex file first`. | index.html:4875 | missing | – | – |
| Y88 | Empty area of the file panel: New file…, New folder…, Refresh \| Show in Explorer (project), Show/Hide build folder \| Hide file sidebar \| Close project. | index.html:4933 | missing | – | – |
| Y89 | Outline entry: Go to section \| Hide file sidebar. | index.html:4930 | missing | – | – |
| Y90 | Editor tab: Close, Close others, Close all \| Reveal in file tree, Copy path, Show in Explorer \| Change color ▸ (7 colours, No color; current one marked). | index.html:4948, index.html:2860 | missing | – | – |
| Y91 | `Close others` and `Close all` drop the tabs without saving first; an edit younger than the 250 ms autosave can be lost — fix this in the port. | index.html:4881 | missing | – | – |
| Y92 | Pinned bibliography tab: Change color ▸ \| Copy path. | index.html:4946 | missing | – | – |
| Y93 | Docked PDF tab: only the disabled entry `Compiled PDF — always green`. | index.html:4946 | missing | – | – |
| Y94 | Claude panel: Copy (enabled with selection) \| Attach files…, Fix compile error with Claude, New chat, Open Claude Code terminal / Back to the chat, Hide panel. | index.html:4959 | missing | – | – |
| Y95 | Project button: Projects…, New project… \| Show in Explorer, Close project. | index.html:4965 | missing | – | – |
| Y96 | Raw log: Copy, Select all \| Copy whole log. | index.html:4970 | missing | – | – |
| Y97 | Issue: Go to line, Copy message (with `(file:line)`) \| Recompile. | index.html:4973 | missing | – | – |
| Y98 | Compiled PDF: Jump to source here (on a page) \| Zoom in, Zoom out, Fit width, Find in PDF… \| Reload PDF (F5), Open another PDF…, Back to my PDF / Close this PDF (if another is shown) \| Download PDF…, Open PDF in default viewer, Show PDF in folder (disabled without PDF) \| Recompile, Clean build, Show/Hide logs. | index.html:4994 | missing | – | – |
| Y99 | Reference PDF: Zoom in, Zoom out, Fit width, Find in PDF… (on a page) \| Reload from disk (F5), Open another PDF…, Back to my PDF, Close this PDF \| Open PDF in default viewer, Show in Explorer, Copy path (backslashes on Windows) \| Change color ▸ (on its tab). | index.html:4983 | missing | – | – |
| Y100 | Everywhere else (general menu): Recompile, Clean build (recompile from scratch) \| Projects…, New project…, Close project \| Show/Hide file sidebar, Reset panel sizes, Show/Hide logs, My dictionary…, Settings…. | index.html:4886 | missing | – | – |
| Y101 | `Copy …` entries confirm with the toast `Copied`. `Copy path` in the tree copies the path relative to the project. | index.html:4869 | missing | – | – |

### Motion and look

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| Y102 | Animations 140–260 ms with a spring or ease curve, never on the typing path; all off with the system setting "reduce motion". | index.html:644, theme.css:65 | missing | – | – |
| Y103 | Buttons lift 1 px on hover and shrink to 96 % when pressed; keyboard focus shows a 2 px accent ring. | index.html:704, theme.css:43 | missing | – | – |
| Y104 | Fonts: Inter (UI, 13.5 px) and JetBrains Mono (code), both bundled; scrollbars 11 px, thin rounded thumb. | theme.css:14, theme.css:24 | missing | – | – |
