#!/usr/bin/env python3
"""Referenz-Implementierung der Cortex-Vorlagen (für Claude Code als Spezifikation + Testwerkzeug).

Aufruf:  python render_template.py <Vorlage> <Zielordner> [werte.json]
  <Vorlage> = Name eines Ordners neben diesem Skript (z. B. Faraz oder Cortex)

Regeln (so soll es auch die App machen):
  1. Projekt = Dateien aus _basis/, danach die Dateien der Vorlage darüber kopieren (overrides).
  2. Werte = settings der Vorlage + initialValues + vom Nutzer eingegebene Werte (in dieser Reihenfolge).
  3. <<KEY|Standard>>  → Wert oder, wenn leer, der Standardtext.
  4. <<KEY>>           → Wert. Eine Zeile, in der ALLE Platzhalter ohne Standard (außer *_LABEL) leer sind,
                         wird komplett entfernt – so verschwinden leere Felder samt Zeile vom Deckblatt.
  5. INFO (mehrzeilig) → Zeilen werden mit \\ verbunden.
  6. Werte ohne Backslash werden LaTeX-sicher gemacht (& % $ # _ { } ~ ^). Werte MIT Backslash gelten als
     absichtliches LaTeX und werden unverändert eingesetzt (z. B. \textbf{...} im Infoblock).
  7. Platzhalter werden nur in .tex/.bib-Dateien ersetzt; Binärdateien (logo.pdf) werden nur kopiert.
"""
import json, os, re, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
PH = re.compile(r'<<([A-Z_]+)(?:\|([^>]*))?>>')

def tex_escape(v):
    if '\\' in v: return v
    rep = {'&': r'\&', '%': r'\%', '$': r'\$', '#': r'\#', '_': r'\_', '{': r'\{', '}': r'\}',
           '~': r'\textasciitilde{}', '^': r'\textasciicircum{}'}
    return ''.join(rep.get(c, c) for c in v)

def fmt_value(key, v):
    v = (v or '').strip()
    if key == 'INFO':
        return r' \\ '.join(tex_escape(x.strip()) for x in v.split('\n') if x.strip())
    if key in ('LANG', 'CITESTYLE', 'FONTSIZE'): return v
    return tex_escape(v)

def render_text(text, values):
    out = []
    for line in text.split('\n'):
        hits = list(PH.finditer(line))
        if hits:
            needed = [m for m in hits if m.group(2) is None and not m.group(1).endswith('_LABEL')]
            if needed and all(not (values.get(m.group(1)) or '').strip() for m in needed):
                continue  # Regel 4: Zeile entfernen
            line = PH.sub(lambda m: fmt_value(m.group(1), values.get(m.group(1))) or (m.group(2) or ''), line)
        out.append(line)
    return '\n'.join(out)

def render(template, target, user_values=None):
    tdir = os.path.join(HERE, template)
    cfg = json.load(open(os.path.join(tdir, 'template.json'), encoding='utf-8'))
    values = {**cfg.get('settings', {}), **cfg.get('initialValues', {}), **(user_values or {})}
    os.makedirs(target, exist_ok=False)
    for src_root in (os.path.join(HERE, cfg.get('base', '_basis')), tdir):
        for root, _, files in os.walk(src_root):
            for f in files:
                if f in ('template.json',) or f.endswith('.svg'): continue
                src = os.path.join(root, f); rel = os.path.relpath(src, src_root)
                dst = os.path.join(target, rel); os.makedirs(os.path.dirname(dst), exist_ok=True)
                if f.endswith(('.tex', '.bib')):
                    open(dst, 'w', encoding='utf-8').write(render_text(open(src, encoding='utf-8').read(), values))
                else:
                    shutil.copyfile(src, dst)
    json.dump({'main': 'main.tex', 'template': template, 'lang': values.get('LANG', 'ngerman')},
              open(os.path.join(target, '.cortex.json'), 'w'), indent=2)

if __name__ == '__main__':
    vals = json.load(open(sys.argv[3], encoding='utf-8')) if len(sys.argv) > 3 else {}
    render(sys.argv[1], sys.argv[2], vals)
    print('Projekt angelegt:', sys.argv[2])
