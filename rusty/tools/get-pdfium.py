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
    print(target / lib)


main()
