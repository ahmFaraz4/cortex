/* Cortex PDF viewer — pdf.js PDFViewer with selectable text, clickable links (references, citations, URLs)
   and search. Reloads after a compile are double-buffered: the new PDF is laid out and its visible pages are
   drawn in a hidden layer at the same scroll position, then the layers swap — no flicker, no jump.
   Used by index.html (PDF pane) and pdfwin.html (PDF in its own window). */
(function(){
const once = (bus, ev, ms = 4000) => new Promise(res => { let t; const f = e => { clearTimeout(t); bus.off(ev, f); res(e); }; bus.on(ev, f); t = setTimeout(() => { bus.off(ev, f); res(null); }, ms); });

// the word under the mouse in the text layer plus a few words around it (SyncTeX only knows the line;
// the editor uses this to put the caret on the exact word)
function wordAt(x, y){
  try {
    const rg = document.caretRangeFromPoint?.(x, y), node = rg?.startContainer;
    if (!node || node.nodeType !== 3 || !node.parentElement?.closest('.textLayer')) return null;
    const layer = node.parentElement.closest('.textLayer'), spans = [...layer.querySelectorAll('span')].filter(sp => !sp.children.length);
    const me = spans.indexOf(node.parentElement); if (me < 0) return null;
    let text = '', at = 0;
    spans.slice(Math.max(0, me - 6), me + 7).forEach(sp => { if (sp === node.parentElement) at = text.length + rg.startOffset; text += sp.textContent + ' '; });
    const isW = c => /[\p{L}\p{N}]/u.test(c || '');
    let a = at, b = at; while (a > 0 && isW(text[a - 1])) a--; while (b < text.length && isW(text[b])) b++;
    const word = text.slice(a, b); if (!word) return null;
    const words = s => s.normalize('NFKC').split(/[^\p{L}\p{N}]+/u).filter(Boolean);
    return {word:word.normalize('NFKC'), before:words(text.slice(0, a)).slice(-4), after:words(text.slice(b)).slice(0, 4)};
  } catch(e) { return null; }
}

class CortexPdf {
  constructor(host, o = {}){
    this.host = host; this.o = o; this.doc = null; this.scaleValue = 'page-width'; this.query = ''; this.layers = [this.mkLayer(), this.mkLayer()];
    this.active = null; this.loading = Promise.resolve();
    // Ctrl+wheel and touchpad pinch (Chromium reports a pinch as wheel + ctrlKey with small deltas): zoom towards the cursor;
    // pinch steps are collected per frame so the PDF follows the fingers smoothly
    let acc = 1, at = null, raf = 0;
    host.addEventListener('wheel', e => {
      if (!(e.ctrlKey || e.metaKey)) return;
      e.preventDefault();
      const notch = e.deltaMode !== 0 || Math.abs(e.deltaY) >= 50;
      acc *= notch ? (e.deltaY < 0 ? 1.1 : 1 / 1.1) : Math.exp(-e.deltaY * 0.01);
      at = [e.clientX, e.clientY];
      if (!raf) raf = requestAnimationFrame(() => { raf = 0; const f = acc; acc = 1; this.zoomAt(f, at[0], at[1]); });
    }, {passive:false});
    // a hidden viewer (other tab, PDF docked behind the editor, host taken out of the page) loses its scroll position:
    // the browser resets scrollTop of anything with display:none. Each layer remembers where it was while visible,
    // and the position comes back the moment the viewer is shown again.
    let rt, vis = false;
    const restore = () => { const L = this.active; if (L && L.top != null) { L.container.scrollTop = L.top; L.container.scrollLeft = L.left || 0; } };
    new ResizeObserver(() => {
      const now = host.clientHeight > 0;
      if (now && !vis) {
        restore(); requestAnimationFrame(restore);
        // a new build arrived while this viewer was hidden: load it now that it can be laid out at the right position
        if (this.pending) { const u = this.pending; this.pending = null; requestAnimationFrame(() => requestAnimationFrame(() => this.load(u))); }
      }
      vis = now; if (!now) return;
      clearTimeout(rt); rt = setTimeout(() => { if (typeof this.scaleValue === 'string') this.layers.forEach(L => { if (L.doc) L.viewer.currentScaleValue = this.scaleValue; }); }, 120);
    }).observe(host);
  }
  mkLayer(){
    const V = window.pdfjsViewer;
    const container = document.createElement('div'); container.className = 'pvlayer'; container.tabIndex = -1;
    const viewer = document.createElement('div'); viewer.className = 'pdfViewer'; container.appendChild(viewer);
    container.style.visibility = 'hidden'; this.host.appendChild(container);
    const bus = new V.EventBus();
    const link = new V.PDFLinkService({eventBus:bus, externalLinkTarget:V.LinkTarget.BLANK, externalLinkRel:'noopener noreferrer'});
    const find = new V.PDFFindController({eventBus:bus, linkService:link});
    const pv = new V.PDFViewer({container, viewer, eventBus:bus, linkService:link, findController:find, textLayerMode:1, annotationMode:pdfjsLib.AnnotationMode.ENABLE, annotationEditorMode:pdfjsLib.AnnotationEditorType?.DISABLE ?? -1, removePageBorders:false});
    link.setViewer(pv);
    const L = {container, viewer:pv, bus, link, find, doc:null, top:null, left:0};
    container.addEventListener('scroll', () => { if (container.clientHeight) { L.top = container.scrollTop; L.left = container.scrollLeft; } }, {passive:true});
    bus.on('pagechanging', e => { if (L === this.active) this.o.onPage?.(e.pageNumber, L.doc?.numPages || 0); });
    bus.on('scalechanging', e => { if (L === this.active) this.o.onScale?.(e.scale, this.scaleValue); });
    bus.on('updatefindmatchescount', e => { if (L === this.active) this.o.onFind?.(e.matchesCount); });
    bus.on('updatefindcontrolstate', e => { if (L === this.active) this.o.onFind?.(e.matchesCount, e.state); });
    container.addEventListener('dblclick', e => {
      const pd = e.target.closest('.page'); if (!pd || !this.o.onDblClick) return;
      const pv2 = pv.getPageView(+pd.dataset.pageNumber - 1); if (!pv2) return;
      const r = pd.getBoundingClientRect(), s = pv2.viewport.scale;
      const hint = wordAt(e.clientX, e.clientY);
      getSelection()?.removeAllRanges();
      this.o.onDblClick(+pd.dataset.pageNumber, (e.clientX - r.left) / s, (e.clientY - r.top) / s, hint);
    });
    return L;
  }
  get container(){ return this.active?.container || null; }
  get numPages(){ return this.active?.doc?.numPages || 0; }
  get page(){ return this.active?.viewer.currentPageNumber || 1; }
  get scale(){ return this.active?.viewer.currentScale || 1; }
  // load a new PDF (Uint8Array); keeps the reading position
  load(u8){ this.loading = this.loading.then(() => this._load(u8)).catch(e => console.warn('pdf load', e?.stack || e)); return this.loading; }
  async _load(u8){
    // hidden viewer (another PDF tab in front, PDF pane behind the editor): the browser has reset its scroll position
    // and pdf.js cannot lay out pages without a size. Keep the newest PDF and load it when the viewer is shown again.
    if (!this.host.clientHeight && this.active?.doc) { this.pending = u8; return; }
    this.pending = null;
    const doc = await pdfjsLib.getDocument({data:u8, isEvalSupported:false}).promise;
    const A = this.active, L = this.layers.find(x => x !== A);
    const init = once(L.bus, 'pagesinit');
    L.viewer.setDocument(doc); L.link.setDocument(doc, null); L.doc = doc;
    await init;
    L.viewer.currentScaleValue = this.scaleValue;
    if (A?.doc) {
      const a = A.container, vis = a.clientHeight > 0, top = vis ? a.scrollTop : A.top || 0, left = vis ? a.scrollLeft : A.left || 0;
      const ratio = a.scrollHeight ? top / a.scrollHeight : 0;
      const same = Math.abs(L.container.scrollHeight - a.scrollHeight) < 4;
      L.container.scrollTop = same ? top : ratio * L.container.scrollHeight; L.container.scrollLeft = left;
    }
    // wait until the page in view is drawn, then swap
    const want = L.viewer.currentPageNumber;
    await new Promise(res => { let t; const f = e => { if (e.pageNumber === want) { L.bus.off('pagerendered', f); clearTimeout(t); res(); } }; L.bus.on('pagerendered', f); t = setTimeout(() => { L.bus.off('pagerendered', f); res(); }, 1500); });
    L.container.style.visibility = ''; L.container.style.zIndex = 1;
    if (A) { A.container.style.visibility = 'hidden'; A.container.style.zIndex = 0; }
    this.active = L; this.doc = doc;
    if (L.container.clientHeight) { L.top = L.container.scrollTop; L.left = L.container.scrollLeft; }
    this.o.onPage?.(L.viewer.currentPageNumber, doc.numPages); this.o.onScale?.(L.viewer.currentScale, this.scaleValue);
    if (this.query) this.find(this.query, false, true);
    if (A?.doc) { const old = A.doc; A.doc = null; try { A.viewer.setDocument(null); } catch(e) {} try { A.link.setDocument(null); } catch(e) {} old.destroy(); }
  }
  clear(){ this.pending = null; for (const L of this.layers) { if (L.doc) { const d = L.doc; L.doc = null; try { L.viewer.setDocument(null); } catch(e) {} d.destroy(); } L.container.style.visibility = 'hidden'; } this.active = null; this.doc = null; }
  setScale(v){ this.scaleValue = v; for (const L of this.layers) if (L.doc) { if (typeof v === 'string') L.viewer.currentScaleValue = v; else L.viewer.currentScale = v; } }
  zoom(f){ const cur = this.scale; this.setScale(Math.max(.25, Math.min(5, +(cur * f).toFixed(3)))); }
  // zoom keeping the point under the mouse / between the fingers where it is (touchpad pinch, Ctrl+wheel)
  zoomAt(f, cx, cy){
    const c = this.container; if (!c) return this.zoom(f);
    const cur = this.scale, next = Math.max(.25, Math.min(5, +(cur * f).toFixed(4))); if (next === cur) return;
    // remember the spot as a fraction of the page under the cursor (page gaps do not scale, so the container is not enough)
    const at = document.elementFromPoint(cx, cy)?.closest?.('.page'), pg = at && c.contains(at) ? at : null;
    const r = c.getBoundingClientRect(), ox = cx - r.left, oy = cy - r.top;
    const pr = pg?.getBoundingClientRect(), fx = pr ? (cx - pr.left) / pr.width : 0, fy = pr ? (cy - pr.top) / pr.height : 0;
    const px = (c.scrollLeft + ox) / cur, py = (c.scrollTop + oy) / cur;
    this.setScale(next);
    const put = () => {
      if (pg?.isConnected) { const q = pg.getBoundingClientRect(); c.scrollLeft += q.left + fx * q.width - cx; c.scrollTop += q.top + fy * q.height - cy; }
      else { c.scrollLeft = px * next - ox; c.scrollTop = py * next - oy; }
    };
    put(); requestAnimationFrame(put);
  }
  fit(){ this.setScale('page-width'); }
  fitPage(){ this.setScale('page-fit'); }
  // search: highlights all matches, jumps to the next / previous one
  find(q, prev = false, fresh = false){
    const L = this.active; this.query = q; if (!L) return;
    if (!q) { L.bus.dispatch('findbarclose', {source:this}); this.o.onFind?.({current:0, total:0}); return; }
    L.bus.dispatch('find', {source:this, type:fresh ? '' : 'again', query:q, caseSensitive:false, entireWord:false, highlightAll:true, findPrevious:prev, matchDiacritics:false});
  }
  closeFind(){ this.query = ''; this.active?.bus.dispatch('findbarclose', {source:this}); }
  // SyncTeX forward search: page + y in PDF points from the top
  showPos(page, yPt){
    const L = this.active; if (!L) return; const pv = L.viewer.getPageView(page - 1); if (!pv) return;
    const y = yPt * pv.viewport.scale;
    L.container.scrollTo({top:pv.div.offsetTop + y - L.container.clientHeight / 3, behavior:'smooth'});
    const mk = document.createElement('div'); mk.className = 'synmark'; mk.style.top = (y - 14) + 'px'; pv.div.appendChild(mk); setTimeout(() => mk.remove(), 1900);
  }
  goPage(n){ const L = this.active; if (L) L.viewer.currentPageNumber = Math.max(1, Math.min(n, this.numPages)); }
}
window.CortexPdf = CortexPdf;
})();
