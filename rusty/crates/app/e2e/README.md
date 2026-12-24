# End-to-end tests

`python3 tools/e2e.py [name …]` (from `rusty/`) builds nothing: it starts the real program once per script, with fresh copies
of the projects below and its own data folder, and plays the script. `--exe PATH` tests another build (for example the
installed one), `--slow N` stretches all time limits, `--shots DIR` says where the pictures go (default
`target/e2e-shots/<script>/`), `--keep` keeps the working folder. On Linux it starts `xvfb-run` when there is no display.
Output: one line `ok`, `FAIL` or `SKIP` per script; after `FAIL` follow the step, the state of the program and all visible texts.

The program enters test mode through `RUSTYCORTEX_TEST=<script>`. Input goes through the same events as real mouse and
keyboard input. In test mode Claude Code and Overleaf are never real: `fake-claude.sh` stands in for the program, a local bare
repository for Overleaf's Git service (`"overleaf"`).

## Script

| Key | Meaning |
|---|---|
| `projects`, `files` | folders from `projects/` and single files, copied to the working folder `$DIR` |
| `settings` | added to `settings.json` |
| `needs`, `os` | skipped when a program is missing or the system is another one (`windows`, `linux`) |
| `runs`, `exit` | several starts with the same data; `steps1`, `steps2` … instead of `steps`; expected exit codes |
| `overleaf` | `{"project", "later": {file: text or [from, to]}, "token"}`: linked to a local stand-in, with later changes of a colleague; `slow`: a push takes that many seconds |
| `after` | checked when the program has ended: `{"path" or "remote", "has", "not"}`; `{"synced": project}`: same commit on both sides, no lock, no open merge |

## Steps

| Step | |
|---|---|
| `open`, `open_file`, `goto` | project folder; file in it; `{file, line, col}` (from 1) |
| `type`, `key` (`count`), `hold`, `release` | text; `Ctrl+Shift+Tab`; modifiers that stay down |
| `click`, `move` (`button`, `count`, `mods`), `drag` | target: a name such as `row:main.tex`, `text:Visible text`, or `[x, y]`, clicked once it has stayed in place for three frames; `drag: {from, to, hold_shot}` |
| `wheel`, `drop_file` | lines; a file from another program |
| `wait` (ms), `wait_idle`, `wait_compiled`, `wait_closed` | |
| `wait_for`, `assert` | JSON pointers into the state; values may be `{"has"}`, `{"not"}`, `{"starts"}` |
| `text`, `no_text`, `clipboard` | something that is (not) visible; content of the clipboard |
| `file`, `exists`, `missing`, `write`, `replace` | files in the working folder |
| `shot` | picture |
| `gaps` | `true`: a frame without events after each batch. The state `/stale` then lists the pictures that were out of date after typing (`quiet.json`) |
| `act`, `close` | commands without a click, see `Proj::command`; closes like the installer does |
| `hold_saves` | nothing is saved any more, for the recovery after `panic` |

Every step may have a `timeout` in seconds (default 20) and a `note`. The names of all targets are the `g.name(…)` calls in `src/`.
