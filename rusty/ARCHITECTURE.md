# rustyCortex – architecture and rules for contributors (agents)

Native rewrite of Cortex (the Electron app in the repository root) in Rust. The old app at commit `268d035` is the spec;
`rusty/PARITY.md` (built from `rusty/parity/*.md`) lists every function. **Never modify files outside `rusty/`** (except
`.github/workflows/rusty-windows.yml`). UI texts are English and copied verbatim from the old app.

## Libraries (proved in `rusty/spike`)
egui/eframe 0.38 on wgpu (DX12 on Windows), PDFium through `pdfium-render` (library pinned by `tools/get-pdfium.py`),
`portable-pty` + `alacritty_terminal`, RaTeX (KaTeX port) for formulas. No webview except the Overleaf sign-in window. No tokio: threads.

## Crates (`crates/*`)
| crate | what | depends on |
|---|---|---|
| `rc-core` (core) | paths, settings, `fsio` (safe file access), `proc` (child processes), `jobs` (threads → UI mailbox), utils | – |
| `rc-text` (text) | `Buffer` (text, undo, revisions), highlighting, folding, brackets, indent guides, diff/merge3, marks of outside changes, review anchors (`review.js`) | core |
| `rc-lang` (lang) | dictionary, spelling, autocorrect, command catalogue, argument-aware suggestions, project index, hover data, grammar check | core, text |
| `rc-tex` (tex) | compile pipeline, log parser, SyncTeX, tool check | core |
| `rc-project` (project) | project config, templates, import/analysis, file tree, file operations with reference fixing, outside-change polling | core, text |
| `rc-pdf` (pdf) | PDFium worker thread: render, text, links, outline, search | core |
| `rc-term` (term) | pseudo-terminal, VT screen, Claude Code sessions + stream-json protocol | core |
| `rc-overleaf` (overleaf) | git sync, web API (comments, tracked changes), token store, sign-in window helper | core, text |
| `rc-update` (update) | update check for rustyCortex only (never Electron releases) | core |
| `rc-ui` (ui) | theme, fonts, icons, widgets, dialogs, menus, toasts | core |
| `rc-editor` (editor) | editor widget incl. popups, find bar, hover cards | ui, text, lang |
| `rc-pdfview` (pdfview) | PDF pane widget (tabs of reference PDFs, search bar, zoom) | ui, pdf |
| `rc-claude-ui` (claude-ui) | Claude panel: terminal widget + chat | ui, term |
| `rc-review-ui` (review-ui) | Review panel, Overleaf dialogs/info card | ui, overleaf |
| `rc-dialogs` (dialogs) | settings, new project, import, projects, dictionary, figure, confirm/ask, folder picker, home screen | ui, project, tex, lang, update |
| `rustycortex` (app) | window frame, project tabs, split view, panes, file tree, editor tabs, top bar, keys, saving, compile orchestration | all |

## Rules
1. **The UI thread never blocks**: no file access, process, network or PDFium call in `ui()` code. Start work with `rc_core::Jobs`, poll at the start
   of a frame. Per-frame work must be O(visible), typing latency is the top goal. Never call `request_repaint()` unconditionally; an idle app paints nothing.
2. **All project files go through `rc_core::fsio`** (serialised per file, never truncates first). Read-compare-write inside `fsio::in_turn`.
3. Data only in `~/RustyCortex` (`rc_core::paths`). `~/Cortex` is read-only (import). Build files: `paths::build_dir(project)`, outside the project.
   Exceptions, because they belong to the project and not to the app: `.cortex.json` (read, keep unknown keys when writing) and the review state files
   `.cortex-review.json`, `.cortex-review-local.json` (same format, so pending suggestions are not lost or sent twice when switching apps).
4. Widgets take their data by reference and return actions (`Vec<XAction>` enums). They do not know the app. No global mutable state.
5. Known data-loss bugs of the old app are not copied; note them in PARITY ("better than old").
6. Never a dead button: if something does not work, leave it out and list it in PARITY as missing.
7. Text positions: `rc_text::Pos { line, col }`, 0-based, `col` in **bytes** (always on a char boundary). Whole-text offsets are bytes. LF inside, original line ends kept for saving.
8. No personal data, tokens or real names in code, tests, commits. Overleaf only against the local fake server.
9. Licences: MIT/Apache/BSD/OFL-style only, no (L)GPL/AGPL code linked in.

## Working together
- One shared checkout, branch `rusty-cortex`. Edit **only your crates** (plus your rows in `parity/*.md`). Need something in another crate? Message its owner or, if tiny, tell the coordinator.
- Always build with `export CARGO_TARGET_DIR=/home/user/cortex/rusty/target` and only your crate: `cargo test -p rc-x`. 4 cores for everybody: no `--release`, no workspace-wide builds, no `cargo clean`, never delete target.
  Cargo waits for the lock of others; keep single commands under ~2 minutes (run long ones in the background with a log).
- New dependencies: put them in your crate's own Cargo.toml.
- Commit often, only your paths: `tools/push.sh "Short message" crates/x parity/NN-x.md` (locks, adds the attribution, pushes). Never use `git stash`, `checkout`, `reset`, `add -A`, `pull`, `rebase`. Pushes run a Windows CI build, so commit working states.
- UI look: compare with reference screenshots of the old app in `/tmp/claude-0/s/448568151277/scratchpad/ref/` (see INDEX.md there). Render your widget headless with `egui_kittest` (see `crates/ui/tests/gallery.rs`), save PNGs to `target/shots`, and LOOK at them.
- egui 0.38 is newer than you may remember (e.g. `App::ui`, `Id::unique`, `IdSalt`, `ctx.fonts_mut`). Read the source in `~/.cargo/registry/src/*/egui-0.38.1`.
- Code style: compact but readable, short English comments that say why, tests next to the code.

## Module owners inside shared crates
`rc-text`: `buffer.rs` coordinator (ask before changing its API, additions are fine); `highlight.rs`, `fold.rs`, `brackets.rs` editor agent; `diff.rs`, `marks.rs`, `review.rs` Overleaf agent.
`rc-ui`: coordinator; anybody may add a generic widget in a new file `crates/ui/src/<name>.rs` (one line in lib.rs).

## Planned contracts (keep to these names so that the app crate can be written in parallel)
- `rc_editor::EditorView` (one per open text file: scroll, folds, caches) with
  `fn ui(&mut self, ui: &mut egui::Ui, buf: &mut rc_text::Buffer, cx: &mut EditorCx) -> Vec<EditorAction>`; `EditorCx` borrows settings, file path, language service,
  marks (outside changes, line errors/warnings, review decorations, grammar items) and a read-only/lock flag. `goto(line, col)`, `select(range)`, `focus()` methods.
- `rc_lang::Lang` (cheap to share, `Arc`): dictionaries load on a thread; `set_index(ProjectIndex)`; spelling, completion and hover answer synchronously and fast.
- `rc_tex::Compiler`: owns a worker thread; `compile(CompileRequest)`, `cancel()`, `poll() -> Vec<CompileEvent>`.
- `rc_pdf::PdfDoc` handle on a worker thread: `open(path or bytes)`, tiles/pages as `ColorImage`-like RGBA, text, links; `rc_pdfview::PdfView::ui(...) -> Vec<PdfAction>`.
- `rc_term::Terminal` / `rc_term::Chat`; `rc_claude_ui::ClaudePanel::ui(...) -> Vec<ClaudeAction>`.
- `rc_overleaf::{Sync, Web}`; `rc_review_ui::ReviewPanel::ui(...) -> Vec<ReviewAction>`.
- `rc_dialogs::{Settings…Dlg}`: each dialog a struct with `fn ui(&mut self, ctx, …) -> DlgResult<T>` (`Open`, `Cancel`, `Ok(T)`); `rc_dialogs::Home::ui(...) -> Vec<HomeAction>`.
