// Linux: the screen shown when servers.json cannot be read. Started by ui-test.sh.
import zlib from 'zlib';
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


const F=path.join(DATA,'servers.json'),ROOT=dir();
const good=JSON.stringify({_setupComplete:true,_appSettings:{serversDirectory:path.join(DATA,'servers'),autoBackup:false,showBootSequence:false,autoUpdateCheck:false},[NAME]:{name:NAME,path:ROOT,serverType:'paper',version:VER,ramGB:1,status:'STOPPED',port:PORT,jarFile:'server.jar'}});
fs.mkdirSync(ROOT,{recursive:true});fs.writeFileSync(path.join(ROOT,'server.properties'),'server-port=25597\n');
fs.writeFileSync(path.join(ROOT,'server.jar'),'x');
const tree=()=>sh('cd '+DATA+' && find servers -type f -exec md5sum {} + | sort');
const gone=async()=>wait(()=>!appPids().length,15000,'app closed',200);
const end=async()=>{try{await wd('DELETE',S())}catch{}sh('pkill -x nodexity');await sleep(1500)};
const cases={'invalid JSON':'{"a": broken','cut off in the middle':good.slice(0,150),'empty file':'','a list instead of an object':'[1,2]','not text':Buffer.from([0xff,0xfe,0x80,0x00,0x41]),'a folder in its place':null};
for(const [name,content] of Object.entries(cases))await step('Damaged: '+name,async()=>{fs.rmSync(F,{recursive:true,force:true});if(content===null)fs.mkdirSync(F);else fs.writeFileSync(F,content);const before=tree();await launch();await wait(async()=>/cannot read its data file/i.test(await text()),20000,'screen: '+(await text()).slice(0,200));await sleep(1500);shot(name.replace(/\W+/g,'-'));const t=await text();const why=t.split('\n').find(l=>l.includes('servers.json'));if(!why||/FIRST-TIME SETUP|Your servers|Create server/i.test(t))throw new Error(t.slice(0,300));
 // things the app does by itself or that a save would do must not replace the file
 const tries=[];for(const [c,a] of [['save_app_settings',{settings:{defaultRAM:2}}],['complete_setup',{}]]){const r=await jsa('try{return JSON.stringify(await window.__TAURI__.core.invoke('+JSON.stringify(c)+','+JSON.stringify(a)+'))}catch(e){return "error: "+(e.message||e)}');tries.push(c+' -> '+String(r).slice(0,90))}
 await sleep(1500);if(content!==null&&!fs.readFileSync(F).equals(Buffer.from(content)))throw new Error('FILE CHANGED '+tries.join('; '));if(tree()!==before)throw new Error('server files changed');
 await js("setTimeout(()=>document.querySelector('[aria-label=\"Close window\"]').click(),50)");await gone();if(content!==null&&!fs.readFileSync(F).equals(Buffer.from(content)))throw new Error('FILE CHANGED on close');await end();return why.slice(0,200)+' | '+tries.join('; ')+' | closes, file unchanged, data folder: '+fs.readdirSync(DATA).join()});
await step('Damaged: SIGTERM closes it, window buttons work',async()=>{fs.rmSync(F,{recursive:true,force:true});fs.writeFileSync(F,'{');await launch();await wait(async()=>/cannot read its data file/i.test(await text()),20000,'screen');const a=sh('xdotool getwindowgeometry '+win());await js("document.querySelector('[aria-label=\"Maximize window\"]')?.click()");await sleep(1000);const b=sh('xdotool getwindowgeometry '+win());shot('maximized');sh('pkill -TERM -x nodexity');await gone();await end();return 'maximize changed size '+(a!==b)});
await end();
await step('Repaired file: the app works again with its server',async()=>{fs.writeFileSync(F,good);await launch();await wait(async()=>(await text()).includes(NAME),20000,'server shown');const t=await text();if(/cannot read/i.test(t))throw new Error('still shown');shot('repaired');await end()});
await end();
await step('No file: first-time setup',async()=>{fs.rmSync(F,{force:true});await launch();await wait(async()=>/FIRST-TIME SETUP|Welcome to Nodexity|CONTINUE/i.test(await text()),30000,'setup');const t=await text();if(/cannot read/i.test(t))throw new Error('problem shown');await end()});
console.log('=== SUMMARY');fs.writeFileSync(OUT+'/results.txt',res.join('\n'));
