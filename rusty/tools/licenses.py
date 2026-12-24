"""Collects the licences of everything that is linked into an app into one text file.

Usage: python licenses.py <package> <target triple> <out.txt> [extra licence files…]
Fails if a dependency has a licence that is not on the list below (no (L)GPL/AGPL code in rustyCortex)."""
import collections, json, pathlib, re, subprocess, sys

ALLOWED = {"MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD", "BSL-1.0", "Unicode-3.0", "Unlicense", "OFL-1.1", "Ubuntu-font-1.0",
           "CC0-1.0", "MPL-2.0", "CDLA-Permissive-2.0", "Unicode-DFS-2016", "MIT-0"}


def ok(expr: str) -> bool:
    """SPDX: every AND part needs one allowed OR choice (no nested brackets occur in practice)."""
    expr = re.sub(r"\s+WITH\s+\S+", "", expr.replace("/", " OR "))
    if "(" in expr:
        expr = re.sub(r"\(([^()]*)\)", lambda m: "MIT" if ok(m[1]) else "BAD", expr)
    return all(any(c.strip() in ALLOWED for c in part.split(" OR ")) for part in expr.split(" AND "))


def main() -> None:
    pkg, triple, out, *extra = sys.argv[1:]
    run = lambda *a: subprocess.run(["cargo", *a], check=True, capture_output=True, text=True, encoding="utf-8").stdout
    used = {tuple(l.split()[:2]) for l in run("tree", "-p", pkg, "-e", "normal", "--target", triple, "--prefix", "none", "--format", "{p}").splitlines() if l.strip()}
    pkgs = [p for p in json.loads(run("metadata", "--format-version", "1", "--filter-platform", triple))["packages"] if p["source"] and (p["name"], "v" + p["version"]) in used]
    bad = [f"{p['name']} {p['version']}: {p['license']}" for p in pkgs if not ok(p["license"] or "none")]
    texts: dict[str, list[str]] = collections.OrderedDict(); without = []
    for p in sorted(pkgs, key=lambda p: p["name"]):
        d = pathlib.Path(p["manifest_path"]).parent; label = f"{p['name']} {p['version']} ({p['license']})"
        files = [f for f in sorted(d.iterdir()) if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|unlicense|notice|copyright)", f.name)]
        if not files: without.append(f"{label}  {', '.join(p['authors'])}  {p['repository'] or ''}".rstrip())
        for f in files: texts.setdefault(re.sub(r"\r\n?", "\n", f.read_text("utf-8", "replace")).strip(), []).append(label)
    L = ["Third-party software in this app", "=" * 32, "", f"{len(pkgs)} Rust packages. Each licence text is printed once, below the packages that use it."]
    if without: L += ["", "These packages name their licence but ship no licence file; the standard texts of MIT and Apache-2.0 are printed below:", *("  " + w for w in without)]
    for t, names in sorted(texts.items(), key=lambda x: -len(x[1])): L += ["", "-" * 100, *("  " + n for n in dict.fromkeys(names)), "-" * 100, "", t]
    for f in extra:
        p = pathlib.Path(f); L += ["", "=" * 100, p.name, "=" * 100, "", p.read_text("utf-8", "replace").strip()]
    pathlib.Path(out).write_text("\n".join(L) + "\n", "utf-8")
    print(f"{out}: {len(pkgs)} packages, {len(texts)} texts, {len(without)} without a file")
    if bad: sys.exit("licence not allowed:\n  " + "\n  ".join(bad))


main()
