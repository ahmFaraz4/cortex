## Files, buffers, saving, file tree

Paths are relative to the project folder and use `/`. "Toast" = message at the bottom, visible 2.4 s.

### Typing, dirty state, saving

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F01 | Every input updates the buffer text; `dirty` = text differs from `saved` (last text read from or written to disk). Undoing back to the saved text clears the dirty state. | index.html:2509 | partly | project/src/docs.rs `Doc::dirty` | `crates/project/tests/save.rs` (real files). Logic only; the visible part is the app's and not checked here. |
| F02 | Footer shows `Unsaved…` while the open text file is dirty, `Saved` otherwise, empty for images/PDF/binary or when no file is open. | index.html:2509, index.html:2604 | missing | – | – |
| F03 | Autosave: 250 ms after the last keystroke all dirty buffers are saved (timer restarts on each keystroke). While an Overleaf sync runs, saving is postponed and retried every 250 ms. | index.html:2510 | missing | – | – |
| F04 | After an autosave, auto-compile is scheduled if the Auto switch is on. | index.html:2510 | missing | – | – |
| F05 | "Typing" means a keystroke within the last 350 ms (`TYPE_GAP`); expensive PDF work waits for such a gap, polled every 50 ms, at most 3000 ms. | index.html:2506, index.html:2508 | missing | – | – |
| F06 | Saving writes every dirty text buffer of the project (not only the visible file), one after another, UTF-8. | index.html:2604 | done | project/src/docs.rs `save_all` | `crates/project/tests/save.rs` (real files) |
| F07 | Before each write the file is re-read; if the disk differs from `saved` it is merged first (three-way), then the merged text is written. Changes by others are never overwritten. | index.html:2604 | done | project/src/files.rs `save` | `crates/project/tests/save.rs` (real files): merging_while_typing |
| F08 | After the write `saved` = exactly the text that was written; if the user typed meanwhile the buffer stays dirty. | index.html:2604 | done | project/src/docs.rs | `crates/project/tests/save.rs` (real files): merging_while_typing |
| F09 | Write error: toast `Could not save <file>: <message>`; buffer stays dirty, other files are still saved. | index.html:2604 | done | project/src/docs.rs `DocNote::SaveFailed` | `crates/project/tests/save.rs` (real files): failed_saves_keep_the_text_and_latin1_survives |
| F10 | Known weakness to fix in the port: closing a tab whose save failed (or was postponed by an Overleaf sync) drops the unsaved text. | index.html:2885 | partly | project/src/docs.rs `close` | fixed in the logic: `close(rel, false)` refuses while text is unsaved; `crates/project/tests/save.rs` (real files). The question to the user is the app's |
| F11 | All save and disk-check operations run through one serial queue (`diskLock`), so a read never overlaps a write; an error in one does not block the queue. | index.html:2583 | done | project/src/files.rs, core/src/fsio.rs | `crates/project/tests/save.rs` (real files): saving_never_empties_a_file. Better: also written through a temporary file, never truncated |
| F12 | Explicit flush (switch file, compile, move, close, project switch, update, Overleaf sync, app close) cancels the 250 ms timer and saves immediately. | index.html:2603 | partly | project/src/docs.rs `save_all`, `settled` | the callers are the app's |
| F13 | Line endings: a file is loaded as is; the text area normalises CRLF/CR to LF for editing. Change marks compare with LF-normalised texts. | index.html:2622 | done | project/src/files.rs `decode`, `encode` | `crates/project/tests/save.rs` (real files). Line endings, BOM and Latin-1 are kept on saving |

### External changes: detection and merge

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F14 | Reading for a check: if the text equals `saved`, done. Otherwise wait 60 ms and re-read, then every 120 ms (max 8 reads) until two consecutive reads are equal and non-empty (half-written files are not taken). | index.html:2586 | done | project/src/files.rs | `crates/project/tests/save.rs` (real files): emptied_for_good_keeps_the_text, outside_changes_show_and_are_marked |
| F15 | A file that suddenly is empty while `saved` was not is never taken over; one toast `<file> was emptied outside Cortex — your text is kept in the editor` (once until the file has content again). | index.html:2586 | done | project/src/docs.rs `DocNote::Emptied` | `crates/project/tests/save.rs` (real files): emptied_for_good_keeps_the_text |
| F16 | If the buffer has no own edits, the disk text replaces it; if disk equals the base or the own text, nothing happens. | index.html:2540 | done | project/src/docs.rs | `crates/project/tests/save.rs` (real files): outside_changes_show_and_are_marked |
| F17 | Own edits plus outside edits: line-based three-way merge (base = `saved`). Non-overlapping hunks of both sides are kept. | index.html:2540 | done | project/src/docs.rs, rc-text `merge3` | `crates/project/tests/save.rs` (real files): merging_while_typing |
| F18 | Both sides only inserted at the same place: both are kept, the outside lines first, then the own lines. | index.html:2553 | done | rc-text `merge3` | tests of rc-text |
| F19 | Both sides changed the same lines: the outside version wins, the own lines are copied to the clipboard (several places joined by `…` lines) and a toast says `<who> changed lines in <file> that you were editing — its version was kept, your lines are in the clipboard (Ctrl+V)`. | index.html:2572 | partly | project/src/docs.rs `DocNote::Lost` | `crates/project/tests/save.rs` (real files): merging_while_typing. Clipboard and toast: app |
| F20 | When new text is put into the open file, caret, selection and scroll position are kept: positions before the common prefix stay, after the common suffix shift, in between are clamped. | index.html:2561 | partly | rc-text `set_text` | the text edit is minimal; caret and scroll: editor |
| F21 | In Review mode (Overleaf) outside changes are recorded as suggestions too. | index.html:2572 | missing | – | – |
| F22 | Polling every 1000 ms: open clean text files are checked by mtime only; the file is read only when the mtime is new. | index.html:2682, index.html:2704 | done | project/src/files.rs | `crates/project/tests/save.rs` (real files): visible in less than 1.5 s and never written to the file |
| F23 | Every third poll (3 s) also the `.tex/.bib/…` project files that are not open are checked by mtime; a changed one is reported by toast and its old text is remembered. | index.html:2693 | partly | project/src/docs.rs `set_project_texts` | `crates/project/tests/save.rs` (real files). Logic only; the visible part is the app's and not checked here. |
| F24 | Polling is skipped while: no project, window hidden, Overleaf sync, editor read-only, or typing (< 350 ms). It stops when the project changes during the check. | index.html:2682 | partly | project/src/docs.rs `set_active` | the conditions are set by the app |
| F25 | Window gets focus: all open text files are checked at once (unless an Overleaf sync runs). | index.html:4863 | partly | project/src/docs.rs `check_now` | called by the app |
| F26 | Outside change found: project scan is scheduled (1200 ms) and, if Auto is on and Claude is not busy, an auto-compile. If merging left own edits, the merged text is saved. | index.html:2701, index.html:2594 | missing | – | – |
| F27 | Author name in messages: `Claude` while the Claude chat is working, otherwise `Another program`. | index.html:2657 | missing | – | – |

### Marks for outside changes

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F28 | Toast `<who> changed <file> (line N) — marked until you click there` (first changed line; no line number for files that are not open). | index.html:2657 | partly | project/src/docs.rs `DocNote::toast` | `crates/project/tests/save.rs` (real files). Logic only; the visible part is the app's and not checked here. |
| F29 | Changed words are marked with an orange background (rgba(217,119,87,.26) light / .36 dark). With equal line counts only the changed part of a line, extended to whole words (letters/digits), is marked. | index.html:2638, index.html:581 | partly | rc-text `Marks`, project/src/docs.rs | `crates/project/tests/save.rs` (real files): outside_changes_show_and_are_marked. Logic only; the visible part is the app's and not checked here. |
| F30 | Added lines or blocks with a different number of lines are marked as whole lines. | index.html:2638 | partly | rc-text `Marks`, project/src/docs.rs | `crates/project/tests/save.rs` (real files): outside_changes_show_and_are_marked. Logic only; the visible part is the app's and not checked here. |
| F31 | Deleted text: the line now at that place gets a 2 px dotted orange underline instead of a background. | index.html:2638, index.html:582 | partly | rc-text `Marks`, project/src/docs.rs | `crates/project/tests/save.rs` (real files): outside_changes_show_and_are_marked. Logic only; the visible part is the app's and not checked here. |
| F32 | A click into a line of a changed place removes all marks of that change group (also its other lines); a click elsewhere keeps them. | index.html:2674 | partly | rc-text `Marks`, project/src/docs.rs | `crates/project/tests/save.rs` (real files): outside_changes_show_and_are_marked. Logic only; the visible part is the app's and not checked here. |
| F33 | Marks move along with own typing before them; editing inside a marked place removes its mark. | index.html:2631, index.html:2625 | partly | rc-text `Marks`, project/src/docs.rs | `crates/project/tests/save.rs` (real files): outside_changes_show_and_are_marked. Logic only; the visible part is the app's and not checked here. |
| F34 | Marks belong to the file (buffer) and are kept when switching tabs; they are drawn only, never written into the file, the copied text or Overleaf. Own saves are never marked. | index.html:2621 | partly | rc-text `Marks`, project/src/docs.rs | `crates/project/tests/save.rs` (real files): outside_changes_show_and_are_marked. Logic only; the visible part is the app's and not checked here. |
| F35 | A file changed while it was not open shows its marks as soon as it is opened. | index.html:2659 | partly | rc-text `Marks`, project/src/docs.rs | `crates/project/tests/save.rs` (real files): outside_changes_show_and_are_marked. Logic only; the visible part is the app's and not checked here. |

### File tree

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F36 | Tree order: folders first, then files, each sorted by name with natural number order; max depth 7 levels (depth 0–6). | index.html:2705 | done | project/src/tree.rs | unit tests in project/src/tree.rs |
| F37 | Hidden in the tree: names starting with `.`; the top-level `build` folder unless "Show build folder" is on; LaTeX by-products (`aux log out toc lof lot fls fdb_latexmk synctex.gz synctex bbl blg bcf run.xml nav snm vrb xdv fmt`) outside `build`. | index.html:2705, index.html:873 | done | project/src/tree.rs | unit tests in project/src/tree.rs |
| F38 | Row: 14 px indentation per level (+6 px), arrow for folders (rotates 90° when open), icon, name with ellipsis, min height 28 px, radius 9 px. | index.html:2727, index.html:158 | missing | – | – |
| F39 | Icon colours: `.tex` #14b8a6, `.bib` #e0a30b, images (png jpg jpeg gif svg webp) #3b82f6 with an image icon, everything else grey. | index.html:170, index.html:2727 | missing | – | – |
| F40 | The main document has the badge `MAIN` (accent colour). | index.html:2727 | missing | – | – |
| F41 | The open file (or last clicked folder) is highlighted with selection background and a 3 px accent bar on the left. | index.html:160, index.html:2727 | missing | – | – |
| F42 | Hover: row background, 2 px shift to the right, and action buttons appear: star `Set as main document` (only .tex that is not main), pencil `Rename`, bin `Move to Trash`. | index.html:2727, index.html:165 | missing | – | – |
| F43 | Tooltips on rows: images/PDF `Drag into the editor to insert it as a figure`, .tex `Drag into the editor to insert \input`. | index.html:2727 | missing | – | – |
| F44 | Empty states: `Empty project`; without a project `Open or create a project`. | index.html:2727 | missing | – | – |
| F45 | Click on a folder toggles it and makes it the target for new files/uploads; newly shown rows (max 30) fade in one after the other, 14 ms apart. | index.html:2738 | missing | – | – |
| F46 | Click on a file opens it; its folder becomes the target for new files (root = project root). | index.html:2738 | missing | – | – |
| F47 | Star: sets the main document, writes `main` to `.cortex.json`, toast `<file> is now the main document`, recompiles. | index.html:2743 | partly | project/src/config.rs `Config::update` | unit tests in project/src/config.rs. Logic only; the visible part is the app's and not checked here. |
| F48 | Expanded folders are kept while the project is open; on opening a project the main file's folder and top-level `sections`/`chapters` are expanded. | index.html:3903 | missing | – | – |
| F49 | Scroll position of the tree and the outline is kept while the panel is hidden. | index.html:4646 | missing | – | – |
| F50 | Hint box below the tree: `Drop files here · drag images into the editor` (dashed border). | index.html:772 | missing | – | – |
| F51 | File panel buttons: Hide sidebar, New file, New folder, Upload files, Show project folder, Refresh. Without a project new/upload/show do nothing. | index.html:764, index.html:3085, index.html:3090 | missing | – | – |
| F52 | `Show project folder` opens Explorer with the main file selected. | index.html:3089 | missing | – | – |

### Drag & drop in the tree

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F53 | Dragging a row inside the tree moves the file/folder: target is the folder row under the mouse, the folder of a file row, or the root for empty space. | index.html:3093 | missing | – | – |
| F54 | Valid target gets a 2 px dashed accent outline (folder row or whole tree); dropping into the same folder, onto itself or into its own child is refused (no-drop cursor). | index.html:3097, index.html:161 | partly | project/src/ops.rs `drop_ok` | unit tests in project/src/ops.rs. Logic only; the visible part is the app's and not checked here. |
| F55 | Files dropped from Explorer are copied into the folder row under the mouse, else into the current target folder; the folder row is outlined while hovering. | index.html:3118 | partly | project/src/ops.rs `import_files` | unit tests in project/src/ops.rs. Logic only; the visible part is the app's and not checked here. |
| F56 | Dragging a file from the tree into the editor inserts at the drop position: images/pdf/eps open the figure dialog, `.tex` becomes `\input{path without .tex}`, other files their path (relative to the main file). | index.html:2897, index.html:2923 | partly | project/src/ops.rs `rel_to_main` | unit tests in project/src/ops.rs. Logic only; the visible part is the app's and not checked here. |
| F57 | Dragging also works from one project's tree into the other project's editor in side-by-side view (the path travels in the text). | index.html:2896 | missing | – | – |
| F58 | A tree file can be dropped on the Claude panel (terminal: path is typed; chat: attached). | index.html:5527 | missing | – | – |

### Opening files and buffers

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F59 | Text files: `tex bib sty cls txt md bst bbx cbx csv dat json tikz ltx dtx ins cfg def latexmkrc gitignore yml yaml py m lua` and files without extension; all others are image, pdf or binary. | index.html:2751, index.html:871 | partly | project/src/files.rs `decode` | `crates/project/tests/save.rs` (real files). Logic only; the visible part is the app's and not checked here. |
| F60 | Unreadable file: toast `Cannot open <file>: <message>`, no tab is opened. | index.html:2751 | partly | project/src/docs.rs `DocNote::OpenFailed` | not tested; the toast is the app's |
| F61 | Opening a file saves dirty buffers first, stores caret, selection and scroll of the previous file, adds a tab at the end if new, and restores the target's caret, selection and scroll. | index.html:2791 | missing | – | – |
| F62 | Opening gives the editor keyboard focus and marks the caret line; footer shows `<project> / <path>`. Tab contents fade in when the shown file changes. | index.html:2800 | missing | – | – |
| F63 | Images (png jpg jpeg gif svg webp) are shown centred, scaled down to fit, white background, radius 10 px; no "Show in PDF" button. | index.html:2812, index.html:260 | missing | – | – |
| F64 | PDFs from the tree open as an editor tab with a full PDF viewer of their own (selection, zoom, links), kept alive while the tab is open. | index.html:2820 | missing | – | – |
| F65 | Such a PDF is reloaded when its tab is shown again and the mtime changed (e.g. build PDF after a compile). | index.html:2822 | missing | – | – |
| F66 | PDF cannot be read/opened: message `<file> could not be read.` or `could not be opened as a PDF (it may be damaged or still being written).` with buttons `Try again` and `Open in default app`. | index.html:2829 | missing | – | – |
| F67 | Other binary files: `<file> is not a text file and can't be edited here.` with button `Open in default app`. | index.html:2814 | missing | – | – |
| F68 | No open file: empty, disabled editor and `—` as path. | index.html:2800 | missing | – | – |

### Remembered tabs per project

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F69 | Per project: open tabs, order, active tab, caret/selection and scroll of each text file are stored in the settings, 150 ms after every tab change, every 5 s, and on exit; written only when something changed. | index.html:2761, index.html:2789 | missing | – | – |
| F70 | On opening a project the tabs come back in the same order; missing files are skipped silently, caret is clamped to the text length. | index.html:2776 | missing | – | – |
| F71 | If the active file is missing the last restored tab is opened, without any tab the main document. Closing all tabs removes the memory. | index.html:2776, index.html:2773 | missing | – | – |

### New, rename, move, delete, import

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F72 | New file/folder dialog: subtitle `Inside “folder”` or `In the project root`; placeholders `chapters/new-section.tex` / `figures`. Sub-paths are allowed, missing folders are created, leading `/` removed. | index.html:2988 | partly | dialogs/src/ask.rs `Ask`, project/src/ops.rs `new_file`, `new_folder` | unit tests in project/src/ops.rs; the dialog with its rename text only. The app does not use it yet. |
| F73 | New `.tex` files start with `% <path>` and an empty line, others are empty; the file is opened, its folders expanded. Existing file: toast `That file already exists`. | index.html:2988 | partly | project/src/ops.rs `new_file` | unit tests in project/src/ops.rs. Logic only; the visible part is the app's and not checked here. |
| F74 | Rename dialog has the current name preselected; empty or unchanged name does nothing. | index.html:3007 | partly | dialogs/src/ask.rs `Ask::rename` | Linux: tests/ask.rs `rename`; unchanged name not tested. The app does not use it yet. |
| F75 | Move/rename: refused into itself (`A folder cannot be moved into itself`) or if the target exists (`“…” already exists – nothing was moved`); target folders are created. | index.html:3013 | done | project/src/ops.rs `move_path` | unit tests in project/src/ops.rs |
| F76 | Move/rename: dirty files are saved first; open tabs, the active file, expanded folders and the main document (`.cortex.json`) follow the new path. | index.html:3013 | partly | project/src/ops.rs `move_path`, docs.rs `moved` | unit tests in project/src/ops.rs. Logic only; the visible part is the app's and not checked here. |
| F77 | References are updated after a move: `{old}` or `,old` → new in all project .tex files, with and without extension, folder prefixes, and the short form via `\graphicspath`. Toast `Updated N reference(s) to the moved file`. | index.html:3039 | done | project/src/ops.rs `move_path` | unit tests in project/src/ops.rs. Old bug not copied: `\label`, `\ref`, `\cite` with the same name stay as they are |
| F78 | References are not touched when the main file itself moved. | index.html:3030 | done | project/src/ops.rs `move_path` | unit tests in project/src/ops.rs |
| F79 | Delete asks `Move to Trash?` – `“<path>” (and everything inside it) will be moved to the Trash. You can restore it from there.`; uses the Windows Recycle Bin, closes affected tabs. | index.html:3061 | partly | dialogs/src/ask.rs `Confirm`, project/src/ops.rs `delete` | Linux: tests/ask.rs `confirm`. Recycle Bin of Windows not tried. The app does not use it yet. |
| F80 | The main document cannot be deleted: toast `This is the main document — set another main file first.` A folder that contains it is not protected. | index.html:3061 | done | project/src/ops.rs `can_delete` | unit tests in project/src/ops.rs: main_document_is_protected. Old bug not copied: a folder that contains it is protected too |
| F81 | Upload button (multi-select) and Explorer drop copy files into the target folder, overwriting files with the same name; toast `N file(s) added to <folder>`. | index.html:3074 | partly | project/src/ops.rs `import_conflicts`, `import_files` | unit tests in project/src/ops.rs: import_never_overwrites. Old bug not copied: files with the same name are kept unless the user chooses to replace them. The question is the app's |
| F82 | Duplicate: creates `<name>-copy.ext`, then `-copy2`, `-copy3` …; toast `Created <path>`. | index.html:4870 | done | project/src/ops.rs `duplicate` | unit tests in project/src/ops.rs |
| F83 | While an Overleaf sync runs, new/rename/move/delete/import are refused: `Overleaf sync is running – please wait`. | index.html:2988 | partly | project/src/ops.rs `SYNC_RUNS` | text only; the app has to ask |

### Insert figure dialog

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| F84 | Opens after dropping an image/pdf/eps; extra-wide dialog (940 px), left the fields, right a live preview. | index.html:2929 | partly | dialogs/src/figure.rs | Linux: tests/projects.rs `figure`, screenshots compared. Opening it after a drop is the app's. The app does not use it yet. |
| F85 | Size: slider 10–100 % step 5 coupled with a number field 5–100; default 80, last used value remembered (`figW`). Written as `0.8\textwidth` without trailing zeros, 100 % as `\textwidth`. | index.html:2929, index.html:2958 | partly | dialogs/src/figure.rs | Linux: tests/projects.rs `figure` (block compared as text) and unit tests in figure.rs. Remembering the size is the app's. The app does not use it yet. |
| F86 | Label: checkbox (on), prefilled `fig:<file name in lower case, other characters → ->`; `fig:` is added if missing. | index.html:2932 | partly | dialogs/src/figure.rs | Linux: tests/projects.rs `figure` (block compared as text) and unit tests in figure.rs. Remembering the size is the app's. The app does not use it yet. |
| F87 | Caption: checkbox (on), prefilled `Caption belongs here...` selected and focused after 50 ms; line breaks become spaces. | index.html:2929 | partly | dialogs/src/figure.rs | Linux: tests/projects.rs `figure` (block compared as text) and unit tests in figure.rs. Remembering the size is the app's. The app does not use it yet. |
| F88 | Position: `Exactly here [H]`, `Best position [htbp]`, `Top of the page [t]`; default H if the `float` package is loaded (open files, main file or preamble.tex), else htbp. | index.html:2934 | partly | dialogs/src/figure.rs | Linux: tests/projects.rs `figure` (block compared as text) and unit tests in figure.rs. Remembering the size is the app's. The app does not use it yet. |
| F89 | Preview shows the image or page 1 of a PDF at the chosen width with the note `N % of the text width`; svg/eps: `No preview for this file type`. Below the fields the LaTeX code is shown live. | index.html:2929 | partly | dialogs/src/figure.rs | Linux: tests/projects.rs `figure`, `figure_pdf` (real PDFium): image, PDF and no preview. The app does not use it yet. |
| F90 | Path in `\includegraphics` is relative to the main file, shortened by the longest matching `\graphicspath` entry. | index.html:2913, index.html:2917 | done | project/src/ops.rs `graphics_ref` | unit tests in project/src/ops.rs |
| F91 | Insert puts the figure block on its own lines with the current indentation, selects the caption text, toast `Figure inserted`; Cancel returns the caret to the drop position. | index.html:2977 | partly | dialogs/src/figure.rs `place` | unit tests in figure.rs; caret, selection and toast are the app's. The app does not use it yet. |
| F92 | Generated block: `\begin{figure}[pos]`, `\centering`, `\includegraphics[width=…]{…}`, optional `\caption`, optional `\label`, `\end{figure}`; inner lines indented by 2 spaces. | index.html:2955 | partly | dialogs/src/figure.rs | Linux: tests/projects.rs `figure` (block compared as text) and unit tests in figure.rs. Remembering the size is the app's. The app does not use it yet. |
