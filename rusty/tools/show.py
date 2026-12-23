"""Prints images as base64 lines (`@@SHOT <name> <data>`) into the workflow log, so that a run can be checked from the log
alone (the artifact download is not reachable from every machine). Usage: python show.py [--width N] files…
Read them back with: python show.py --extract <log> <dir>"""
import base64, io, pathlib, re, sys


def main() -> None:
    a = sys.argv[1:]
    if a and a[0] == "--extract":
        out = pathlib.Path(a[2]); out.mkdir(parents=True, exist_ok=True)
        parts: dict[str, list[str]] = {}
        for m in re.finditer(r"@@SHOT (\S+) (\S+)", pathlib.Path(a[1]).read_text(errors="replace")):
            parts.setdefault(m[1], []).append(m[2])
        for name, p in parts.items():
            (out / name).write_bytes(base64.b64decode("".join(p))); print(out / name)
        return
    from PIL import Image
    width = 1280
    if a and a[0] == "--width": width = int(a[1]); a = a[2:]
    for f in a:
        im = Image.open(f).convert("RGB")
        if im.width > width: im = im.resize((width, im.height * width // im.width), Image.LANCZOS)
        b = io.BytesIO(); im.save(b, "WEBP", quality=70)
        d = base64.b64encode(b.getvalue()).decode()
        for i in range(0, len(d), 4000): print(f"@@SHOT {pathlib.Path(f).stem}.webp {d[i:i + 4000]}")


main()
