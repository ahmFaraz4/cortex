"""Makes installer/rustycortex.ico and .png from the logo of Cortex (../build/icon-*.svg, only read), recoloured in rust
tones so that the two apps can be told apart in the taskbar. Development only: pip install cairosvg pillow; python make-icon.py"""
import io, pathlib, struct
import cairosvg

ROOT = pathlib.Path(__file__).resolve().parents[1]
COLOURS = {"#3587cf": "#d9622b", "#35b5bb": "#f0a35e", "#5aa9e6": "#ff9a5c", "#3b8ed6": "#c9481c", "#2b3b4b": "#3b2f2b", "#1d2a37": "#231a17"}
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]


def png(size: int) -> bytes:
    level = "small" if size <= 20 else "medium" if size <= 48 else "full"
    svg = (ROOT.parent / "build" / f"icon-{level}.svg").read_text()
    for a, b in COLOURS.items(): svg = svg.replace(a, b)
    return cairosvg.svg2png(svg.encode(), output_width=size, output_height=size)


def main() -> None:
    pngs = [(s, png(s)) for s in SIZES]
    head = struct.pack("<HHH", 0, 1, len(pngs)); off = 6 + 16 * len(pngs); entries = b""
    for s, d in pngs:
        entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(d), off); off += len(d)
    out = ROOT / "installer"
    (out / "rustycortex.ico").write_bytes(head + entries + b"".join(d for _, d in pngs))
    (out / "rustycortex.png").write_bytes(pngs[-1][1])


main()
