// Cortex – headless tests of review.js (where Overleaf comments and tracked changes sit in the local text).
// Run: node --test tests/review.test.js
'use strict';
const test = require('node:test'), assert = require('node:assert'), fs = require('fs'), path = require('path');
const {anchor, shift, slots, csv, lineHunks} = require('../review.js');      // the editor uses the same lineHunks

const base = 'Intro line\nThe dose is measured here.\nSome other text with dose in it.\n\nFinal paragraph about the result.\n';
const at = (s, del) => ({p:base.indexOf(s), text:s, del});
const one = (cur, it) => anchor(base, cur, [it], lineHunks)[0];
const shown = (cur, it) => { const r = one(cur, it); return r.a == null ? null : cur.slice(r.a, r.b); };

test('same text: positions as they are; a position that does not match its text is not shown', () => {
  assert.deepEqual(one(base, at('measured')), {a:base.indexOf('measured'), b:base.indexOf('measured') + 8});
  assert.equal(one(base, {p:3, text:'measured'}).a, null);
  assert.equal(one(base, {p:9999, text:'x', del:true}).a, null);
});
test('lines added or removed elsewhere: exact, also for repeated words and deletions', () => {
  const cur = 'New first line\n' + base.replace('Intro line\n', 'Intro line\nanother dose\n');
  const second = {p:base.lastIndexOf('dose'), text:'dose'}; const r = one(cur, second); assert.equal(r.a, cur.lastIndexOf('dose'));
  const del = {p:base.indexOf('measured'), text:'not ', del:true}; assert.equal(one(cur, del).a, cur.indexOf('measured'));
  const multi = at('here.\nSome other'); assert.equal(shown(cur, multi), 'here.\nSome other');
});
test('the line itself was edited: found again by text and surroundings', () => {
  const cur = base.replace('The dose is', 'Today the dose is always'); assert.equal(shown(cur, at('measured')), 'measured');
  const r = one(cur, {p:base.indexOf('dose'), text:'dose'}); assert.equal(r.a, cur.indexOf('dose'));
  const c2 = base.replace('The dose is measured here.', 'The dose is measured here, twice.'); assert.equal(one(c2, {p:base.indexOf('measured'), text:'never ', del:true}).a, c2.indexOf('measured'));
});
test('text edited away → unlocated instead of a wrong place', () => {
  assert.equal(one(base.replace('measured', 'computed'), at('measured')).a, null);
  assert.equal(one(base.replace('The dose is measured here.', 'Nothing.'), {p:base.indexOf('dose'), text:'dose'}).a, null, 'the other "dose" is a different one');
  assert.equal(one('Completely different', {p:base.indexOf('measured'), text:'x', del:true}).a, null);
  assert.equal(one('', at('measured')).a, null);
});
test('Overleaf text unknown: only exact or unique matches', () => {
  const f = it => anchor(null, base, [it], lineHunks)[0].a;
  assert.equal(f(at('measured')), base.indexOf('measured')); assert.equal(f({p:0, text:'measured'}), base.indexOf('measured')); assert.equal(f({p:0, text:'dose'}), null); assert.equal(f({p:5, text:'x', del:true}), null);
});
test('typing moves the items along', () => {
  const run = (old, cur, caret, a, b) => { const it = {a, b}; shift([it], old, cur, caret); return [it.a, it.b]; };
  assert.deepEqual(run('abc def', 'Xabc def', 1, 4, 7), [5, 8]);          // before
  assert.deepEqual(run('abc def', 'abc defX', 8, 4, 7), [4, 7]);          // right behind: not part of it
  assert.deepEqual(run('abc def', 'abc Xdef', 5, 4, 7), [5, 8]);          // right in front
  assert.deepEqual(run('abc def', 'abc dXef', 6, 4, 7), [4, 8]);          // inside
  assert.deepEqual(run('abc def', 'abc ', 4, 4, 7), [null, null]);        // removed
  assert.deepEqual(run('abc def', 'abc f', 4, 4, 7), [4, 5]);             // partly removed
  assert.deepEqual(run('aaaa', 'aaaaa', 3, 1, 3), [1, 4]);                // same letters: the caret tells where
  assert.deepEqual(run('aaaa', 'aaaaa', 1, 1, 3), [2, 4]);
  assert.deepEqual(run('abc', 'aXbc', 2, 2, 2), [3, 3]); assert.deepEqual(run('abc', 'abcX', 4, 2, 2), [2, 2]);   // deletion marker
});
test('random typing: an item keeps its text as long as only text outside it changes', () => {
  let seed = 3; const rnd = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
  for (let k = 0; k < 400; k++) {
    let t = base; const it = {a:base.indexOf('Some other'), b:base.indexOf('Some other') + 10};
    for (let i = 0; i < 15; i++) {
      const left = rnd(2), lo = left ? 0 : it.b, hi = left ? it.a : t.length, p = lo + rnd(hi - lo + 1), old = t; let caret;
      if (rnd(2)) { const ins = 'Some ote\n'.slice(rnd(8)).slice(0, 1 + rnd(3)); t = t.slice(0, p) + ins + t.slice(p); caret = p + ins.length; } else { const n = Math.min(rnd(4), hi - p); t = t.slice(0, p) + t.slice(p + n); caret = p; }
      shift([it], old, t, caret);
      assert.equal(t.slice(it.a, it.b), 'Some other');
    }
  }
});
test('author colours are stable and different', () => {
  const a = slots(['u1', 'u2', 'u3'], 6); assert.equal(new Set(Object.values(a)).size, 3); assert.deepEqual(slots(['u3', 'u2', 'u1', 'u1'], 6), a);
});
test('CSV: quoting, order, no formulas', () => {
  const d = {files:{'a.tex':{text:'x\nfoo bar', comments:[{threadId:'t', p:6, text:'bar'}], changes:[{kind:'del', p:2, text:'=1+1', author:'A', ts:0}]}}, threads:{t:{resolved:true, messages:[{author:'B; "C"', ts:0, content:'line 1\nline 2'}]}}};
  const L = csv(d); assert.ok(L.startsWith('﻿File;Line;')); assert.ok(L.includes("a.tex;2;Deletion;'=1+1;A;;;")); assert.ok(L.includes('a.tex;2;Comment;bar;"B; ""C""";;"line 1\nline 2";yes')); assert.ok(L.indexOf('Deletion') < L.indexOf('Comment'));
});

/* ---------------- Review mode: diff, merge and pending edits ---------------- */
const RV = require('../review.js');
test('diff: exact, whole words for replacements, never half a character, large texts by lines', () => {
  const ok = (a, b) => { const e = RV.diff(a, b); assert.equal(RV.apply(a, e), b); return e; };
  assert.deepEqual(ok('Die Messung war gut.', 'Die Messung war sehr gut.'), [{p:16, d:'', i:'sehr '}]);
  assert.deepEqual(ok('Die Messung war gut.', 'Die Daten waren gut.'), [{p:4, d:'Messung', i:'Daten'}, {p:15, d:'', i:'en'}]);
  assert.deepEqual(ok('foo bar', 'foo baz'), [{p:4, d:'bar', i:'baz'}]);
  assert.deepEqual(ok('a😀b', 'a😁b'), [{p:1, d:'😀', i:'😁'}]); assert.deepEqual(ok('a 😀 b', 'a 😁 b'), [{p:2, d:'😀', i:'😁'}]); assert.deepEqual(ok('x😀', 'x😀😀'), [{p:3, d:'', i:'😀'}]);
  assert.deepEqual(ok('Grüße', ''), [{p:0, d:'Grüße', i:''}]);
  let big = ''; for (let i = 0; i < 4000; i++) big += 'Zeile ' + i + ' mit Text\n';
  ok(big, big.split('\n').map((l, i) => i % 3 ? l : l + '!').join('\n'));
  ok(big, big.replace('Zeile 7 ', 'Line 7 ').replace('Zeile 3999', 'Z'));
  for (let n = 0; n < 500; n++) { const r = k => Array.from({length:k}, () => 'ab c\nä'[Math.random() * 6 | 0]).join(''), a = r(30), b = r(30); ok(a, b); assert.equal(RV.apply(a, RV.diff(a, b, true)), b); }
});
test('merge3: separate edits combine, identical ones once, conflicts keep mine and are counted', () => {
  assert.deepEqual(RV.merge3('a b c d', 'a X c d', 'a b c Y'), {text:'a X c Y', conflicts:0});
  assert.deepEqual(RV.merge3('a b c d', 'a X c d', 'a X c d'), {text:'a X c d', conflicts:0});
  assert.deepEqual(RV.merge3('a b c d', 'a X c d', 'a Z c d'), {text:'a X c d', conflicts:1});
  assert.deepEqual(RV.merge3('ab', 'aXb', 'aYb'), {text:'aYXb', conflicts:0});
  assert.deepEqual(RV.merge3('Die Messung war gut.', 'Die Messung war sehr gut.', 'Die Messung war sehr gut. Neu.'), {text:'Die Messung war sehr gut. Neu.', conflicts:0});
  // edits far apart from each other never lose anything
  const al = 'abcdefghijklmnopqrstuvwxyz  \n', r = k => Array.from({length:k}, () => al[Math.random() * al.length | 0]).join('');
  for (let n = 0; n < 300; n++) { const b = r(200), m = b.slice(0, 50) + 'MINE' + b.slice(50), t = b.slice(0, 150) + 'THEIRS' + b.slice(150); assert.equal(RV.merge3(b, m, t).text, b.slice(0, 50) + 'MINE' + b.slice(50, 150) + 'THEIRS' + b.slice(150)); }
});
test('contains: tells whether an update that got no answer arrived after all', () => {
  const b = 'Die Messung war gut.', m = 'Die erste Messung war gut.';
  assert.equal(RV.contains(b, m, m), true); assert.equal(RV.contains(b, m, m + ' Neu.'), true);
  assert.equal(RV.contains(b, m, b), false); assert.equal(RV.contains(b, m, b + ' Neu.'), false);
  assert.equal(RV.contains(b, 'Die war gut.', 'Die war gut.'), true); assert.equal(RV.contains(b, 'Die war gut.', b), false);
});
test('pending: own edits as items in the current text; trackOps: ops from the end, u:true only for own deletions', () => {
  assert.deepEqual(RV.pending('Die Messung war gut.', 'Die Daten war sehr gut.'), [
    {kind:'del', a:4, b:4, text:'Messung', bp:4, d:'Messung', i:'Daten'}, {kind:'ins', a:4, b:9, text:'Daten', bp:4, d:'Messung', i:'Daten'},
    {kind:'ins', a:14, b:19, text:'sehr ', bp:16, d:'', i:'sehr '}]);
  const ops = RV.trackOps('Die Messung war gut.', 'Die Daten war sehr gut.');
  assert.deepEqual(ops, [{p:16, i:'sehr '}, {p:4, d:'Messung'}, {p:4, i:'Daten'}]);
  let t = 'Die Messung war gut.'; for (const o of ops) t = o.d != null ? t.slice(0, o.p) + t.slice(o.p + o.d.length) : t.slice(0, o.p) + o.i + t.slice(o.p);
  assert.equal(t, 'Die Daten war sehr gut.');
  const ch = [{op:{d:'sehr ', p:16}, metadata:{user_id:'me'}}];
  assert.deepEqual(RV.trackOps('Die Messung war gut.', 'Die Messung war sehr gut.', ch, 'me'), [{p:16, i:'sehr ', u:true}]);
  assert.deepEqual(RV.trackOps('Die Messung war gut.', 'Die Messung war sehr gut.', ch, 'other'), [{p:16, i:'sehr '}]);
});
