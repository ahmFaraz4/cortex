## PDF viewer, SyncTeX, reference PDFs, PDF window

The kittest and crates/pdf tests named here also pass on the Windows runner (run 51600758779).

### Showing the compiled PDF

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| P01 | The PDF is loaded only when its mtime changed; "Reload" forces it. | index.html:3438 | partly | crates/pdfview/src/lib.rs | F5/`Reload PDF` force a load; no mtime comparison found, every finished compile loads the new bytes |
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
| P18 | Toolbar/PDF drag handle `PDF` moves the pane (see layout). | index.html:793 | partly | crates/pdfview/src/lib.rs | handle gives `PdfAction::Grip`, wired in the app, only read in the code, not run by this check |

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
| P36 | Forward search brings the PDF to the front (area tab, docked tab, own window, back from a reference PDF), scrolls smoothly so the spot is at one third of the height and shows a 26 px accent bar that fades out within 1.9 s. | index.html:3635, viewer.js:146, index.html:327 | partly | crates/pdfview/src/doc.rs | real app on Linux, one-off script (xvfb): scrolled and marked; back from a reference PDF: kittest reference_tabs. Own window and docked tab: wired in the app, only read in the code, not run |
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
| P53 | Opens with the toolbar button, or by dragging the PDF handle out of the window (window appears at the mouse, offset −200/−20). Size 820 × 1000, minimum 360 × 300, title `<project> — PDF`; only one per project. | index.html:4725, electron/main.js:217 | partly | crates/app/src/panes.rs | wired in the app, only read in the code, not run |
| P54 | While it is open, the PDF pane disappears from the main window; new builds, forward search and theme changes go to the window. | index.html:4709, index.html:3446 | partly | crates/app/src/panes.rs, crates/app/src/comp.rs | wired in the app, only read in the code, not run |
| P55 | Its toolbar: name, zoom, `Fit width`, `Whole page`, page, search (Ctrl+F), `Recompile`, `Logs`, download, default viewer, `Back to main window`. | pdfwin.html:41 | done | crates/pdfview/src/lib.rs | picture pdf-window.png beside the old one |
| P56 | `Whole page` fits a complete page (only in the own window). | pdfwin.html:43, viewer.js:137 | done | crates/pdfview/src/doc.rs | kittest `crates/pdfview/tests/view.rs`: menus_and_window |
| P57 | Double-click jumps to the source in the main window and brings that window to the front; `Logs` also focuses it and opens the log. | index.html:4722, index.html:4720 | partly | crates/app/src/comp.rs | wired in the app, only read in the code, not run |
| P58 | Search bar in the window works like in the pane (120 ms delay, Enter/Shift+Enter, Esc, counter). | pdfwin.html:79 | done | crates/pdfview/src/lib.rs | kittest `crates/pdfview/tests/view.rs`: menus_and_window (Ctrl+F); same code as the pane |
| P59 | Closing the window or `Back to main window` puts the PDF back into the main window; the latter also undocks it from the editor. | index.html:4717, pdfwin.html:89 | partly | crates/app/src/comp.rs, crates/app/src/panes.rs | wired in the app, only read in the code, not run |
| P60 | It closes together with the project, the project switch and the main window; its position is not remembered. | index.html:4730, electron/main.js:89 | missing | – | not looked into; belongs to the app |
| P61 | The window uses the same theme and reloads it live. | pdfwin.html:72 | partly | crates/pdfview/src/lib.rs | colours are read from the theme in every frame; not tried in a second window |
| P62 | Loading state: spinner with `Loading…`. | pdfwin.html:53 | done | crates/pdfview/src/lib.rs | written, not photographed |
