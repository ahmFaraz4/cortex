## Overleaf synchronisation (Git bridge)

Overleaf projects are Git clones of `https://git.overleaf.com/<id>`; the real service is never used for testing (local bare repository, `tests/overleaf.test.js`).


### Toolbar button and state

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O01 | The Overleaf group (button + ▾) is only visible for projects with the Git remote `overleaf`; it appears by itself after the first status check. | index.html:5735, 750 | missing | – | – |
| O02 | Main button: sync icon, "Overleaf", status line under it; the status line is hidden below 1100 px window width, the whole text below 900 px (icon only). | index.html:59, 66 | missing | – | – |
| O03 | States: green "Up to date · <age>"; accent "N changes to upload" with number badge; amber "Last sync failed — retry" with "!"; amber "Conflicts to resolve" with "!". | index.html:5728 | missing | – | – |
| O04 | Age text: just now (< 45 s), N min ago, N h ago, then the date; "never". | index.html:5727 | missing | – | – |
| O05 | While syncing: "Syncing…", icon spins, button disabled. | index.html:5745, 5822 | missing | – | – |
| O06 | Status is offline (git status + commits ahead of the last known remote) and is refreshed when a project opens, after a sync and every 20 s while the window has focus — not after each save, so the count can lag up to 20 s. | electron/overleaf.js:227; index.html:5735, 6585 | missing | – | – |
| O07 | Tooltip: "Sync now: download your colleagues’ changes from Overleaf and upload yours", or with conflicts "Some files collide with your colleagues’ changes — click to resolve". | index.html:5746 | missing | – | – |
| O08 | ▾ opens an info card (right aligned, 6 px below): project name and id, status, last sync (date and time), not uploaded files / change sets, last error code and age, folder. | index.html:5750 | missing | – | – |
| O09 | Info card: switch "Show Overleaf comments and changes", text on the current mode (Edit / Review), buttons "Sync now" or "Resolve conflicts", "Open in Overleaf", "Show folder". | index.html:5763 | missing | – | – |
| O10 | Info card closes on a second click on ▾ or a click elsewhere, and updates while open. | index.html:5752, 5770 | missing | – | – |

### Sync run

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O11 | Click on Overleaf: save all files → commit local changes → fetch → merge → push. Never force push, reset or rebase. | index.html:5812; electron/overleaf.js:238 | missing | – | – |
| O12 | Opening a linked project syncs first ("Fetching latest changes from Overleaf…", editor locked), then compiles the merged state. | index.html:3911 | missing | – | – |
| O13 | Unreachable at opening: grey status "Overleaf: offline – working locally" and a toast; compile runs normally. Other errors show the error dialog. | index.html:5850 | missing | – | – |
| O14 | Without a token: click opens the token dialog and continues afterwards; at opening only the status text "Overleaf: no token saved – click the Overleaf button to set one up". | index.html:5815 | missing | – | – |
| O15 | During the sync the editor has a scrim (55 % panel colour) with spinner and text; typing, Enter, Tab, Backspace, Delete, paste, cut, drop, undo are blocked, copying and scrolling work. | index.html:5790, 5799, 81 | missing | – | – |
| O16 | While syncing: autosave waits, outside-change checks pause, new/rename/move/delete/import of files is refused with toast "Overleaf sync is running – please wait". | index.html:2510, 2683, 2989 | missing | – | – |
| O17 | All open files are re-read before the editor unlocks; caret, scroll position and tabs stay; files deleted by a colleague close; images reload. Changes from Overleaf are not marked as "changed by another program". | index.html:5773 | missing | – | – |
| O18 | Result toast: "Overleaf: N files updated from Overleaf, your changes uploaded" (parts as needed) or "Overleaf: everything is up to date" (not at opening); status "Synced with Overleaf". | index.html:5841 | missing | – | – |
| O19 | Compile starts after a sync that changed files. | index.html:5846 | missing | – | – |
| O20 | Waiting review suggestions are sent first; if that fails nothing is synced (else Git would upload them as normal edits): review dialog, at opening a toast. | index.html:5819, 5829 | missing | – | – |
| O21 | After a sync the review data are fetched again. | index.html:5854 | missing | – | – |
| O22 | Closing or switching the project during a sync: the result is not applied to the other project. | index.html:5831 | missing | – | – |

### Conflicts

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O23 | Conflicts are never resolved by themselves. Dialog "Your changes and Overleaf collide" lists each file with its reason: changed by you and on Overleaf / deleted on Overleaf, changed by you / deleted by you, changed on Overleaf (+ "binary file"). | index.html:5929 | missing | – | – |
| O24 | Per file: "Keep mine" / "Keep deleted", "Take Overleaf’s" / "Accept deletion"; text files also "Compare", "Edit myself", "Mark as resolved"; binary files "Keep both" (saves Overleaf's as `name.overleaf.ext`). | index.html:5937; electron/overleaf.js:303 | missing | – | – |
| O25 | Decided files show "✓ your version kept" etc.; counter "N files left to decide."; "Finish sync" is enabled only when all are decided and then uploads. | index.html:5941, 5954 | missing | – | – |
| O26 | "Compare": two columns "Your version" / "Overleaf’s version", differing lines red / green. | index.html:5967 | missing | – | – |
| O27 | "Edit myself" closes the dialog and opens the file with `<<<<<<< ======= >>>>>>>` marks; toast explains the next step. | index.html:5949 | missing | – | – |
| O28 | "Mark as resolved" and "Finish sync" are refused while conflict marks remain in a file. | electron/overleaf.js:247, 309 | missing | – | – |
| O29 | "Abort sync" returns exactly to the committed local state, toast "Sync aborted — your files are as before. Colleagues’ changes stay on Overleaf.", recompile. | index.html:5960; electron/overleaf.js:325 | missing | – | – |
| O30 | "Later" keeps the state; the button stays amber, compiling is blocked with "Overleaf: resolve conflicts first"; opening such a project shows the dialog again. | index.html:5959, 3223, 3917 | missing | – | – |

### Error and token dialogs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O31 | Error dialog "Overleaf sync did not work": plain message, "Your files in Cortex are unchanged and nothing was deleted.", foldable "Technical details", Close, "Try again", and for token problems "Enter new token…". | index.html:5857 | missing | – | – |
| O32 | Separate messages for: Git missing, no token, token rejected, project not found, offline, timeout, rejected, file too large (50 MB), folder exists, not linked, already running, unresolved, marks left, invalid link. | electron/overleaf.js:34, 52 | missing | – | – |
| O33 | Token dialog "Overleaf Git token": password field (`olp_…`), explanation, "Open Overleaf settings" (browser), Cancel, Save; Enter saves; invalid format shows an error in the dialog. | index.html:5876 | missing | – | – |
| O34 | Token rule: 10–200 characters of letters, digits, `_ . -`; stored only encrypted with Windows DPAPI in the app's data folder; written through a temporary file; refused when no encryption is available. | electron/overleaf.js:341 | missing | – | – |

### Download a project ("Get from Overleaf")

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O35 | Dialog "Sync a project with Overleaf": project link, folder name, location with "Choose…", buttons Back and "Download project"; Enter in the link field starts. | index.html:5894 | missing | – | – |
| O36 | Accepts the 24-digit id, `overleaf.com/project/…`, `/read/…` and the Git link; checked while typing with a red hint. Folder name is preset to "Overleaf-<last 6 of id>" until edited. | index.html:5910; electron/overleaf.js:64 | missing | – | – |
| O37 | Git missing: error dialog with the download address. No token: token dialog first, then it continues. | index.html:5896, 5918 | missing | – | – |
| O38 | Progress: button "Downloading…", "Connecting to Overleaf…"; then the import review opens the project (main file selection). | index.html:5919, 5923 | missing | – | – |
| O39 | Clones into `<folder>.cortex-clone-<pid>` and renames when complete (up to 12 retries, waiting at most 1.5 s each, because of virus scanners); a failed clone leaves nothing behind; a non-empty target is refused untouched. | electron/overleaf.js:209, 73 | missing | – | – |

### Closing with unsynced changes

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O40 | Closing a linked project (tab or window) with unsaved, uncommitted, unpushed or conflicting state: files are saved and waiting suggestions sent first, then the dialog "Close “X”?" appears if something is left. | index.html:4816, 4820 | missing | – | – |
| O41 | Buttons: Cancel, "Close without syncing", "Sync & close" (closes only if everything was uploaded) or "Resolve now" with conflicts. | index.html:4837 | missing | – | – |

### Settings → Overleaf

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O42 | Token row: "✓ Token saved (encrypted)" / "No token saved", "Enter token…" / "Replace token…", "Remove". | index.html:5976, 4236 | missing | – | – |
| O43 | Checkbox "Show Overleaf comments and changes in the editor" is applied with Save only. | index.html:5989 | missing | – | – |
| O44 | Account row: "Checking…", "✓ Signed in to Overleaf as <mail>", "Not signed in", or unknown when offline; "Sign in…" / "Sign in again…", "Sign out". The help text there still claims that Cortex switches Track changes on for the account; the code no longer does (correct it). | index.html:5991, 4240 | missing | – | – |

### Git details (safety)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O45 | Git is found in PATH, else in `Program Files\Git\cmd` or the per-user install; runs hidden, without prompts, English messages, long paths, unquoted UTF-8 names. | electron/overleaf.js:91, 113 | missing | – | – |
| O46 | The token reaches git only through environment configuration (`GIT_CONFIG_*`, http.extraHeader), never argv, disk or remote URL; it is replaced by ••• in messages and logs. | electron/overleaf.js:118 | missing | – | – |
| O47 | Time limits: 180 s for network commands, 60 s for local ones; the process tree is killed then. | electron/overleaf.js:28, 104 | missing | – | – |
| O48 | `.git/info/exclude` gets `build/`, `.cortex.json`, `.cortex-*`, `.galley.json`; `.gitignore` stays untouched. The Rust app must add its own build folder and metadata files as well and keep the old entries. | electron/overleaf.js:26, 157 | missing | – | – |
| O49 | `core.autocrlf=false` so files stay byte-identical; author name / mail only set when missing. | electron/overleaf.js:163 | missing | – | – |
| O50 | Commit messages "Cortex: changes from <user>" and "Cortex: merge changes from Overleaf". | electron/overleaf.js:182, 266 | missing | – | – |
| O51 | Before each sync a backup ref `refs/cortex/backup/<time>` is set; the newest 30 are kept. | electron/overleaf.js:170 | missing | – | – |
| O52 | Nothing local to upload: fast-forward without a merge commit. | electron/overleaf.js:261 | missing | – | – |
| O53 | Push rejected (colleague was faster): fetch, merge and push again, up to 2 more times. | electron/overleaf.js:284 | missing | – | – |
| O54 | One sync per folder at a time (path case-insensitive), a second is refused. | electron/overleaf.js:202 | missing | – | – |
| O55 | Remote branch: remote HEAD, else master, else main. | electron/overleaf.js:147 | missing | – | – |
| O56 | `.git/cortex-sync.json` keeps projectId, lastSync, lastError; shared with the old app when both open the same project (format must stay compatible). | electron/overleaf.js:168 | missing | – | – |
| O57 | Log file `overleaf.log` (rotated at 1 MB) with commands and exit codes, no content. | electron/main.js:499 | missing | – | – |

### Tests to port

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O58 | Reference parsing and classification of git messages. | tests/overleaf.test.js:38, 47 | missing | – | – |
| O59 | Clone: files, excludes, no token on disk, no temp folder; non-empty refused; empty folder allowed; no token. | tests/overleaf.test.js:56, 68, 76, 83 | missing | – | – |
| O60 | Sync: no-op; edits reach the remote without build files; merge of different files and different lines; push race; offline without token leak; unknown project; second sync refused. | tests/overleaf.test.js:89, 95, 110, 121, 208, 217, 229, 235 | missing | – | – |
| O61 | Conflicts: abort, backup ref, mine, theirs, manual with marks, binary both, deleted by colleague. | tests/overleaf.test.js:140, 150, 157, 167, 175, 185, 197 | missing | – | – |
| O62 | Status of plain folder and counts; token store encrypted, rejects junk, refuses without encryption. | tests/overleaf.test.js:241, 247, 254 | missing | – | – |
