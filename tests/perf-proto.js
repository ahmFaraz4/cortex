// Cortex – prototype for issue 41: what blocks of lines save in the real app (development only): node tests/perf-proto.js
// flat = today, chunk = blocks of 100 lines, chunk+cv = plus content-visibility, virtual = only blocks near the screen are built
const fs=require('fs');const A=require('path').join(__dirname,'..')+'/';const {setup}=require(A+'tests/e2e-app.js');
const src=fs.readFileSync(A+'tests/perf.js','utf8');const files=new Function(src.slice(src.indexOf('const para'),src.indexOf('const SCRIPT'))+';return files')();
const SC=`(async()=>{const x=await ready(),C=x.C,W=x.W,ta=x.ta,d=x.d;await sleep(2500);await C.openFile('chapters/big.tex');await sleep(2000);
 const old=d.querySelector('#hl'),eds=d.querySelector('#edscroll');const L=[...old.children].map(e=>({c:e.className.replace(' cur',''),s:e.getAttribute('style')||'',h:e.innerHTML,H:e.offsetHeight}));const H=old.offsetHeight;
 const med=a=>{a.sort((p,q)=>p-q);return Math.round(a[a.length>>1]*10)/10};
 // cost of one change = change + layout + paint, without waiting for the next frame
 const cost=f=>new Promise(r=>W.requestAnimationFrame(()=>{const c=new W.MessageChannel(),t=performance.now();f();c.port1.onmessage=()=>r(performance.now()-t);c.port2.postMessage(0);}));
 const css=d.createElement('style');css.textContent='.ck{position:relative;margin:0 -20px 0 -60px;padding:0 20px 0 60px;contain:layout paint style}.ck.cv{content-visibility:auto}';d.head.appendChild(css);
 old.id='hlold';const out={lines:L.length};const par=old.parentNode;old.remove();const N=100;
 const line=o=>'<div class="'+o.c+'" style="'+o.s.replace(/"/g,"'")+'">'+o.h+'</div>';
 for(const k of ['flat','chunk','chunk+cv','virtual']){const hl=d.createElement('div');hl.id='hl';const o={};eds.scrollTop=0;
  const top=H/2|0;const fill=()=>{hl.textContent='';if(k==='flat'){const f=d.createDocumentFragment();for(const l of L){const e=d.createElement('div');e.className=l.c;e.style.cssText=l.s;e.innerHTML=l.h;f.appendChild(e)}hl.appendChild(f);return}
   let y=12;const f=d.createDocumentFragment();for(let i=0;i<L.length;i+=N){const part=L.slice(i,i+N),h=part.reduce((a,l)=>a+l.H,0),e=d.createElement('div');e.className='ck'+(k==='chunk+cv'?' cv':'');e.style.counterSet='ln '+i;if(k==='chunk+cv')e.style.containIntrinsicSize='auto '+h+'px';
    if(k!=='virtual'||(y+h>top-1500&&y<top+2500))e.innerHTML=part.map(line).join('');else e.style.height=h+'px';y+=h;f.appendChild(e)}hl.appendChild(f)};
  const sw=[];for(let i=0;i<5;i++){hl.remove();await sleep(150);sw.push(await cost(()=>{fill();par.appendChild(hl);eds.scrollTop=top}))}o.tab=med(sw);await sleep(500);o.hDiff=hl.offsetHeight-H;
  const vis=[...hl.querySelectorAll('.ln')].find(e=>e.getBoundingClientRect().top>300);o.num=vis?W.getComputedStyle(vis,'::before').content:0;
  const t=vis.querySelector('span')||vis;const ty=[];for(let i=0;i<30;i++){await sleep(20);ty.push(await cost(()=>{vis.insertAdjacentText('beforeend','x');hl.offsetHeight}))}o.type=med(ty);
  const nl=[];for(let i=0;i<10;i++){await sleep(20);nl.push(await cost(()=>{const e=d.createElement('div');e.className='ln';e.textContent='neu';vis.after(e);for(const c of hl.querySelectorAll(':scope>.ck'))c.style.counterSet=c.style.counterSet;hl.offsetHeight}))}o.newline=med(nl);
  const sc=[];for(let i=0;i<30;i++){sc.push(await cost(()=>{eds.scrollTop+=60}))}o.scroll=med(sc);out[k]=o;hl.remove()}
 return out;})()`;
(async()=>{const a=await setup(files,A);const r=await a.run(SC,{settings:{theme:'dark'}});a.close();if(r.error)console.log(r);else for(const k in r)if(k!=='log')console.log(k.padEnd(10),JSON.stringify(r[k]));process.exit(0)})();
