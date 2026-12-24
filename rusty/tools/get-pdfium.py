"""Fetches the pinned PDFium library (BSD-3-Clause/Apache-2.0) from the pypdfium2 wheel on PyPI into a folder.

Usage: python get-pdfium.py <target-dir> [win|linux]
"""
import hashlib, io, json, sys, urllib.request, zipfile, pathlib

VERSION = "5.16.0"
FILES = {"win": ("win_amd64", "pdfium.dll"), "linux": ("manylinux_2_17_x86_64", "libpdfium.so")}


def main() -> None:
    target = pathlib.Path(sys.argv[1])
    plat = sys.argv[2] if len(sys.argv) > 2 else ("win" if sys.platform == "win32" else "linux")
    tag, lib = FILES[plat]
    meta = json.load(urllib.request.urlopen(f"https://pypi.org/pypi/pypdfium2/{VERSION}/json"))
    entry = next(u for u in meta["urls"] if tag in u["filename"])
    data = urllib.request.urlopen(entry["url"]).read()
    if hashlib.sha256(data).hexdigest() != entry["digests"]["sha256"]:
        sys.exit("checksum mismatch")
    target.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        (target / lib).write_bytes(z.read(f"pypdfium2_raw/{lib}"))
        # licences of PDFium and of the libraries inside it, for the installer (not those of other platforms' builds)
        names = [n for n in z.namelist() if "/licenses/" in n and "CC-BY" not in n and not any(x in n for x in ("musl", "android", "v8_xfa"))]
        (target / "pdfium-licenses.txt").write_text("\n\n".join(f"==== {n.split('/licenses/')[1]} ====\n{z.read(n).decode('utf-8', 'replace')}" for n in names), "utf-8")
    print(target / lib)


main()
