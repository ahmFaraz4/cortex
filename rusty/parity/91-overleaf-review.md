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
