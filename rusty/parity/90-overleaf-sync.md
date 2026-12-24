## Overleaf synchronisation (Git bridge)

**How it was checked:** the tests named below ran on Linux and on the Windows runner (run 51649310498; `special_cases` and `comment_needs_sync` were added later and ran only on Linux so far). "Read only" = the code was compared with the old one, nothing ran. Everything ran against local stand-ins, never the real Overleaf.

Overleaf projects are Git clones of `https://git.overleaf.com/<id>`; the real service is never used for testing (local bare repository, `tests/overleaf.test.js`).


### Toolbar button and state

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O01 | The Overleaf group (button + ▾) is only visible for projects with the Git remote `overleaf`; it appears by itself after the first status check. | index.html:5735, 750 | done | review-ui/src/bar.rs `group`, app/src/topbar.rs | app/e2e/overleaf.json; `crates/review-ui/src/tests.rs`: panel_and_toolbar |
| O02 | Main button: sync icon, "Overleaf", status line under it; the status line is hidden below 1100 px window width, the whole text below 900 px (icon only). | index.html:59, 66 | done | review-ui/src/bar.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar, light_and_narrow (1050 and 850 px); pictures compared with the old app |
| O03 | States: green "Up to date · <age>"; accent "N changes to upload" with number badge; amber "Last sync failed — retry" with "!"; amber "Conflicts to resolve" with "!". | index.html:5728 | done | review-ui/src/bar.rs | `crates/review-ui/src/tests.rs`: windows, panel_and_toolbar; pictures compared with the old app. "Last sync failed" was read only. |
| O04 | Age text: just now (< 45 s), N min ago, N h ago, then the date; "never". | index.html:5727 | done | review-ui/src/date.rs | review-ui `date::tests` |
| O05 | While syncing: "Syncing…", icon spins, button disabled. | index.html:5745, 5822 | partly | review-ui/src/bar.rs | Disabled state and text: picture overleaf-syncing. The turning icon was read only. |
| O06 | Status is offline (git status + commits ahead of the last known remote) and is refreshed when a project opens, after a sync and every 20 s while the window has focus — not after each save, so the count can lag up to 20 s. | electron/overleaf.js:227; index.html:5735, 6585 | partly | review-ui/src/engine.rs, review-ui/src/flows.rs `status` | Opening and after a sync: `crates/review-ui/src/tests.rs`: sync. The 20 s interval was read only. |
| O07 | Tooltip: "Sync now: download your colleagues’ changes from Overleaf and upload yours", or with conflicts "Some files collide with your colleagues’ changes — click to resolve". | index.html:5746 | partly | review-ui/src/bar.rs | Read only. |
| O08 | ▾ opens an info card (right aligned, 6 px below): project name and id, status, last sync (date and time), not uploaded files / change sets, last error code and age, folder. | index.html:5750 | done | review-ui/src/bar.rs info card | `crates/review-ui/src/tests.rs`: panel_and_toolbar; pictures compared with the old app. The line for the last error was read only. |
| O09 | Info card: switch "Show Overleaf comments and changes", text on the current mode (Edit / Review), buttons "Sync now" or "Resolve conflicts", "Open in Overleaf", "Show folder". | index.html:5763 | done | review-ui/src/bar.rs | `crates/review-ui/src/tests.rs`: panel_and_toolbar (switch, Show folder); the other buttons were read only. |
| O10 | Info card closes on a second click on ▾ or a click elsewhere, and updates while open. | index.html:5752, 5770 | partly | review-ui/src/bar.rs | Closing after a button: `crates/review-ui/src/tests.rs`: panel_and_toolbar; the rest was read only. |

### Sync run

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O11 | Click on Overleaf: save all files → commit local changes → fetch → merge → push. Never force push, reset or rebase. | index.html:5812; electron/overleaf.js:238 | done | overleaf/src/git.rs `sync`, review-ui/src/flows.rs `sync` | `crates/review-ui/src/tests.rs`: sync, app/e2e/overleaf.json |
| O12 | Opening a linked project syncs first ("Fetching latest changes from Overleaf…", editor locked), then compiles the merged state. | index.html:3911 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sync, app/e2e/overleaf.json |
| O13 | Unreachable at opening: grey status "Overleaf: offline – working locally" and a toast; compile runs normally. Other errors show the error dialog. | index.html:5850 | partly | review-ui/src/flows.rs | The error dialog at opening: `crates/review-ui/src/tests.rs`: offline; the offline message itself was read only (git side: `crates/overleaf/tests/git.rs`: offline). |
| O14 | Without a token: click opens the token dialog and continues afterwards; at opening only the status text "Overleaf: no token saved – click the Overleaf button to set one up". | index.html:5815 | done | review-ui/src/flows.rs, review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows (click, dialog, goes on). Status text at opening read only. |
| O15 | During the sync the editor has a scrim (55 % panel colour) with spinner and text; typing, Enter, Tab, Backspace, Delete, paste, cut, drop, undo are blocked, copying and scrolling work. | index.html:5790, 5799, 81 | partly | review-ui/src/bar.rs `scrim`, app/src/panes.rs | Picture overleaf-syncing; that every single input is blocked was read only (editor read-only mode has its own tests). |
| O16 | While syncing: autosave waits, outside-change checks pause, new/rename/move/delete/import of files is refused with toast "Overleaf sync is running – please wait". | index.html:2510, 2683, 2989 | partly | app/src/proj.rs, app/src/ol.rs | Read only. |
| O17 | All open files are re-read before the editor unlocks; caret, scroll position and tabs stay; files deleted by a colleague close; images reload. Changes from Overleaf are not marked as "changed by another program". | index.html:5773 | done | review-ui/src/flows.rs `take_over` | `crates/review-ui/src/tests.rs`: sync, conflicts; closing of deleted files was read only. |
| O18 | Result toast: "Overleaf: N files updated from Overleaf, your changes uploaded" (parts as needed) or "Overleaf: everything is up to date" (not at opening); status "Synced with Overleaf". | index.html:5841 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sync |
| O19 | Compile starts after a sync that changed files. | index.html:5846 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sync, app/e2e/overleaf.json |
| O20 | Waiting review suggestions are sent first; if that fails nothing is synced (else Git would upload them as normal edits): review dialog, at opening a toast. | index.html:5819, 5829 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sign_in, light_and_narrow; at opening read only. |
| O21 | After a sync the review data are fetched again. | index.html:5854 | done | review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: sync |
| O22 | Closing or switching the project during a sync: the result is not applied to the other project. | index.html:5831 | done | review-ui/src/flow.rs | Every project has its own engine, results cannot reach another one (read only). |

### Conflicts

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O23 | Conflicts are never resolved by themselves. Dialog "Your changes and Overleaf collide" lists each file with its reason: changed by you and on Overleaf / deleted on Overleaf, changed by you / deleted by you, changed on Overleaf (+ "binary file"). | index.html:5929 | done | overleaf/src/git.rs, review-ui/src/dialogs.rs | `crates/overleaf/tests/git.rs`: keep_mine, deleted_on_one_side, both_versions_of_a_picture; `crates/review-ui/src/tests.rs`: windows; pictures compared with the old app |
| O24 | Per file: "Keep mine" / "Keep deleted", "Take Overleaf’s" / "Accept deletion"; text files also "Compare", "Edit myself", "Mark as resolved"; binary files "Keep both" (saves Overleaf's as `name.overleaf.ext`). | index.html:5937; electron/overleaf.js:303 | done | overleaf/src/git.rs `resolve`, review-ui/src/dialogs.rs | `crates/overleaf/tests/git.rs`: keep_mine, take_theirs, merged_by_hand, both_versions_of_a_picture, deleted_on_one_side; `crates/review-ui/src/tests.rs`: windows |
| O25 | Decided files show "✓ your version kept" etc.; counter "N files left to decide."; "Finish sync" is enabled only when all are decided and then uploads. | index.html:5941, 5954 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows |
| O26 | "Compare": two columns "Your version" / "Overleaf’s version", differing lines red / green. | index.html:5967 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows; pictures compared with the old app |
| O27 | "Edit myself" closes the dialog and opens the file with `<<<<<<< ======= >>>>>>>` marks; toast explains the next step. | index.html:5949 | partly | review-ui/src/dialogs.rs, review-ui/src/engine.rs | Read only. |
| O28 | "Mark as resolved" and "Finish sync" are refused while conflict marks remain in a file. | electron/overleaf.js:247, 309 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: merged_by_hand |
| O29 | "Abort sync" returns exactly to the committed local state, toast "Sync aborted — your files are as before. Colleagues’ changes stay on Overleaf.", recompile. | index.html:5960; electron/overleaf.js:325 | done | overleaf/src/git.rs `abort`, review-ui/src/flows.rs | `crates/overleaf/tests/git.rs`: abort_gives_my_state_back; `crates/review-ui/src/tests.rs`: conflicts |
| O30 | "Later" keeps the state; the button stays amber, compiling is blocked with "Overleaf: resolve conflicts first"; opening such a project shows the dialog again. | index.html:5959, 3223, 3917 | done | review-ui/src/engine.rs, review-ui/src/flows.rs | `crates/review-ui/src/tests.rs`: windows, conflicts; opening such a project again was read only. |

### Error and token dialogs

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O31 | Error dialog "Overleaf sync did not work": plain message, "Your files in Cortex are unchanged and nothing was deleted.", foldable "Technical details", Close, "Try again", and for token problems "Enter new token…". | index.html:5857 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows; pictures compared with the old app |
| O32 | Separate messages for: Git missing, no token, token rejected, project not found, offline, timeout, rejected, file too large (50 MB), folder exists, not linked, already running, unresolved, marks left, invalid link. | electron/overleaf.js:34, 52 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: messages_of_git, no_token, unknown_project, offline, one_sync_at_a_time, clone_refuses_a_folder_with_files |
| O33 | Token dialog "Overleaf Git token": password field (`olp_…`), explanation, "Open Overleaf settings" (browser), Cancel, Save; Enter saves; invalid format shows an error in the dialog. | index.html:5876 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: windows, clone_dialog; the error for a bad format was read only. |
| O34 | Token rule: 10–200 characters of letters, digits, `_ . -`; stored only encrypted with Windows DPAPI in the app's data folder; written through a temporary file; refused when no encryption is available. | electron/overleaf.js:341 | done | overleaf/src/store.rs (`~/RustyCortex/.state`) | `store::tests` (rules, encryption; Windows DPAPI: run 51649310498) |

### Download a project ("Get from Overleaf")

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O35 | Dialog "Sync a project with Overleaf": project link, folder name, location with "Choose…", buttons Back and "Download project"; Enter in the link field starts. | index.html:5894 | done | review-ui/src/dialogs.rs `CloneDlg` | `crates/review-ui/src/tests.rs`: clone_dialog; app/e2e/clone.json; "Choose…" read only. |
| O36 | Accepts the 24-digit id, `overleaf.com/project/…`, `/read/…` and the Git link; checked while typing with a red hint. Folder name is preset to "Overleaf-<last 6 of id>" until edited. | index.html:5910; electron/overleaf.js:64 | done | overleaf/src/git.rs `parse_ref`, review-ui/src/dialogs.rs | `crates/overleaf/tests/git.rs`: project_links; `crates/review-ui/src/tests.rs`: clone_dialog |
| O37 | Git missing: error dialog with the download address. No token: token dialog first, then it continues. | index.html:5896, 5918 | partly | review-ui/src/dialogs.rs | No token: `crates/review-ui/src/tests.rs`: clone_dialog. Git missing: read only. |
| O38 | Progress: button "Downloading…", "Connecting to Overleaf…"; then the import review opens the project (main file selection). | index.html:5919, 5923 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: clone_dialog; app/e2e/clone.json (up to the opened project) |
| O39 | Clones into `<folder>.cortex-clone-<pid>` and renames when complete (up to 12 retries, waiting at most 1.5 s each, because of virus scanners); a failed clone leaves nothing behind; a non-empty target is refused untouched. | electron/overleaf.js:209, 73 | done | overleaf/src/git.rs `clone_project` | `crates/overleaf/tests/git.rs`: clone_sets_everything_up, clone_refuses_a_folder_with_files, unknown_project; repeated renaming read only. |

### Closing with unsynced changes

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O40 | Closing a linked project (tab or window) with unsaved, uncommitted, unpushed or conflicting state: files are saved and waiting suggestions sent first, then the dialog "Close “X”?" appears if something is left. | index.html:4816, 4820 | done | review-ui/src/flows.rs `close`, app/src/ol.rs | `crates/review-ui/src/tests.rs`: close, app/e2e/overleaf.json (tab). The window is asked only by the ✕ button; see 95. |
| O41 | Buttons: Cancel, "Close without syncing", "Sync & close" (closes only if everything was uploaded) or "Resolve now" with conflicts. | index.html:4837 | done | review-ui/src/dialogs.rs | `crates/review-ui/src/tests.rs`: close, windows; app/e2e/overleaf.json. "Resolve now" read only. |

### Settings → Overleaf

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O42 | Token row: "✓ Token saved (encrypted)" / "No token saved", "Enter token…" / "Replace token…", "Remove". | index.html:5976, 4236 | done | dialogs/src/settings.rs | app/e2e/clone.json (enter, saved, remove) |
| O43 | Checkbox "Show Overleaf comments and changes in the editor" is applied with Save only. | index.html:5989 | partly | dialogs/src/settings.rs | Read only. |
| O44 | Account row: "Checking…", "✓ Signed in to Overleaf as <mail>", "Not signed in", or unknown when offline; "Sign in…" / "Sign in again…", "Sign out". The help text there still claims that Cortex switches Track changes on for the account; the code no longer does (correct it). | index.html:5991, 4240 | partly | dialogs/src/settings.rs, review-ui/src/services.rs | app/e2e/clone.json: "Not signed in", failed sign-in. Signed in, signing out and offline were read only. The wrong help text about Track changes is corrected (deliberate difference). |

### Git details (safety)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O45 | Git is found in PATH, else in `Program Files\Git\cmd` or the per-user install; runs hidden, without prompts, English messages, long paths, unquoted UTF-8 names. | electron/overleaf.js:91, 113 | partly | overleaf/src/git.rs | PATH: all tests; other folders, hidden window and English messages were read only. |
| O46 | The token reaches git only through environment configuration (`GIT_CONFIG_*`, http.extraHeader), never argv, disk or remote URL; it is replaced by ••• in messages and logs. | electron/overleaf.js:118 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: clone_sets_everything_up, offline (no token on disk, in messages or log) |
| O47 | Time limits: 180 s for network commands, 60 s for local ones; the process tree is killed then. | electron/overleaf.js:28, 104 | partly | overleaf/src/git.rs | Read only. |
| O48 | `.git/info/exclude` gets `build/`, `.cortex.json`, `.cortex-*`, `.galley.json`; `.gitignore` stays untouched. The Rust app must add its own build folder and metadata files as well and keep the old entries. | electron/overleaf.js:26, 157 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: clone_sets_everything_up, edits_reach_overleaf_but_build_files_never |
| O49 | `core.autocrlf=false` so files stay byte-identical; author name / mail only set when missing. | electron/overleaf.js:163 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: clone_sets_everything_up, only_downloading_makes_no_merge_commit |
| O50 | Commit messages "Cortex: changes from <user>" and "Cortex: merge changes from Overleaf". | electron/overleaf.js:182, 266 | done | overleaf/src/git.rs | Texts are the same as in Cortex ("Cortex: …"); read only. |
| O51 | Before each sync a backup ref `refs/cortex/backup/<time>` is set; the newest 30 are kept. | electron/overleaf.js:170 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: backup_refs_hold_my_state_and_are_limited |
| O52 | Nothing local to upload: fast-forward without a merge commit. | electron/overleaf.js:261 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: only_downloading_makes_no_merge_commit |
| O53 | Push rejected (colleague was faster): fetch, merge and push again, up to 2 more times. | electron/overleaf.js:284 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: a_colleague_is_faster |
| O54 | One sync per folder at a time (path case-insensitive), a second is refused. | electron/overleaf.js:202 | done | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: one_sync_at_a_time |
| O55 | Remote branch: remote HEAD, else master, else main. | electron/overleaf.js:147 | partly | overleaf/src/git.rs | Remote HEAD / master in every test; "main" was read only. |
| O56 | `.git/cortex-sync.json` keeps projectId, lastSync, lastError; shared with the old app when both open the same project (format must stay compatible). | electron/overleaf.js:168 | partly | overleaf/src/git.rs | `crates/overleaf/tests/git.rs`: clone_sets_everything_up. Not tried with a project of the old app side by side. |
| O57 | Log file `overleaf.log` (rotated at 1 MB) with commands and exit codes, no content. | electron/main.js:499 | partly | overleaf/src/lib.rs `log` (`~/RustyCortex/.state/overleaf.log`) | No content in the log: `crates/review-ui/src/tests.rs`: review_mode; rotation read only. |

### Tests to port

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| O58 | Reference parsing and classification of git messages. | tests/overleaf.test.js:38, 47 | done | overleaf/tests/git.rs | project_links, messages_of_git |
| O59 | Clone: files, excludes, no token on disk, no temp folder; non-empty refused; empty folder allowed; no token. | tests/overleaf.test.js:56, 68, 76, 83 | done | overleaf/tests/git.rs | clone_sets_everything_up, clone_refuses_a_folder_with_files, clone_into_an_empty_folder, no_token |
| O60 | Sync: no-op; edits reach the remote without build files; merge of different files and different lines; push race; offline without token leak; unknown project; second sync refused. | tests/overleaf.test.js:89, 95, 110, 121, 208, 217, 229, 235 | done | overleaf/tests/git.rs | nothing_to_do, edits_reach_overleaf_but_build_files_never, different_files_and_lines_are_merged, a_colleague_is_faster, offline, unknown_project, one_sync_at_a_time; new: late_changes_are_not_overwritten |
| O61 | Conflicts: abort, backup ref, mine, theirs, manual with marks, binary both, deleted by colleague. | tests/overleaf.test.js:140, 150, 157, 167, 175, 185, 197 | done | overleaf/tests/git.rs | abort_gives_my_state_back, backup_refs_hold_my_state_and_are_limited, keep_mine, take_theirs, merged_by_hand, both_versions_of_a_picture, deleted_on_one_side |
| O62 | Status of plain folder and counts; token store encrypted, rejects junk, refuses without encryption. | tests/overleaf.test.js:241, 247, 254 | done | overleaf/tests/git.rs, overleaf/src/store.rs | plain_folder, status_counts, store::tests |
