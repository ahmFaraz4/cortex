## Compile, log and issues

Note for rustyCortex: the output folder `build` is fixed in the commands below; the port must use a different folder name that cannot clash (see safety limits). Commands run in the main file's folder.

### Triggers

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C01 | Manual compile: Recompile button, Ctrl+S, Ctrl+Enter, context menus, PDF window. All dirty files are saved first. | index.html:3221, index.html:4313 | missing | – | – |
| C02 | Auto-compile after typing: total wait = auto-compile delay (default 400 ms, setting 200–3000), i.e. 250 ms save + remainder; every keystroke restarts it. | index.html:2511 | missing | – | – |
| C03 | Slow documents: if the last run took more than 2000 ms, the wait is at least 30 % of it, capped at 2000 ms. | index.html:2516 | missing | – | – |
| C04 | Unfinished line: auto-compile waits 5000 ms of idle time instead while the caret line is unfinished. | index.html:2517 | missing | – | – |
| C05 | Unfinished means (comment part ignored, editor focused): a lone `\` at the line end, a command that needs an argument at the line end (e.g. `\section`, `\cite`, own commands), an open `{`, or an odd number of `$` (`$$` ignored). Finished: `\item`, `a \\`. | index.html:2521 | missing | – | – |
| C06 | Turning the Auto switch on compiles at once; its state is saved (default on). | index.html:4316 | missing | – | – |
| C07 | Opening a project compiles automatically (after the Overleaf fetch if linked), also when Auto is off. | index.html:3914 | missing | – | – |
| C08 | Also compiled: after "Set as main document", after saving Settings (project open), after outside changes (Auto on, Claude not busy). | index.html:2743, index.html:4275, index.html:2701 | missing | – | – |
| C09 | Only one run at a time: a request during a run is remembered and starts one more run 30 ms after the current one; if Auto is on and the user is typing, the normal delay is used. The remembered run is never a clean build. | index.html:3225, index.html:3351 | missing | – | – |
| C10 | A pending request stops further passes of the running compile. | index.html:3301 | missing | – | – |
| C11 | No compile while an Overleaf merge is unresolved: status `Overleaf: resolve conflicts first`. | index.html:3223 | missing | – | – |
| C12 | Opening another project kills the running TeX process and discards its results. | index.html:3853, index.html:3228 | missing | – | – |

### Engine and commands

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C13 | Compiler: per project (`engine` in `.cortex.json`), else the default setting: pdflatex, xelatex or lualatex. | index.html:937 | missing | – | – |
| C14 | Compile flags: `-interaction=nonstopmode -file-line-error -synctex=1 -output-directory=build <main.tex>`. | index.html:3130 | missing | – | – |
| C15 | The TeX bin folder from Settings is put in front of PATH for every external program. | index.html:898 | missing | – | – |
| C16 | Output goes to `build/` next to the main document; project subfolders are mirrored inside it (needed for `\include`), created only when the folder structure changed. | index.html:3131, index.html:3126 | missing | – | – |
| C17 | Mode `latexmk`: `latexmk -pdf\|-xelatex\|-lualatex -f -interaction=nonstopmode -file-line-error -synctex=1 -outdir=build`. | index.html:3241 | missing | – | – |
| C18 | Timeouts (process is killed, run continues as failed): 180 s per pass/biber/bibtex/latexmk, 240 s for precompiling the preamble. | index.html:903, index.html:3165 | missing | – | – |

### Fast mode (default)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C19 | Precompiled preamble (pdflatex only): the part before `\begin{document}` or `\endofdump` is dumped with `mylatexformat` into `build/cortex-fmt.fmt`; status `Precompiling preamble…`. | index.html:3160, index.html:3144 | missing | – | – |
| C20 | The format is rebuilt when its key changes: preamble without comments, content of files it inputs, mtime of `.sty/.cls` in the project root, engine and main file. Key is kept in `build/.cortex-fmtkey`. | index.html:3157 | missing | – | – |
| C21 | A format with errors (exit code, `! ` in its log, missing file) is deleted and never used; the same preamble is not tried again, compile runs normally with a note in the raw log. | index.html:3170 | missing | – | – |
| C22 | `mylatexformat` not installed: note in the log and no further attempts until Settings are saved, a clean build or another project. | index.html:3173 | missing | – | – |
| C23 | Format file rejected by TeX (other version): falls back to a plain pass in the same run. | index.html:3284 | missing | – | – |
| C24 | Raw log note `Preamble precompiled in N.N s`. | index.html:3178 | missing | – | – |
| C25 | Fast file lookup (pdflatex): the first pass uses `-recorder`; all TeX folders outside the project are remembered in `build/.cortex-kpse.json` (max 400) and later passes search only those (`TEXMFDBS={}`), which saves about 0.65 s per start on Windows. | index.html:3203, index.html:925 | missing | – | – |
| C26 | If a file is missing in the fast lookup, the pass is repeated once with the full TeX database; a file missing there too is a real error and not retried again. | index.html:3272 | missing | – | – |
| C27 | Fast lookup is skipped on Windows when the folder list is longer than 5000 characters. | index.html:929 | missing | – | – |
| C28 | Self-healing: no PDF or fatal error → intermediate files (`aux toc lof lot lol out nav snm bcf run.xml fls`, plus `bbl` if the error is in it) are deleted and the pass is repeated once; skipped if the previous run also failed, unless the error is inside such a file. | index.html:3287, index.html:3185 | missing | – | – |
| C29 | After the first pass the PDF is shown at once, further passes update it. | index.html:3298 | missing | – | – |
| C30 | Up to 4 extra passes, only while hashes of `.aux .toc .lof .lot .out .nav .snm .bbl` change or the bibliography must run. | index.html:3301, index.html:3183 | missing | – | – |
| C31 | Biber runs when a complete `.bcf` changed, `.bbl` is missing, the log asks to rerun Biber, or the contents of the project's `.bib` files changed. Status `Bibliography (biber)…`. | index.html:3306 | missing | – | – |
| C32 | BibTeX runs when there is `\bibdata` in the `.aux` (no `.bcf`) and citations, style or `.bib` contents changed; run inside `build` with `BIBINPUTS=..`. Status `Bibliography (bibtex)…`. | index.html:3310 | missing | – | – |
| C33 | Repeat passes show status `Updating references…`. | index.html:3316 | missing | – | – |
| C34 | Clean build (button `Clean`, menus): moves `build` to the Recycle Bin (fallback: deletes its files), forgets format, bibliography state and file list, then compiles. | index.html:3235 | missing | – | – |

### Status display

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C35 | States of the status pill: grey `Idle`/`Ready`, `run` accent dot pulsing (1 s) with glow, `ok` green, `warn` yellow, `err` red dot plus red tinted pill. The project tab gets the same state. | index.html:3121, index.html:57 | missing | – | – |
| C36 | Texts: `Compiling…`, `Compiled in 1.2 s`, `Compiled · 1.2 s · N warning(s)`, `N error(s) · 1.2 s`, `No PDF — <first error>` or `No PDF produced`, `Compile failed`. | index.html:3342, index.html:3336, index.html:3346 | missing | – | – |
| C37 | The shown time excludes the wait for a typing pause before showing the PDF. | index.html:3327 | missing | – | – |
| C38 | Boxes (over/underfull) are not counted as warnings in the status. | index.html:3330 | missing | – | – |
| C39 | No PDF: the log panel opens by itself on the Issues tab and the full reason is the tooltip of the status. | index.html:3338 | missing | – | – |
| C40 | While compiling the Recompile button has a rotating neon ring (1.3 s), pulsing glow (1.6 s) and a spinning icon (0.9 s); static with reduced motion. | index.html:713, index.html:712 | missing | – | – |

### TeX check

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C41 | On start and after a run without PDF (while no working TeX is known) the tools are checked silently: pdflatex, mylatexformat, biber, latexmk, synctex, 20 s each. | index.html:4292, index.html:3344 | missing | – | – |
| C42 | If pdflatex is missing, a banner in the PDF pane says `No TeX installation found. Install MiKTeX or TeX Live (or set the TeX bin folder in Settings), then recompile.`; it disappears once found. | index.html:4304 | missing | – | – |

### Log and issues panel

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| C43 | Log panel slides up from the bottom of the PDF pane (46 % height, 8 px margin, radius 14 px); toggled by Logs button, Ctrl+L, menus; closed by ✕. | index.html:3408, index.html:331 | missing | – | – |
| C44 | Tabs `Issues` and `Raw log`; raw log opens scrolled to the end and shows the last 300000 characters. | index.html:3410 | missing | – | – |
| C45 | While compiling the open raw log is updated live (last 200000 characters). | index.html:3231 | missing | – | – |
| C46 | Logs button badge: number of errors (red), else number of warnings (yellow), else none. | index.html:3391 | missing | – | – |
| C47 | Issue list sorted errors, warnings, boxes; each with a coloured tag, message, `file · line N`, and for errors the source context lines. Text can be selected. | index.html:3391, index.html:338 | missing | – | – |
| C48 | Empty list: `No errors or warnings. Clean build.` | index.html:3396 | missing | – | – |
| C49 | Click on an issue opens its file (main document if unknown) and jumps to the line. | index.html:3401 | missing | – | – |
| C50 | Errors have a link `Fix with Claude →`; the panel header has `Fix with Claude` when there are errors. It sends message, file, line, 7 source lines and a log excerpt to Claude. | index.html:3391, index.html:5543 | missing | – | – |
| C51 | Errors `file:line: message` (tex sty cls bib bbl ltx) with the `l.N` context found in the next 5 lines; duplicates (same file, line, message) are removed. | index.html:3362 | missing | – | – |
| C52 | Errors `! message` without file: line taken from `l.N` in the next 12 lines; skipped if the same message was already found. | index.html:3372 | missing | – | – |
| C53 | Warnings from LaTeX, packages (`name: ` prefix) and classes, continuation lines `(name) …` joined, line from `on input line N`. | index.html:3376 | missing | – | – |
| C54 | Overfull/Underfull hbox/vbox lines become `Box` entries with their first line number. | index.html:3381 | missing | – | – |
| C55 | If there is no log and the program was not found: error `The TeX program could not be started. Check Settings → TeX installation.` | index.html:3385 | missing | – | – |
| C56 | Lines with errors/warnings are marked in the editor per file (line without file counts for the main document); errors win over warnings, boxes count as warnings. | index.html:3387, index.html:216 | missing | – | – |
| C57 | Paths in logs are converted to project paths (backslashes, `./`, absolute paths inside the project, relative to the main file's folder). | index.html:3354 | missing | – | – |
| C58 | After a run citation numbers for `\cite` suggestions are read from the build. | index.html:3343 | missing | – | – |
| C59 | Issues panel keeps its scroll position while hidden. | index.html:4646 | missing | – | – |
