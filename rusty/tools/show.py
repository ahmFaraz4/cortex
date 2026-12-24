"""Prints images as base64 lines (`@@SHOT <name> <data>`) into the workflow log, so that a run can be checked from the log
alone (the artifact download is not reachable from every machine). Usage: python show.py [--width N] files…
Other files than pictures are printed compressed (`@@FILE`).
Read them back with: python show.py --extract <log> <dir>"""
import base64, gzip, io, pathlib, re, sys


def main() -> None:
    a = sys.argv[1:]
    if a and a[0] == "--extract":
        out = pathlib.Path(a[2]); out.mkdir(parents=True, exist_ok=True)
        parts: dict[tuple[str, str], list[str]] = {}
        for m in re.finditer(r"@@(SHOT|FILE) (\S+) (\S+)", pathlib.Path(a[1]).read_text(errors="replace")):
            parts.setdefault((m[1], pathlib.PurePath(m[2]).name), []).append(m[3])
        for (kind, name), p in parts.items():
            d = base64.b64decode("".join(p)); (out / name).write_bytes(gzip.decompress(d) if kind == "FILE" else d); print(out / name)
        return
    from PIL import Image
    width = 1280
    if a and a[0] == "--width": width = int(a[1]); a = a[2:]
    for f in a:
        q = pathlib.Path(f); name = re.sub(r"\s+", "_", q.stem if q.parent.name in ("out", "") else f"{q.parent.name}-{q.stem}")     # shots of the scripts lie in a folder each
        if pathlib.Path(f).suffix.lower() not in (".png", ".bmp", ".jpg", ".webp"):
            d = base64.b64encode(gzip.compress(pathlib.Path(f).read_bytes())).decode()
            for i in range(0, len(d), 4000): print(f"@@FILE {pathlib.Path(f).name} {d[i:i + 4000]}")
            continue
        im = Image.open(f).convert("RGB")
        if im.width > width: im = im.resize((width, im.height * width // im.width), Image.LANCZOS)
        b = io.BytesIO(); im.save(b, "WEBP", quality=70)
        d = base64.b64encode(b.getvalue()).decode()
        for i in range(0, len(d), 4000): print(f"@@SHOT {name}.webp {d[i:i + 4000]}")


main()
