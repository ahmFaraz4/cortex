// Cortex – the spelling dictionaries (dict/*.txt), read and indexed once per window. The shell keeps them and all
// project tabs use the same object, so a second project costs no time and no memory for them (#41). Read only.
(() => {
'use strict';
const have = {};
async function read(lang){
  const get = f => fetch(`dict/${f}.txt`).then(r => r.ok ? r.text() : '').catch(() => '');
  const [a, b, c] = await Promise.all([get(lang), get(lang + '_stems'), lang === 'de' ? get('de_parts') : '']);
  const words = a ? a.split('\n') : [], stems = new Set(), cased = new Map(), lowerOnly = new Set();
  for (const s of b.split('\n')) { if (!s) continue; const lw = s.toLowerCase(); stems.add(lw); if (s === lw) lowerOnly.add(lw); else if (!cased.has(lw)) cased.set(lw, s); }
  for (const k of lowerOnly) cased.delete(k);   // word also exists in lower case (verb, adverb…) → not a pure noun
  if (!words.length && !stems.size) delete have[lang];   // not readable: try again the next time
  return {words, rank:new Map(words.map((w, i) => [w, i])), stems, cased, stemSorted:[...stems].sort(), parts:new Set(c ? c.split('\n') : []), nouns:new Set(lang === 'de' ? cased.keys() : [])};
}
// a language stays in memory only while a project uses it (DICT.src keeps it), the next request reads it again
window.CortexDict = {load(lang){
  const h = have[lang]; if (h?.deref) { const x = h.deref(); if (x) return Promise.resolve(x); } else if (h) return h;
  return have[lang] = read(lang).then(x => { if (have[lang]) have[lang] = new WeakRef(x); return x; });
}};
})();
