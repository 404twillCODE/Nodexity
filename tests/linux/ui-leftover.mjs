// Linux: Stop on a server left over from a force-ended app must let it save. One real 1 GB Paper server (127.0.0.1).
//   DRV=ui-leftover.mjs bash tests/linux/ui-test.sh   (after build.sh)
import fs from 'fs'; import path from 'path'; import net from 'net'; import {execSync, spawn} from 'child_process';
const APP=process.env.APP, OUT=process.env.OUT, DATA=process.env.NODEXITY_DATA_DIR, WD='http://127.0.0.1:4555';
const VER='1.21.11', NAME='linux-alpha', PORT=25597;
const sleep=ms=>new Promise(r=>setTimeout(r,ms)); let sid, n=0; const res=[];
const sh=c=>{try{return execSync(c,{encoding:'utf8',stdio:['ignore','pipe','pipe']}).trim()}catch(e){return ''}};
async function wd(m,p,b){const r=await fetch(WD+p,{signal:AbortSignal.timeout(130000),method:m,body:b?JSON.stringify(b):undefined,headers:{'content-type':'application/json'}});const j=await r.json();if(j.value&&j.value.error)throw new Error(j.value.error+': '+String(j.value.message).slice(0,200));return j.value}
const S=()=>'/session/'+sid;
const js=(s,...a)=>wd('POST',S()+'/execute/sync',{script:s,args:a});
const jsa=(s,...a)=>wd('POST',S()+'/execute/async',{script:`const cb=arguments[arguments.length-1];(async()=>{${s}})().then(v=>cb({v}),e=>cb({e:String(e&&e.message||e)}))`,args:a}).then(r=>{if(r.e)throw new Error(r.e);return r.v});
const api=(f,...a)=>jsa('return await window.electronAPI.server[arguments[0]](...arguments[1])'.replace('arguments[0]','F').replace('arguments[1]','A').replace(/^/,'')&&`return await window.electronAPI.server[${JSON.stringify(f)}](...${JSON.stringify(a)})`);
const text=()=>js('return document.body.innerText');
const shot=n2=>{n++;sh(`import -window root ${OUT}/${String(n).padStart(2,'0')}-${n2}.png`)};
async function wait(f,t,l,every=500){const end=Date.now()+t;let e;while(Date.now()<end){try{const v=await f();if(v)return v}catch(x){e=x}await sleep(every)}throw new Error(`timeout ${t/1000}s: ${l}${e?' ('+e.message+')':''}`)}
// visible button by accessible-ish name
const FIND=`const [name,scope,last]=arguments;const root=scope?[...document.querySelectorAll(scope)].pop():document;if(!root)return null;const norm=s=>(s||'').replace(/\\s+/g,' ').trim().toLowerCase();
const nm=b=>{if(b.getAttribute('aria-label'))return norm(b.getAttribute('aria-label'));const c=b.cloneNode(true);c.querySelectorAll('[aria-hidden=true]').forEach(x=>x.remove());return norm(c.textContent)};
const l=[...root.querySelectorAll('button,[role=button],[role=tab]')].filter(b=>b.getClientRects().length&&nm(b)===norm(name));return (last?l.pop():l[0])||null`;
const btn=(nm,scope=null,last=false)=>js(FIND,nm,scope,last);
async function elClick(el){const id=Object.values(el)[0];await wd('POST',S()+`/element/${id}/click`,{})}
async function click(nm,scope,last,t=10000){const el=await wait(()=>btn(nm,scope,last),t,`button "${nm}"`);try{await elClick(el)}catch(e){await sleep(600);await elClick(await btn(nm,scope,last)||el)}await sleep(400)}
async function type(css,v,{last=false,enter=false}={}){const el=await wait(()=>js(`const l=[...document.querySelectorAll(arguments[0])].filter(x=>x.getClientRects().length);return (arguments[1]?l.pop():l[0])||null`,css,last),10000,css);const id=Object.values(el)[0];await elClick(el);await wd('POST',S()+'/actions',{actions:[{type:'key',id:'k',actions:[{type:'keyDown',value:'\uE009'},{type:'keyDown',value:'a'},{type:'keyUp',value:'a'},{type:'keyUp',value:'\uE009'}]}]});await wd('POST',S()+`/element/${id}/value`,{text:v+(enter?'\uE007':'')})}
const toggle=(label,on)=>js(`const i=document.querySelector('input[aria-label="'+arguments[0]+'"]');if(!i)return null;if(i.checked!==arguments[1])i.click();return true`,label,on);
async function step(name,f){const t=Date.now();try{const r=await f();res.push(`PASS ${name}${r?' - '+r:''}`)}catch(e){res.push(`FAIL ${name} - ${e.message.replace(/\s+/g,' ')}`);shot('FAIL-'+name.replace(/\W+/g,'-').slice(0,40))}console.log(res[res.length-1]+` (${((Date.now()-t)/1000).toFixed(1)}s)`)}
let shim=fs.readFileSync(process.env.SHIM,'utf8');shim=shim.slice(0,shim.indexOf('// Web links go to'))+'})();';
const inject=()=>js(shim+";window.__errs=[];addEventListener('securitypolicyviolation',e=>__errs.push('CSP '+e.violatedDirective+' '+e.blockedURI));addEventListener('error',e=>__errs.push('ERR '+e.message));addEventListener('unhandledrejection',e=>__errs.push('REJ '+e.reason));const oe=console.error;console.error=(...a)=>{__errs.push('CE '+a.map(String).join(' ').slice(0,300));oe(...a)}");
const launch=async()=>{const v=await wd('POST','/session',{capabilities:{alwaysMatch:{'webkitgtk:browserOptions':{binary:APP,args:[]}}}});sid=v.sessionId;await wd('POST',S()+'/timeouts',{script:120000});await wait(()=>js('return document.readyState==="complete"&&!!window.__TAURI__&&document.body.innerText.length>5'),30000,'page');await inject()};
const server=async()=>((await api('listServers'))||[]).find(s=>s.name===NAME||s.id===NAME||s.displayName===NAME);
const port=()=>new Promise(r=>{const s=net.connect({port:PORT,host:'127.0.0.1',timeout:2000});const e=v=>(s.destroy(),r(v));s.once('connect',()=>e(true));s.once('error',()=>e(false));s.once('timeout',()=>e(false))});
const win=()=>sh(`for w in $(xdotool search --onlyvisible --name '^Nodexity$'); do xdotool getwindowgeometry --shell $w | grep -qE '^WIDTH=[0-9]{4}$' && echo $w; done | tail -1`);
const appPids=()=>sh(`pgrep -x nodexity`).split('\n').filter(Boolean);
const dir=()=>path.join(DATA,'servers',NAME);
const list=async(f,k)=>{const r=await api(f,NAME);return Array.isArray(r)?r:(r&&r[k])||[]};
const esc=async()=>{};
const openDetail=async()=>{if(await btn('← BACK')||await btn('BACK'))return;await click('SERVERS').catch(()=>{});const el=await wait(()=>js(`return [...document.querySelectorAll('h1,h2,h3,button,div,span,p')].filter(e=>e.getClientRects().length&&e.textContent.trim()===arguments[0]).pop()||null`,NAME),10000,'server card');await elClick(el);await sleep(800)};
async function startIt(label){await openDetail();await click('Start server');await click('Console');await wait(async()=>(await text()).includes('Done ('),240000,'Done ( in console',2000);await wait(async()=>(await server()).status==='RUNNING',30000,'status RUNNING');if(!await wait(port,20000,'port'))throw new Error('port closed');await sleep(6000);const st=(await server()).status;if(st!=='RUNNING')throw new Error('status became '+st);return 'RUNNING held, port open'}
async function stopIt(){await openDetail();await click('STOP');await wait(async()=>(await server()).status==='STOPPED',90000,'STOPPED',1000);await wait(async()=>!(await port()),15000,'port free')}
const goTab=async n=>{if(!await btn(n)){await click('Advanced');await sleep(600)}await click(n);await sleep(600)};
const cmd=async c=>type('input[placeholder^="Enter command for"],textarea[placeholder^="Enter command for"]',c,{enter:true});

const mouse=async el=>{const r=await js('const q=arguments[0].getBoundingClientRect();return [q.left+q.width/2,q.top+q.height/2]',el);const g=sh('xdotool getwindowgeometry --shell '+win());const X=+/^X=(\d+)/m.exec(g)[1],Y=+/^Y=(\d+)/m.exec(g)[1];sh('xdotool mousemove '+Math.round(X+r[0])+' '+Math.round(Y+r[1])+' sleep 0.3 click 1')};
const rect=async()=>{const o=await js("const e=document.querySelector('.app-confirm-dialog');const q=e.getBoundingClientRect(),c=e.querySelector('.system-card').getBoundingClientRect();return {pos:getComputedStyle(e).position,top:q.top,h:q.height,cardTop:Math.round(c.top),cardBottom:Math.round(c.bottom),inner:innerHeight}");if(o.cardTop<0||o.cardBottom>o.inner)throw new Error('off screen '+JSON.stringify(o));return JSON.stringify(o)};


const cfg=()=>JSON.parse(fs.readFileSync(path.join(DATA,'servers.json'),'utf8'));
const log=()=>{try{return fs.readFileSync(path.join(cfg()[NAME].path,'logs','latest.log'),'utf8')}catch{return ''}};
const env=(p,f)=>{try{return fs.readFileSync(`/proc/${p}/${f}`,'utf8').split('\0')}catch{return []}};
// only the app that carries this run's throwaway data folder
const mine=()=>appPids().filter(p=>env(p,'environ').includes('NODEXITY_DATA_DIR='+DATA));
const alive=p=>{const s=env(p,'status').join('');return !!s&&!/^State:\s+Z/m.test(s)};
const end=async()=>{try{await wd('DELETE',S())}catch{}for(const p of mine())sh('kill '+p);await sleep(2000)};
let java;
await step('Set up and start Paper',async()=>{await launch();await jsa("await window.__TAURI__.core.invoke('complete_setup',{});await window.__TAURI__.core.invoke('save_app_settings',{settings:{autoUpdateCheck:false,showBootSequence:false}})");await end();await launch();
 const c=await api('createServer',NAME,'paper',VER,1,PORT);if(c&&c.success===false)throw new Error('create: '+c.error);
 const pf=path.join(cfg()[NAME].path,'server.properties');const old=fs.existsSync(pf)?fs.readFileSync(pf,'utf8').split('\n').filter(l=>l&&!l.startsWith('server-ip=')):['server-port='+PORT];fs.writeFileSync(pf,old.concat('server-ip=127.0.0.1','').join('\n'));
 const r=await api('startServer',NAME,1);if(r&&r.success===false)throw new Error('start: '+r.error);
 await wait(()=>log().includes('Done ('),420000,'Done (',2000);await wait(port,30000,'port');java=cfg()[NAME].pid;return 'java pid '+java});
await step('Force-end the app, server keeps running',async()=>{const p=mine();if(p.length!==1)throw new Error('app pids '+p);sh('kill -9 '+p[0]);await sleep(5000);try{await wd('DELETE',S())}catch{}
 if(mine().length)throw new Error('app still there');if(!alive(java))throw new Error('java gone with the app');if(log().includes('Stopping server'))throw new Error('server already stopping');return 'app '+p[0]+' killed, java '+java+' alive'});
await step('Relaunch shows RUNNING',async()=>{await launch();await sleep(4000);await openDetail();const s=await server();shot('relaunched');if(s.status!=='RUNNING')throw new Error('status '+s.status);await wait(()=>btn('STOP'),10000,'Stop button');return 'status RUNNING, Stop button shown'});
await step('Stop saves and ends the server',async()=>{const before=log().length,t=Date.now();await click('STOP');await wait(()=>!alive(java),120000,'java gone',200);const took=((Date.now()-t)/1000).toFixed(1);await wait(async()=>(await server()).status==='STOPPED',30000,'STOPPED',500);await wait(async()=>!(await port()),15000,'port free');shot('stopped');
 const after=log().slice(before);console.log(after);for(const w of ['Stopping server','Saving worlds'])if(!after.includes(w))throw new Error('log lacks '+w);return 'java gone after '+took+' s, STOPPED, log has "Stopping server" and "Saving worlds"'});
await end();
console.log('=== SUMMARY');fs.writeFileSync(OUT+'/results.txt',res.join('\n'));
