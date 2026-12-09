// Linux: where does the web view spend CPU while servers run? Two real 1 GB Paper servers, then per page: web view CPU from /proc,
// plus what the page itself does (timers, backend calls, DOM changes, animations, main thread stalls). Started by ui-test.sh with DRV=ui-prof.mjs.
import fs from 'fs'; import path from 'path'; import {execSync} from 'child_process';
const APP=process.env.APP, OUT=process.env.OUT, DATA=process.env.NODEXITY_DATA_DIR, WD='http://127.0.0.1:4555';
const VER=process.env.VER||'1.21.11', SECS=+(process.env.SECS||30), NAMES=['prof-a','prof-b'], PORTS=[25597,25598];
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const sh=c=>{try{return execSync(c,{encoding:'utf8',stdio:['ignore','pipe','pipe']}).trim()}catch(e){return ''}};
async function wd(m,p,b){const r=await fetch(WD+p,{signal:AbortSignal.timeout(130000),method:m,body:b?JSON.stringify(b):undefined,headers:{'content-type':'application/json'}});const j=await r.json();if(j.value&&j.value.error)throw new Error(j.value.error+': '+j.value.message);return j.value}
let sid; const S=()=>'/session/'+sid;
const js=(s,...a)=>wd('POST',S()+'/execute/sync',{script:s,args:a});
const jsa=(s,...a)=>wd('POST',S()+'/execute/async',{script:`const cb=arguments[arguments.length-1];(async()=>{${s}})().then(v=>cb({v}),e=>cb({e:String(e&&e.message||e)}))`,args:a}).then(r=>{if(r.e)throw new Error(r.e);return r.v});
const inv=(c,a)=>jsa('return await window.__TAURI__.core.invoke(arguments[0],arguments[1])',c,a||{});
async function wait(f,t,l,every=500){const end=Date.now()+t;let e;while(Date.now()<end){try{const v=await f();if(v)return v}catch(x){e=x}await sleep(every)}throw new Error(`timeout ${t/1000}s: ${l}${e?' ('+e.message+')':''}`)}
const clickText=t=>js(`const want=arguments[0].toLowerCase();const c=[...document.querySelectorAll('button,[role=button],[role=tab],a')].filter(b=>b.getClientRects().length&&(b.getAttribute('aria-label')||b.textContent).replace(/\\s+/g,' ').trim().toLowerCase().includes(want));if(!c.length)return false;c[0].click();return true`,t);
const text=()=>js('return document.body.innerText');
const webPid=()=>sh("pgrep -f WebKitWebProcess | head -1");
const ticks=pid=>{const s=fs.readFileSync(`/proc/${pid}/stat`,'utf8').replace(/^[0-9]+ \(.*\) /,'').split(' ');return +s[11]+ +s[12]};
const threads=pid=>{const o={};for(const t of fs.readdirSync(`/proc/${pid}/task`)){try{const s=fs.readFileSync(`/proc/${pid}/task/${t}/stat`,'utf8').replace(/^[0-9]+ \(.*\) /,'').split(' ');o[t]=[fs.readFileSync(`/proc/${pid}/task/${t}/comm`,'utf8').trim(),+s[11]+ +s[12]]}catch(e){}}return o};
const out=[]; const log=l=>{out.push(l);console.log(l)};

// Spy: counts what the page does. Reset with window.__spy.reset().
const SPY=`(()=>{if(window.__spy)return;const spy=window.__spy={timers:{},timeouts:{},invokes:{},raf:0,muts:0,mutKinds:{},events:0,drift:[],reset(){this.timers={};this.timeouts={};this.invokes={};this.raf=0;this.muts=0;this.mutKinds={};this.events=0;this.drift=[]}};
const si=window.setInterval;window.setInterval=function(f,d,...a){spy.timers['every '+d+'ms (started)']=(spy.timers['every '+d+'ms (started)']||0)+1;return si.call(window,function(){spy.timers['every '+d+'ms (ran)']=(spy.timers['every '+d+'ms (ran)']||0)+1;return f.apply(this,arguments)},d,...a)};
const st=window.setTimeout;window.setTimeout=function(f,d,...a){if(typeof f!=='function')return st.call(window,f,d,...a);return st.call(window,function(){const k=(d||0)<20?'0-20ms':(d<200?'20-200ms':'200ms+');spy.timeouts[k]=(spy.timeouts[k]||0)+1;return f.apply(this,arguments)},d,...a)};
const ra=window.requestAnimationFrame;window.requestAnimationFrame=function(f){return ra.call(window,function(t){spy.raf++;return f(t)})};
const I=window.__TAURI_INTERNALS__;const inv=I.invoke;I.invoke=function(c,a,o){spy.invokes[c]=(spy.invokes[c]||0)+1;return inv.call(this,c,a,o)};
new MutationObserver(l=>{for(const m of l){spy.muts++;let e=m.target.nodeType===1?m.target:m.target.parentElement;const k=(m.type==='attributes'?'attr '+m.attributeName+' ':m.type+' ')+(e?(e.tagName+'.'+String(e.className&&e.className.baseVal!==undefined?e.className.baseVal:e.className).split(' ').slice(0,2).join('.')):'?');spy.mutKinds[k]=(spy.mutKinds[k]||0)+1}}).observe(document.documentElement,{subtree:true,childList:true,attributes:true,characterData:true});
let last=performance.now();setInterval(()=>{const n=performance.now();spy.drift.push(Math.round(n-last-50));last=n},50);
})();`;

async function phase(name){
  await js('window.__spy.reset()');
  const pid=webPid(), t0=ticks(pid), th0=threads(pid), w0=Date.now();
  await sleep(SECS*1000);
  const w=(Date.now()-w0)/1000, pct=(ticks(pid)-t0)/100/w*100, th1=threads(pid);
  const top=Object.entries(th1).map(([t,[n,k]])=>[n,((k-(th0[t]?th0[t][1]:0))/100/w*100)]).filter(x=>x[1]>=3).sort((a,b)=>b[1]-a[1]).slice(0,4).map(x=>`${x[0]} ${x[1].toFixed(0)}%`).join(', ');
  const s=await js(`const s=window.__spy;const top=o=>Object.entries(o).sort((a,b)=>b[1]-a[1]).slice(0,8).map(x=>x[0]+': '+x[1]).join(' | ');const d=s.drift.filter(x=>x>100).length;
   return {timers:top(s.timers),timeouts:top(s.timeouts),invokes:top(s.invokes),raf:s.raf,muts:s.muts,mutKinds:top(s.mutKinds),slow:d,maxdrift:Math.max(0,...s.drift),anims:document.getAnimations().filter(a=>a.playState==='running').map(a=>(a.animationName||a.transitionProperty||'?')).slice(0,12).join(',')}`);
  log(`${name}: web view ${pct.toFixed(0)}% of one core over ${w.toFixed(0)} s (threads: ${top})`);
  log(`   backend calls: ${s.invokes}`);
  log(`   timers: ${s.timers} ; timeouts: ${s.timeouts}`);
  log(`   frames requested: ${s.raf}, DOM changes: ${s.muts}, main thread stalls over 100 ms: ${s.slow} (worst ${s.maxdrift} ms)`);
  log(`   what changed: ${s.mutKinds}`);
  log(`   running animations: ${s.anims||'none'}`);
}

fs.mkdirSync(DATA,{recursive:true});
fs.writeFileSync(path.join(DATA,'servers.json'),JSON.stringify({_setupComplete:true,_appSettings:{serversDirectory:path.join(DATA,'servers'),backupsDirectory:path.join(DATA,'backups'),autoBackup:false,showBootSequence:false,autoUpdateCheck:false,defaultRAM:1}}));
const v=await wd('POST','/session',{capabilities:{alwaysMatch:{'webkitgtk:browserOptions':{binary:APP,args:[]}}}});sid=v.sessionId;
await wd('POST',S()+'/timeouts',{script:120000});
await wait(()=>js('return document.readyState==="complete"&&!!window.__TAURI__&&document.body.innerText.length>5'),30000,'page');
for(let i=0;i<8;i++){await sleep(700);if(await clickText('Skip tour'))continue;break}
await js(SPY);
await phase('A. Home, no server');
for(let i=0;i<2;i++){const r=await inv('create_server',{serverName:NAMES[i],serverType:'paper',version:VER,ramGb:1,port:PORTS[i]});if(!r.success)throw new Error('create '+JSON.stringify(r));}
for(const n of NAMES){const r=await inv('start_server',{serverName:n,ramGb:1});log('start '+n+': '+JSON.stringify(r).slice(0,100))}
await wait(async()=>{const a=await inv('list_servers');return NAMES.every(n=>{const s=(Array.isArray(a)?a:[]).find(x=>x.name===n||x.id===n);return s&&s.status==='RUNNING'})},240000,'both RUNNING',3000);
log('both servers running; settling 60 s');await sleep(60000);
const css=async text=>js("let s=document.getElementById('xp');if(!s){s=document.createElement('style');s.id='xp';document.head.appendChild(s)}s.textContent=arguments[0]",text);
await clickText("Home");await sleep(3000);await clickText(NAMES[0]);await clickText("Advanced");await sleep(25000);
const V=[["baseline",""],["pulse off",".pulse{animation:none!important}"],["will-change: opacity on the dot",".pulse{will-change:opacity}"],
["dot on its own layer (translateZ)",".pulse{will-change:opacity;transform:translateZ(0)}"],["dot animates in 6 steps",".pulse{animation-timing-function:steps(6)!important}"],
["backdrop-filter off, pulse on","*,*::before,*::after{backdrop-filter:none!important;-webkit-backdrop-filter:none!important}"],
["scene hidden, pulse on",".scene{display:none!important}"],["baseline again",""]];
for(const [n,c] of V){await css(c);await sleep(5000);await phase("Advanced tab, "+n)}
fs.writeFileSync(path.join(OUT,'result.txt'),out.join('\n')+'\n');
await wd('DELETE',S());
for(const n of NAMES){await inv('stop_server',{serverName:n}).catch(()=>{})}
await sleep(15000);fs.writeFileSync(path.join(OUT,'result.txt'),out.join('\n')+'\n');
await wd('DELETE',S());
for(const n of NAMES){await inv('stop_server',{serverName:n}).catch(()=>{})}
await sleep(15000);
