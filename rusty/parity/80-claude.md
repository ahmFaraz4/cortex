## Claude Code panel (terminal tabs and chat)

Two views in one panel: **terminal view** (default at every start: real `claude` CLI in pseudo-terminals) and **chat view** (own UI on Claude Code's stream-json protocol). Both end with the project tab.


### Panel and availability

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A01 | Ctrl+J toggles the panel; if it is open but hidden behind another tab of its pane or collapsed, the shortcut brings it to the front instead. | index.html:5049 | missing | – | – |
| A02 | Toolbar button "Claude" (orange ✳ logo, tooltip "Claude (Ctrl+J)", label hidden at ≤ 900 px) toggles it; highlighted while open. | index.html:753, 5565, 4548 | missing | – | – |
| A03 | Header: draggable grip with logo + "Claude" (moves the panel to another pane), chat title button (chat view only), "New chat" (+), terminal/chat switch (`>_` icon, lit in terminal view), ✕ "Hide (Ctrl+J)". | index.html:831 | missing | – | – |
| A04 | Open/closed state is saved (`claudeOpen`) and restored when a project opens; the CLI starts only when the panel is really visible for the first time. | index.html:5052, 4551 | missing | – | – |
| A05 | Opening moves the keyboard focus to the terminal (terminal view) or the input box (chat view). | index.html:5048 | missing | – | – |
| A06 | No project: note "Open a project first — Claude then works in its folder." | index.html:5058, 5594 | missing | – | – |
| A07 | CLI search order: `~/.local/bin/claude.exe`, `%APPDATA%/npm/claude.cmd`, `%LOCALAPPDATA%/Programs/claude/claude.exe`, then `where claude`; repeated on each new chat until found. | electron/main.js:284; index.html:5606 | missing | – | – |
| A08 | CLI missing: amber note "Claude Code is not installed. Install it once (PowerShell), then click + …" with the command `irm https://claude.ai/install.ps1 \| iex` (selectable). In terminal view a plain cmd tab opens instead. | index.html:5060, 5607, 5627 | missing | – | – |
| A09 | Offline (DNS lookup of api.anthropic.com fails): note "No internet connection. Claude needs the internet — everything else in Cortex keeps working offline." | index.html:5061; electron/main.js:291 | missing | – | – |
| A10 | Switch button changes between terminal and chat view; terminals keep running, the chat process too. The view is not saved. | index.html:5567 | missing | – | – |
| A11 | Context menu in the panel: Copy (enabled with a selection), Attach files…, Fix compile error with Claude, New chat, "Back to the chat" / "Open Claude Code terminal", Hide panel. | index.html:4956 | missing | – | – |
| A12 | Opening another project in the same view, or closing the tab, ends all terminals and the chat process (whole process tree). | index.html:5595, 5718; electron/main.js:281 | missing | – | – |

### Terminal view: terminal

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A13 | Real pseudo-terminal (ConPTY) with colours, 5000 lines scrollback, blinking cursor, JetBrains Mono 13 px, line height 1.15. TERM `xterm-256color`, truecolor. | index.html:5614; electron/main.js:266 | missing | – | – |
| A14 | Colours come from the app theme (panel background, ink, accent cursor, selection grey 35 %) and change live with it. | index.html:5043, 4737 | missing | – | – |
| A15 | On Windows a tab runs `cmd.exe /k "<claude.exe>"` (so the shell stays after Claude ends) in the project folder; other systems use the login shell. TeX folders are in PATH. | index.html:5632 | missing | – | – |
| A16 | Fit: columns/rows follow the panel; the pty is resized only when the size really changed and 150 ms after the last change (a burst of resizes makes Claude Code print its last message twice). | index.html:5582 | missing | – | – |
| A17 | Never fewer than 2×2 cells; hidden panel or tab is not resized. | index.html:5584; electron/main.js:277 | missing | – | – |
| A18 | Process ended: grey line "[session ended]"; the tab stays until closed. | index.html:5633 | missing | – | – |
| A19 | Ctrl+C with a selection copies it, without selection it is sent (interrupt). | index.html:5619 | missing | – | – |
| A20 | Ctrl+V pastes clipboard text as bracketed paste (CRLF → LF). Without text in a Claude tab it sends Alt+V (`ESC v`; elsewhere Ctrl+V) so Claude Code takes the picture from the clipboard itself. | index.html:5620 | missing | – | – |
| A21 | With the terminal focused, every key it can encode goes only to the terminal: Esc, arrows, Tab, Shift+Tab, Ctrl+A…Z and Ctrl+3…8. So Ctrl+J, Ctrl+T, Ctrl+W, Ctrl+B, Ctrl+Tab and Ctrl+Shift+Tab do not trigger the app there (xterm.js 6 stops these events; read from its source, not tried in the app). Ctrl+Shift+H / R / M / G, Ctrl+1, 2, 9 still reach the app. | index.html:5618, 4318 | missing | – | – |
| A22 | Shift+PageUp / PageDown scroll the terminal's scrollback; typing jumps back to the bottom. | index.html:5614 | missing | – | – |
| A23 | Mouse selection, wheel scrolling, double-click word selection, and mouse reporting to programs, as xterm.js provides. | index.html:5614 | missing | – | – |

### Terminal view: tabs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A24 | Tab bar with any number of tabs of two kinds: Claude Code (round orange ✳) and shell (dark square, green `>_`); width up to 190 px, scrolls horizontally, active tab scrolled into view. | index.html:5658, 387 | missing | – | – |
| A25 | First opening starts exactly one Claude tab, even if two triggers arrive at once. | index.html:5591 | missing | – | – |
| A26 | Click selects and focuses; ✕ (visible on hover / active tab) or middle click closes and kills its process tree; the neighbour becomes active. | index.html:5678, 5683, 5648 | missing | – | – |
| A27 | Double click opens the "Rename tab" dialog. Tooltip: "<name> — Claude Code / terminal", "Double-click to rename · middle-click to close". | index.html:5684, 5660 | missing | – | – |
| A28 | "+" at the end opens a menu: "New Claude Code chat"; submenu "Continue a Claude Code chat" with the 12 latest chats (title cut at 60 characters, age) or "No earlier chats"; "New terminal (cmd)". | index.html:5669 | missing | – | – |
| A29 | Continuing a chat starts `claude --resume <id>`; the tab is named after its title. | index.html:5626, 5673 | missing | – | – |
| A30 | "+" in the panel header opens a new Claude tab directly. | index.html:5522 | missing | – | – |
| A31 | Tab names: "New chat" for Claude, "cmd · <project>", "cmd · <project> 2" … for shells. | index.html:5628, 5636 | missing | – | – |
| A32 | A Claude tab names itself once from the first typed or pasted prompt: at least 3 characters with a letter, not starting with `/` or `!`. Backspace, Ctrl+U, Ctrl+C and escape sequences are followed. A manual name is never replaced. | index.html:5690 | missing | – | – |
| A33 | Short name rule: first sentence, German/English filler words at the start removed, at most 4 words / 28 characters, no trailing filler word, hard limit 32, first letter capital, fallback "Chat". | index.html:5703 | missing | – | – |
| A34 | All tabs closed: "No terminal open" with buttons "✳ Claude Code" and ">_ Terminal". | index.html:5662 | missing | – | – |

### Files into the panel

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A35 | Dragging files from Explorer or from the file tree over the panel shows a dashed overlay "Drop to attach". | index.html:5525, 375 | missing | – | – |
| A36 | Terminal view: dropped / attached files are typed as paths (backslashes, quoted when they contain spaces, trailing space, not submitted) into the active Claude tab, else the first Claude tab, else the active tab. | index.html:5536, 5717 | missing | – | – |
| A37 | No running tab: toast "Open a Claude Code tab first, then drop the files again". | index.html:5539 | missing | – | – |
| A38 | Chat view: files become attachments. Paperclip button and "Attach files…" open a native multi-file dialog; same rules in both views. | index.html:5523, 5532 | missing | – | – |

### Fix with Claude

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A39 | Triggers: "Fix error" button in the panel, buttons at error entries in the log / issue cards, context menu. Opens the panel if needed. | index.html:5543, 5564, 3400, 3403 | missing | – | – |
| A40 | Prompt contains message, file, line, 3 source lines around it, a log excerpt (max. 2500 characters), main document and build folder. The Rust app must name its own build folder here. | index.html:5549, 5552 | missing | – | – |
| A41 | No error: toast "No compile error to fix". | index.html:5546 | missing | – | – |
| A42 | Terminal view: uses the active or first Claude tab, else opens one named "Fix compile error" (waits up to 5 s for the pty + 1.2 s for start-up), pastes and submits. | index.html:5554 | missing | – | – |
| A43 | Chat view: sent as a message; while Claude works: toast "Claude is still working — try again when it is done". | index.html:5562 | missing | – | – |

### Chat view: start, history

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A44 | Welcome screen: large logo, "Claude in <project>", three suggestions (Fix the compile errors, Check spelling & grammar, Make a LaTeX table from data) that send on click. | index.html:5069 | missing | – | – |
| A45 | Below: "Continue a chat" with the 4 latest chats and "All N chats…". | index.html:5073 | missing | – | – |
| A46 | Title button shows the chat title (first 80 characters of the first message, "New chat" before) and opens the history list. | index.html:5085, 5486 | missing | – | – |
| A47 | History popup: search field (focused), "＋ New chat", chats with age (now, min, h, d), current one highlighted; Enter opens the first, Escape or click outside closes; "No match" / "No earlier chats in this project". | index.html:5086 | missing | – | – |
| A48 | Chats come from Claude Code's own store `~/.claude/projects/<path with non-alphanumerics as ->/*.jsonl`, including those from terminal, VS Code and subfolders (confirmed by the recorded cwd); 60 newest. | electron/main.js:294, 313 | missing | – | – |
| A49 | Chat title: custom title, else summary, else first prompt (120 characters); chats without a real prompt are left out; only the first 4 MB per file are read. | electron/main.js:320 | missing | – | – |
| A50 | Opening a chat shows its messages, tool cards and attachments (no animation, edits collapsed), then "Chat continued — Claude remembers everything above."; the next message resumes it with `--resume`. | index.html:5104 | missing | – | – |
| A51 | While Claude works opening another chat is refused: "Claude is still working — stop it first". | index.html:5106 | missing | – | – |
| A52 | "New chat" button, `/clear` and `/new` stop the process and show the welcome screen. | index.html:5138, 5481 | missing | – | – |

### Chat view: messages

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A53 | User bubble right aligned (max. 88 %, accent gradient, white), images as 56 px thumbnails, other files as chips. | index.html:5161, 409 | missing | – | – |
| A54 | Answers stream in as Markdown: code blocks, inline code, bold, italic, headings 1–3, bullet and numbered lists, http(s) links (open in the browser). | index.html:5165, 5353 | missing | – | – |
| A55 | View follows the text only when it is less than 160 px from the bottom. | index.html:5158 | missing | – | – |
| A56 | Three bouncing dots while Claude works. | index.html:5154 | missing | – | – |
| A57 | Thinking: collapsed block "Thinking…" with pulsing dot, afterwards "Thought for N s", text can be unfolded. | index.html:5221 | missing | – | – |
| A58 | Tool call card: status dot (pulsing, green, red), label (Read, Edit, Write, Run, Search, Find files, Plan, Fetch, Web search, Agent, Edit notebook; MCP names without prefix), relative path / command; click unfolds (max. 320 px high). | index.html:5187, 5200 | missing | – | – |
| A59 | Edits show a red/green diff and are unfolded at once; Write shows the first 60 lines; Plan shows ✓ › ○ items; Run shows command and description; others JSON up to 3000 characters. | index.html:5189, 5204 | missing | – | – |
| A60 | Output of commands and errors is shown up to 4000 characters. | index.html:5212 | missing | – | – |
| A61 | After an edit or command of Claude: changed files are merged into open editors at once (also while typing), the tree is refreshed and a compile starts 700 ms later. | index.html:5216 | missing | – | – |
| A62 | Errors in a red box, notes centred small; text in the chat can be selected and copied. | index.html:5160, 419 | missing | – | – |

### Chat view: input

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A63 | Input grows from 44 to 220 px; Enter sends, Shift+Enter new line, no sending while an IME composes; placeholder "Ask Claude… (paste images, text or files with Ctrl+V)". | index.html:5467, 5476, 842 | missing | – | – |
| A64 | Send button disabled while empty; while Claude works and the input is empty it is a red Stop button. | index.html:5151, 5157, 5478 | missing | – | – |
| A65 | Messages can be sent while Claude works; they are queued. | index.html:5493 | missing | – | – |
| A66 | Stop: button or Escape. Asks the CLI to interrupt (3 s), else kills it; the panel is free again after 4 s at the latest. Open question cards become "Cancelled". | index.html:5243, 5475 | missing | – | – |
| A67 | Each message (not `/commands`) silently adds the open file, caret line, main document and build folder; this line is hidden in the history. | index.html:5488, 5115 | missing | – | – |
| A68 | "/" at the start opens a command list: clear, compact and the CLI's own commands (after the first start), names starting with the text first, 40 at most. | index.html:5441 | missing | – | – |
| A69 | "@" opens a list of project files (30 at most, file name matches first) and inserts the path. | index.html:5447 | missing | – | – |
| A70 | In the list: Up/Down wrap, Enter or Tab take, Escape or losing focus (120 ms) closes, click takes. | index.html:5465, 5470 | missing | – | – |

### Chat view: attachments

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A71 | Attachments show as chips (30 px thumbnail or file type badge, name, ✕) above the input; kept in memory, no temporary files. | index.html:5412 | missing | – | – |
| A72 | Allowed: PNG/JPEG/GIF/WebP, PDF, text files (by extension, or < 400 kB without NUL bytes in the first 4000); else toast "<name>: this file type cannot be sent to Claude". | index.html:5418 | missing | – | – |
| A73 | Ctrl+V takes images, files copied in Explorer, and text. | index.html:5428 | missing | – | – |
| A74 | Pasted text over 4000 characters or 60 lines becomes an attachment "Pasted text (N lines)". | index.html:5433 | missing | – | – |
| A75 | Sending only attachments sends "See the attachment." | index.html:5492 | missing | – | – |

### Chat view: permissions, questions, plans

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A76 | Permission card "Allow <tool>?" with path / command and diff; buttons Allow (focused), the suggestion of the CLI, and Deny. | index.html:5271 | missing | – | – |
| A77 | Suggestion texts: "Allow all edits this session", "Allow everything this session", "Allow & switch mode", "Always allow <Tool(rule)>" (rule cut at 28 characters), "Don’t ask again". A mode change updates the mode picker. | index.html:5250, 5291 | missing | – | – |
| A78 | Text in the input box when denying is sent as the reason: "Denied: <reason>". | index.html:5284 | missing | – | – |
| A79 | Answered cards lose their buttons and show the result (green or red). Requests cancelled by the CLI show "Cancelled". | index.html:5262, 5342 | missing | – | – |
| A80 | Question card: one or more questions with option buttons (single or multiple choice), a free "Other answer…" field each, "Send answer" / "Skip"; nothing chosen → toast "Pick an answer first". | index.html:5296 | missing | – | – |
| A81 | Plan card "Claude’s plan" (Markdown): "Start — edit automatically", "Start — ask before edits", "Keep planning" (input text = feedback). | index.html:5317 | missing | – | – |

### Chat view: mode, model, effort, statistics

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A82 | Mode picker: Ask before edits, Edit automatically (default), Plan mode, Full access; takes effect at once and shows an explaining toast; saved. | index.html:846, 5515, 5041 | missing | – | – |
| A83 | Model picker: Default, Opus, Sonnet, Haiku before the first start, then the list reported by the CLI (cached in the settings); changes live, toast "Model: …". | index.html:5040, 5405, 5504 | missing | – | – |
| A84 | Effort picker: Auto, Low, Medium, High, Extra-high, Max; restarts the CLI with `--resume` before the next message; toast "Effort: …" with "(from the next message)" while working. | index.html:848, 5510 | missing | – | – |
| A85 | Below the input: "<n>k context · 5h limit <n>%" from the CLI's usage and rate limit events. | index.html:5333 | missing | – | – |

### Chat view: protocol and failures

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| A86 | Runs `claude -p --input-format stream-json --output-format stream-json --verbose --include-partial-messages --permission-prompt-tool stdio --permission-mode <mode> [--model] [--effort] [--resume]` in the project folder; starts with the first message. | index.html:5385 | missing | – | – |
| A87 | Handshake `initialize` (30 s) delivers models and commands; other control requests time out after 8 s. | index.html:5232, 5404 | missing | – | – |
| A88 | CLI ends unexpectedly: red message "Claude Code stopped (exit n): <last 600 characters of its error output>"; the next message starts it again with the same chat. | index.html:5397 | missing | – | – |
| A89 | Plan mode denials add the note "Plan mode: Claude did not change anything. …". | index.html:5381 | missing | – | – |
| A90 | Unknown control requests are answered with "Not supported by Cortex" instead of hanging. | index.html:5273 | missing | – | – |
