/* Cortex — appearance: UI styles (light/dark) and editor colour schemes. Shared by shell, editor and PDF window. */
(function(){
const STYLES = {
  dark:[['slate', 'Slate', 'Calm grey with a soft blue-grey accent — easy on the eyes', ['#161719', '#1d1e21', '#7fa3c9']],
        ['jade', 'Jade', 'Deep charcoal with a fresh jade accent', ['#0f1312', '#161b19', '#3ecf8e']],
        ['ember', 'Ember', 'Warm espresso with amber light', ['#14110e', '#1b1714', '#ff8a4c']],
        ['rose', 'Rosé', 'Dark plum with a soft rose accent', ['#151014', '#1d161b', '#f472b6']],
        ['graphite', 'Graphite', 'Neutral Apple-style dark, cyan accent', ['#121214', '#1e1e21', '#5ac8f5']]],
  light:[['stone', 'Stone', 'Soft grey-white, no glare, calm blue accent', ['#e4e5e7', '#f6f6f5', '#4a729e']],
         ['mist', 'Mist', 'Cool, airy white with jade', ['#e8ecea', '#fbfcfb', '#10a36e']],
         ['linen', 'Linen', 'Warm paper with terracotta', ['#ebe6dd', '#fcfaf6', '#c2672b']],
         ['daylight', 'Daylight', 'Apple-style light with violet', ['#e9e9ee', '#ffffff', '#8b5cf6']]]
};
// editor token colours per scheme: [dark, light]; edbg = own editor background (optional)
const EDITOR = {
  cortex:   {label:'Cortex',          d:{cmd:'#7cb2ea', env:'#c79bf2', com:'#6c7178', math:'#56cfc9', br:'#7f848b', sec:'#ef86c4', head:'#f3d27e', arg:'#8fd49c', opt:'#eba468', sp:'#f08585'}, l:{cmd:'#2a66ad', env:'#7b3fc0', com:'#8b8e93', math:'#0c7d7a', br:'#7a7d82', sec:'#b3307f', head:'#8a5800', arg:'#2c7c42', opt:'#b65a0f', sp:'#c23b32'}},
  calm:     {label:'Calm (soft)',     d:{cmd:'#8fb1d4', env:'#c4a3c8', com:'#7a7d83', math:'#d3b47e', br:'#979aa0', sec:'#e0a3c8', head:'#ece3c4', arg:'#a9c3a4', opt:'#d6b08f', sp:'#d79a9a'}, l:{cmd:'#3d6894', env:'#8a4f8c', com:'#8b8e93', math:'#9a6a1f', br:'#6f7277', sec:'#9a3f78', head:'#6b5310', arg:'#4f7a4a', opt:'#9a5f2f', sp:'#a8443d'}},
  github:   {label:'GitHub',          d:{cmd:'#ff7b72', env:'#d2a8ff', com:'#8b949e', math:'#79c0ff', br:'#8b949e', sec:'#f0f6fc', arg:'#a5d6ff'}, l:{cmd:'#cf222e', env:'#8250df', com:'#6e7781', math:'#0550ae', br:'#57606a', sec:'#1f2328', arg:'#0a3069'}},
  dracula:  {label:'Dracula',         d:{cmd:'#ff79c6', env:'#50fa7b', com:'#6272a4', math:'#bd93f9', br:'#a7abc9', sec:'#f1fa8c', arg:'#8be9fd', edbg:'#282a36'}, l:{cmd:'#c4318f', env:'#1f8f3a', com:'#7a83b0', math:'#7c4dcc', br:'#6b6f8c', sec:'#8a6d00', arg:'#0e7f99'}},
  monokai:  {label:'Monokai',         d:{cmd:'#f92672', env:'#a6e22e', com:'#88846f', math:'#ae81ff', br:'#cfcfc2', sec:'#fd971f', arg:'#e6db74', edbg:'#272822'}, l:{cmd:'#d0105a', env:'#5c8a00', com:'#8f8a74', math:'#7a4fd6', br:'#6d6d64', sec:'#c46a00', arg:'#8a7a00'}},
  solarized:{label:'Solarized',       d:{cmd:'#268bd2', env:'#d33682', com:'#657b83', math:'#cb4b16', br:'#839496', sec:'#b58900', arg:'#2aa198', edbg:'#002b36'}, l:{cmd:'#268bd2', env:'#d33682', com:'#93a1a1', math:'#cb4b16', br:'#657b83', sec:'#b58900', arg:'#2aa198', edbg:'#fdf6e3'}},
  nord:     {label:'Nord',            d:{cmd:'#81a1c1', env:'#b48ead', com:'#6d7a96', math:'#d08770', br:'#a3acbf', sec:'#88c0d0', arg:'#a3be8c'}, l:{cmd:'#4c6a9c', env:'#8c5a87', com:'#8a93a8', math:'#b25d3a', br:'#6b7489', sec:'#2e6f85', arg:'#5b7d3f'}},
  mono:     {label:'Minimal',         d:{cmd:'#c9cbe0', env:'#c9cbe0', com:'#6f7194', math:'#e8e9f5', br:'#7d80a3', sec:'#ffffff', arg:'#a9acc9'}, l:{cmd:'#3a3b52', env:'#3a3b52', com:'#9a9bb3', math:'#1d1e33', br:'#8b8ca3', sec:'#000000', arg:'#55576f'}}
};
const isDarkStyle = ui => STYLES.dark.some(s => s[0] === ui);
function resolve(S){
  const mode = S.theme || 'dark';
  const dark = mode === 'system' ? (window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? true) : mode !== 'light';
  const ui = dark ? (S.uiDark || 'slate') : (S.uiLight || 'stone');
  return {ui, dark};
}
function apply(S, root = document.documentElement, editor = false){
  const {ui, dark} = resolve(S);
  root.dataset.ui = ui; root.dataset.theme = dark ? 'dark' : 'light';
  if (editor) {
    const sc = EDITOR[S.edScheme] || EDITOR.cortex, t = dark ? sc.d : sc.l;
    // newer tokens fall back to related ones for schemes that do not define them
    const fb = {head:t.sec, opt:t.math, sp:t.cmd};
    for (const k of ['cmd', 'env', 'com', 'math', 'br', 'sec', 'arg', 'head', 'opt', 'sp']) root.style.setProperty('--t-' + k, t[k] || fb[k]);
    if (t.edbg) root.style.setProperty('--edbg', t.edbg); else root.style.removeProperty('--edbg');
    root.style.setProperty('--edfs', (S.edFont || 13.5) + 'px');
  }
  return {ui, dark};
}
let mq = null;
function watch(S, cb){ if (mq || !window.matchMedia) return; mq = matchMedia('(prefers-color-scheme: dark)'); mq.addEventListener('change', () => { if ((S.theme || 'dark') === 'system') cb(); }); }
window.CortexTheme = {STYLES, EDITOR, resolve, apply, watch, isDarkStyle};
})();
