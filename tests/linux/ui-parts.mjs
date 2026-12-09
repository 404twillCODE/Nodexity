// Linux: part windows (Play, ARK, Minecraft servers). Drives the AppImage with WebKitWebDriver and xdotool. Started by ui-test.sh.
import fs from 'fs';
import {execSync} from 'child_process';
const APP=process.env.APP, OUT=process.env.OUT, WD='http://127.0.0.1:4555';
const sleep=ms=>new Promise(r=>setTimeout(r,ms)); let sid, n=0; const res=[];
const sh=c=>{try{return execSync(c,{encoding:'utf8',stdio:['ignore','pipe','pipe']}).trim()}catch(e){return ''}};
async function wd(m,p,b){const r=await fetch(WD+p,{signal:AbortSignal.timeout(130000),method:m,body:b?JSON.stringify(b):undefined,headers:{'content-type':'application/json'}});const j=await r.json();if(j.value&&j.value.error)throw new Error(j.value.error+': '+String(j.value.message).slice(0,200));return j.value}
const S=()=>'/session/'+sid;
const js=(s,...a)=>wd('POST',S()+'/execute/sync',{script:s,args:a});
const jsa=(s,...a)=>wd('POST',S()+'/execute/async',{script:`const cb=arguments[arguments.length-1];(async()=>{${s}})().then(v=>cb({v}),e=>cb({e:String(e&&e.message||e)}))`,args:a}).then(r=>{if(r.e)throw new Error(r.e);return r.v});
const text=()=>js('return document.body.innerText');
const shot=n2=>{n++;sh(`import -window root ${OUT}/${String(n).padStart(2,'0')}-${n2}.png`)};
async function wait(f,t,l,every=500){const end=Date.now()+t;let e;while(Date.now()<end){try{const v=await f();if(v)return v}catch(x){e=x}await sleep(every)}throw new Error(`timeout ${t/1000}s: ${l}${e?' ('+e.message+')':''}`)}
const FIND=`const [name,scope,last]=arguments;const root=scope?[...document.querySelectorAll(scope)].pop():document;if(!root)return null;const norm=s=>(s||'').replace(/\\s+/g,' ').trim().toLowerCase();
const nm=b=>{if(b.getAttribute('aria-label'))return norm(b.getAttribute('aria-label'));const c=b.cloneNode(true);c.querySelectorAll('[aria-hidden=true]').forEach(x=>x.remove());return norm(c.textContent)};
const l=[...root.querySelectorAll('button,[role=button],[role=tab]')].filter(b=>b.getClientRects().length&&nm(b)===norm(name));return (last?l.pop():l[0])||null`;
const btn=(nm,scope=null,last=false)=>js(FIND,nm,scope,last);
async function elClick(el){const id=Object.values(el)[0];await wd('POST',S()+`/element/${id}/click`,{})}
async function click(nm,scope,last,t=10000){const el=await wait(()=>btn(nm,scope,last),t,`button "${nm}"`);try{await elClick(el)}catch(e){await sleep(600);await elClick(await btn(nm,scope,last)||el)}await sleep(400)}
async function step(name,f){const t=Date.now();try{const r=await f();res.push(`PASS ${name}${r?' - '+r:''}`)}catch(e){res.push(`FAIL ${name} - ${e.message.replace(/\s+/g,' ')}`);shot('FAIL-'+name.replace(/\W+/g,'-').slice(0,40))}console.log(res[res.length-1]+` (${((Date.now()-t)/1000).toFixed(1)}s)`)}
let shim=fs.readFileSync(process.env.SHIM,'utf8');shim=shim.slice(0,shim.indexOf('// Web links go to'))+'})();';
const inject=()=>js(shim+";window.__errs=[];addEventListener('error',e=>__errs.push('ERR '+e.message));addEventListener('unhandledrejection',e=>__errs.push('REJ '+e.reason));");
const launch=async()=>{const v=await wd('POST','/session',{capabilities:{alwaysMatch:{'webkitgtk:browserOptions':{binary:APP,args:[]}}}});sid=v.sessionId;await wd('POST',S()+'/timeouts',{script:120000});await wait(()=>js('return document.readyState==="complete"&&!!window.__TAURI__&&document.body.innerText.length>5'),30000,'page');await inject()};
// Count the X windows with this exact title (a part window keeps its title in the window manager).
const winCount=title=>+(sh(`xdotool search --name '^${title}$' 2>/dev/null | wc -l`)||0);
const waitCount=(title,want,t=15000)=>wait(()=>winCount(title)>=want,t,`${want} window "${title}"`,300);
const invokePart=part=>jsa('return await window.__TAURI__.core.invoke("open_part_window",{part:arguments[0]})',part);
const intro=async()=>{for(let i=0;i<6;i++){await sleep(600);if(await btn('Skip tour')){await click('Skip tour');continue}break}};

const PARTS=[['play','Nodexity: Play'],['ark','Nodexity: ARK'],['minecraft','Nodexity: Minecraft servers']];
// Every X window on the display: id, title, geometry.
const wins=()=>sh(`for w in $(xdotool search --name . 2>/dev/null); do echo "$w|$(xdotool getwindowname $w 2>/dev/null)|$(xdotool getwindowgeometry $w 2>/dev/null | tr -s ' \n' ' ')"; done`).split('\n').filter(Boolean);
// Each WebDriver window handle: its page text and any errors seen since we attached the shim.
async function pages(){const main=await wd('GET',S()+'/window');const hs=await wd('GET',S()+'/window/handles');const out=[];for(const h of hs){await wd('POST',S()+'/window',{handle:h});let t='',errs=[];try{await inject();t=await js('return document.body?document.body.innerText:"<no body>"');errs=await js('return window.__errs||[]')}catch(e){t='ERR '+e.message}out.push({h,len:t.length,head:t.slice(0,160).replace(/\s+/g,' '),errs})}await wd('POST',S()+'/window',{handle:main});return {main,out}}
const partLog=[];

await step('Launch',async()=>{await launch();await intro();partLog.push('BEFORE any open: '+JSON.stringify(wins()))});
await step('Main window is still there',async()=>{const c=winCount('Nodexity');if(c<1)throw new Error('no main window');return 'windows titled Nodexity: '+c});
for(const [part,title] of PARTS){
  await step(`Part window: ${part} opens one window`,async()=>{
    const before=winCount(title);
    partLog.push(`[${part}] before open: ${JSON.stringify(wins())}`);
    await invokePart(part);
    await waitCount(title,before+1);
    await sleep(6000);
    shot('part-'+part+'-6s');
    partLog.push(`[${part}] 6 s after open: ${JSON.stringify(wins())}`);
    const c=winCount(title);
    const pg=await pages();
    partLog.push(`[${part}] webview handles: ${JSON.stringify(pg)}`);
    if(c!==before+1)throw new Error(`expected ${before+1}, found ${c}`);
    const texts=pg.out.map(x=>x.len);
    if(!texts.some(n=>n>20))throw new Error('no page text after 6 s, handles '+JSON.stringify(pg.out.map(x=>x.head)));
    return `"${title}" windows: ${c}; page text lengths ${texts.join(', ')}`;
  });
  await step(`Part window: ${part} second open does not duplicate`,async()=>{
    const before=winCount(title);
    await invokePart(part);
    await sleep(2500);
    const c=winCount(title);
    if(c!==before)throw new Error(`second open made ${c-before} more (${c} total)`);
    return `still ${c}`;
  });
}
await step('Part windows: all three open alongside the main window',async()=>{const m=winCount('Nodexity'),p=PARTS.map(([,t])=>winCount(t));if(p.some(x=>x!==1))throw new Error('counts '+p.join(','));return `main ${m}, parts ${p.join(', ')}`});
await step('Page errors',async()=>{const e=await js('return window.__errs.slice(0,8)');if(e.length)throw new Error(JSON.stringify(e))});
try{await wd('DELETE',S())}catch{}
console.log('\n=== WINDOWS\n'+partLog.join('\n'));
console.log('\n=== SUMMARY\n'+res.join('\n'));fs.writeFileSync(OUT+'/results.txt',res.join('\n')+'\n\n'+partLog.join('\n'));
