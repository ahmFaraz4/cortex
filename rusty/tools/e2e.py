#!/usr/bin/env python3
"""Runs the end-to-end scripts in crates/app/e2e/*.json against the real app.

  python3 tools/e2e.py [--exe PATH] [--shots DIR] [--size WxH] [--slow N] [--keep] [name ...]

Every script gets fresh copies of its projects and its own data folder. On Linux without a display it starts xvfb-run itself.
Exit code 0 when all pass."""
import argparse, json, os, pathlib, shutil, subprocess, sys, tempfile, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
E2E = ROOT / 'crates' / 'app' / 'e2e'

ID = '0123456789abcdef01234567'
def git(d, *a): return subprocess.run(['git', '-c', 'user.name=Anna Test', '-c', 'user.email=anna@example.com', '-c', 'core.autocrlf=false', *a], cwd=d, check=True, capture_output=True).stdout.decode('utf-8', 'replace')
def overleaf(tmp, o, env):
    """A local stand-in for Overleaf's Git service: `project` becomes a clone of it, `later` are changes a colleague made since."""
    p = tmp / o['project']; r = tmp / 'remote' / ID; r.parent.mkdir()
    git(p, 'init', '-q', '-b', 'master'); git(p, 'add', '-A'); git(p, 'commit', '-q', '-m', 'start'); git(tmp, 'clone', '-q', '--bare', str(p), str(r)); shutil.rmtree(p, onerror=lambda f, x, _: (os.chmod(x, 0o700), f(x)))
    git(tmp, 'clone', '-q', '--origin', 'overleaf', r.as_posix(), str(p)); w = tmp / 'colleague'; git(tmp, 'clone', '-q', str(r), str(w))
    for n, t in o.get('later', {}).items():
        q = w / n; q.write_text(q.read_text(encoding='utf-8').replace(*t) if isinstance(t, list) else t, encoding='utf-8', newline='\n')
    if o.get('later'): git(w, 'add', '-A'); git(w, 'commit', '-q', '-m', 'colleague'); git(w, 'push', '-q')
    if o.get('slow'): h = r / 'hooks' / 'pre-receive'; h.write_text(f"#!/bin/sh\nsleep {o['slow']}\n", newline='\n'); h.chmod(0o755)   # a push takes this long
    env['RUSTYCORTEX_FAKE_GIT'] = r.parent.as_posix()
    if o.get('token', True): env['RUSTYCORTEX_FAKE_TOKEN'] = '1'

def main():
    ap = argparse.ArgumentParser(); win = os.name == 'nt'
    ap.add_argument('--exe', default=str(ROOT / 'target' / 'debug' / ('rustycortex.exe' if win else 'rustycortex')))
    ap.add_argument('--shots', default=str(ROOT / 'target' / 'e2e-shots')); ap.add_argument('--size', default=''); ap.add_argument('--slow', type=float, default=1.0)
    ap.add_argument('--keep', action='store_true'); ap.add_argument('-v', action='store_true'); ap.add_argument('names', nargs='*')
    a = ap.parse_args(); sys.stdout.reconfigure(errors='replace'); bad = []
    scripts = [E2E / (n if n.endswith('.json') else n + '.json') for n in a.names] or sorted(E2E.glob('*.json'))
    for f in scripts:
        js = json.loads(f.read_text(encoding='utf-8')); need = js.get('needs', [])
        missing = [t for t in need if not shutil.which(t)]
        if missing: print(f'SKIP {f.stem}: {", ".join(missing)} not installed'); continue
        if js.get('os') and js['os'] != ('windows' if win else 'linux'): print(f'SKIP {f.stem}: only for {js["os"]}'); continue
        tmp = pathlib.Path(tempfile.mkdtemp(prefix='rc-e2e-')); home = tmp / 'home'; data = home / 'RustyCortex'; data.mkdir(parents=True)
        for p in js.get('projects', []): shutil.copytree(E2E / 'projects' / p, tmp / p)
        for n, t in js.get('files', {}).items(): q = tmp / n; q.parent.mkdir(parents=True, exist_ok=True); q.write_text(t, encoding='utf-8', newline='\n')
        s = {'uiTheme': 'slate', 'spell': True, **js.get('settings', {})}; s = json.loads(json.dumps(s).replace('$DIR', tmp.as_posix())); (data / 'settings.json').write_text(json.dumps(s), encoding='utf-8')
        env = {**os.environ, 'RUSTYCORTEX_TEST': str(f), 'RUSTYCORTEX_TEST_DIR': tmp.as_posix(), 'RUSTYCORTEX_HOME': str(home), 'RUSTYCORTEX_SHOTS': str(pathlib.Path(a.shots).absolute() / f.stem), 'RUSTYCORTEX_TEST_SLOW': str(a.slow), 'RUST_BACKTRACE': '1', **js.get('env', {})}
        env['RUSTYCORTEX_SIZE'] = a.size or js.get('size', '1440x900'); cmd = [str(pathlib.Path(a.exe).absolute())]
        if not win and not os.environ.get('DISPLAY'): cmd = ['xvfb-run', '-a', '-s', '-screen 0 1600x1000x24'] + cmd
        if not win: env['RUSTYCORTEX_FAKE_CLAUDE'] = str(E2E / 'fake-claude.sh')   # never the real program
        if js.get('overleaf'): overleaf(tmp, js['overleaf'], env)
        t0 = time.time(); runs = js.get('runs', 1); out = ''; code = 0
        for i in range(runs):                              # several starts with the same data, e.g. to test what is restored
            if runs > 1: env['RUSTYCORTEX_TEST_RUN'] = str(i + 1)
            try: r = subprocess.run(cmd, env=env, capture_output=True, timeout=js.get('timeout', 120) * a.slow); out += (r.stdout + r.stderr).decode('utf-8', 'replace'); code = r.returncode
            except subprocess.TimeoutExpired as e: out += ((e.stdout or b'') + (e.stderr or b'')).decode('utf-8', 'replace') + '\ntimeout'; code = 99
            want = js.get('exit', [0] * runs)[i]
            if (code != 0) != (want != 0): break
            code = 0
        for c in js.get('after', []) if not code else []:           # what must be on the disk after the program has ended
            if 'synced' in c:                              # same commit here, there and in the note of what is there; nothing half done
                d = tmp / c['synced']; h = {git(d, 'rev-parse', 'HEAD'), git(d, 'rev-parse', 'refs/remotes/overleaf/master'), git(tmp / 'remote' / ID, 'rev-parse', 'master')}
                if len(h) != 1 or any((d / '.git' / x).exists() for x in ('index.lock', 'MERGE_HEAD')): code = 98; out += f'\nFAIL after: {c}: {h}'
                continue
            if 'remote' in c: t = git(tmp / 'remote' / ID, 'show', 'master:' + c['remote'])
            else: q = tmp / c['path']; t = q.read_text(encoding='utf-8') if q.exists() else ''
            if c.get('has', '') not in t or ('not' in c and c['not'] in t): code = 98; out += f"\nFAIL after: {c}\n{t[:500]}"
        print(f'{"ok  " if code == 0 else "FAIL"} {f.stem} ({time.time() - t0:.1f} s)', flush=True)
        if code or a.v: print('\n'.join('    ' + l[:3000] for l in out.splitlines()[-60:] if 'libEGL' not in l))
        if code: bad.append(f.stem)
        if a.keep: print('    data:', tmp)
        else: shutil.rmtree(tmp, ignore_errors=True)
    print(f'{len(scripts) - len(bad)} of {len(scripts)} passed' + (f', failed: {", ".join(bad)}' if bad else '')); sys.exit(1 if bad else 0)
main()
