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
| E121 | Click on an entry jumps to its line | index.html:1891 | done | app/src/proj.rs `make_outline`, files.rs | e2e app, pictures; click written after the old code, not tried |

### Find and replace

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| E122 | Ctrl+F (or the toolbar magnifier, or the editor menu) opens the bar above the text and focuses "Find" with its text selected; a selection within one line is taken as search text | index.html:1894, 2875 | partly | editor/src/find.rs `open` | `tests/ui.rs`: find_bar; shortcut, button and menu entry: app |
| E123 | Ctrl+F opens the PDF search instead when the PDF pane was used last or the PDF tab is shown | index.html:4327, 1894 | partly | app/src/proj.rs `shortcut` | written after the old code, not tried |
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
