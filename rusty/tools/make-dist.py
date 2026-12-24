"""Builds dist/rustyCortex-Setup-<version>.exe and dist/rustyCortex-<version>-portable.zip (+ .sha256) from a built exe.

Usage: python make-dist.py --exe target/release/rustycortex.exe --pdfium <folder with pdfium.dll> [--out dist] [--target x86_64-pc-windows-msvc] [--package rustycortex]
Needs makensis (NSIS 3). Files in crates/app/resources (if any) are shipped next to the exe."""
import argparse, hashlib, os, pathlib, re, shutil, subprocess, sys, zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
README = """rustyCortex {v} (portable)

Unpack this folder anywhere and start rustycortex.exe. pdfium.dll has to stay next to it.
Settings, dictionary, templates and build files are kept in the folder RustyCortex in your user folder, not here.
rustyCortex is a separate app: it does not change an installed Cortex. TeX Live or MiKTeX is needed to compile.
"""


def makensis() -> str:
    for c in (shutil.which("makensis"), r"C:\Program Files (x86)\NSIS\makensis.exe", r"C:\Program Files\NSIS\makensis.exe"):
        if c and pathlib.Path(c).exists(): return str(c)
    sys.exit("makensis not found (install NSIS 3)")


def main() -> None:
    a = argparse.ArgumentParser(); a.add_argument("--exe", required=True); a.add_argument("--pdfium", required=True); a.add_argument("--out", default="dist")
    a.add_argument("--target", default="x86_64-pc-windows-msvc"); a.add_argument("--package", default="rustycortex"); o = a.parse_args()
    version = re.search(r'\[workspace\.package\]\s*version = "([^"]+)"', (ROOT / "Cargo.toml").read_text("utf-8"))[1]
    out = pathlib.Path(o.out).resolve(); stage = out / "rustyCortex"; shutil.rmtree(stage, ignore_errors=True); stage.mkdir(parents=True)
    shutil.copy2(o.exe, stage / "rustycortex.exe"); shutil.copy2(pathlib.Path(o.pdfium) / "pdfium.dll", stage / "pdfium.dll")
    res = ROOT / "crates/app/resources"
    if res.exists(): shutil.copytree(res, stage, dirs_exist_ok=True)
    fonts = sorted((ROOT / "crates/ui/assets/fonts").glob("LICENSE*"))
    dicts = [f for f in sorted((ROOT / "crates/lang").rglob("*")) if f.is_file() and re.match(r"(?i)(license|readme|copying)", f.name)]
    subprocess.run([sys.executable, str(ROOT / "tools/licenses.py"), o.package, o.target, str(stage / "LICENSES.txt"), str(pathlib.Path(o.pdfium) / "pdfium-licenses.txt"), *map(str, fonts + dicts)], check=True, cwd=ROOT)

    # one NSIS line per file, so that uninstalling never deletes anything else
    files = sorted(p.relative_to(stage) for p in stage.rglob("*") if p.is_file()); dirs = sorted({f.parent for f in files}, key=lambda d: -len(d.parts))
    win = lambda p: str(p).replace("/", "\\"); q = lambda p: win(p).replace("$", "$$")
    L = ["!macro InstallFiles"]
    for d in sorted(dirs, key=lambda d: len(d.parts)):
        L.append(f'  SetOutPath "$INSTDIR{"" if str(d) == "." else chr(92) + q(d)}"')
        L += [f'  File "{(win if os.name == "nt" else str)(stage / f)}"' for f in files if f.parent == d]
    L += ["!macroend", "!macro DeleteFiles", '  SetOutPath "$TEMP"', *(f'  Delete "$INSTDIR\\{q(f)}"' for f in files), *(f'  RMDir "$INSTDIR\\{q(d)}"' for d in dirs if str(d) != "."), "!macroend"]
    nsh = out / "files.nsh"; nsh.write_text("\n".join(L) + "\n", "utf-8-sig")
    setup = out / f"rustyCortex-Setup-{version}.exe"; defs = {"VERSION": version, "OUT": setup, "FILES": nsh}
    subprocess.run([makensis(), "-V2", "-WX", "-INPUTCHARSET", "UTF8", *(f"-D{k}={v}" for k, v in defs.items()), "rustycortex.nsi"], check=True, cwd=ROOT / "installer")

    portable = out / f"rustyCortex-{version}-portable.zip"
    with zipfile.ZipFile(portable, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for f in files: z.write(stage / f, f"rustyCortex/{f.as_posix()}")
        z.writestr("rustyCortex/README.txt", README.format(v=version).replace("\n", "\r\n"))
    for f in (setup, portable):
        (out / (f.name + ".sha256")).write_text(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}\n", "ascii"); print(f"{f}  {f.stat().st_size / 1e6:.1f} MB")


main()
