"""Builds PARITY.md from parity/*.md and counts the states. `--check` fails if a row has no valid status."""
import pathlib, re, sys

root = pathlib.Path(__file__).resolve().parent.parent
STATES = ("done", "partly", "missing", "n/a")
total = dict.fromkeys(STATES, 0); body, table, bad = [], [], []
for f in sorted((root / "parity").glob("*.md")):
    text = f.read_text(encoding="utf-8").strip()
    count = dict.fromkeys(STATES, 0)
    for line in text.splitlines():
        cells = [c.strip() for c in re.split(r"(?<!\\)\|", line)[1:-1]]
        if len(cells) < 6 or not re.fullmatch(r"[A-Z]+\d+[a-z]?", cells[0]): continue
        state = next((s for s in STATES if cells[3].lower().startswith(s)), None)
        if state is None: bad.append(f"{f.name}: {cells[0]}: {cells[3]!r}")
        else: count[state] += 1; total[state] += 1
    title = re.search(r"^#+ (.*)", text, re.M)[1]
    table.append(f"| {title} | " + " | ".join(str(count[s]) for s in STATES) + f" | {sum(count.values())} |")
    body.append(re.sub(r"^#+ .*", lambda m: "## " + title, text, count=1, flags=re.M))
head = root / "parity" / "HEAD.txt"
out = [head.read_text(encoding="utf-8").strip() if head.exists() else "# Function inventory: Cortex 2.0.3 → rustyCortex", "",
       "| Area | done | partly | missing | n/a | rows |", "|---|---:|---:|---:|---:|---:|", *table,
       "| **All** | " + " | ".join(f"**{total[s]}**" for s in STATES) + f" | **{sum(total.values())}** |", "", "\n\n".join(body), ""]
(root / "PARITY.md").write_text("\n".join(out), encoding="utf-8")
print(total, *bad[:20], sep="\n")
if "--check" in sys.argv and bad: sys.exit(1)
