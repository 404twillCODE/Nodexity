// Linux: ARK-only build check (AppImage built with --no-default-features --features ark): only ARK in the rail, Settings tabs for Minecraft/Java hidden, no errors. DRV=ui-ark.mjs ui-test.sh
import fs from 'fs'; import path from 'path'; import {execSync} from 'child_process';
const APP=process.env.APP, OUT=process.env.OUT, DATA=process.env.NODEXITY_DATA_DIR, WD='http://127.0.0.1:4555';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const sh=c=>{try{return execSync(c,{encoding:'utf8',stdio:['ignore','pipe','pipe']}).trim()}catch(e){return ''}};
async function wd(m,p,b){const r=await fetch(WD+p,{signal:AbortSignal.timeout(130000),method:m,body:b?JSON.stringify(b):undefined,headers:{'content-type':'application/json'}});const j=await r.json();if(j.value&&j.value.error)throw new Error(j.value.error+': '+j.value.message);return j.value}
let sid, n=0; const S=()=>'/session/'+sid;
const js=(s,...a)=>wd('POST',S()+'/execute/sync',{script:s,args:a});
const jsa=(s,...a)=>wd('POST',S()+'/execute/async',{script:`const cb=arguments[arguments.length-1];(async()=>{${s}})().then(v=>cb({v}),e=>cb({e:String(e&&e.message||e)}))`,args:a}).then(r=>{if(r.e)throw new Error(r.e);return r.v});
const inv=(c,a)=>jsa('return await window.__TAURI__.core.invoke(arguments[0],arguments[1])',c,a||{});
async function wait(f,t,l,every=400){const end=Date.now()+t;let e;while(Date.now()<end){try{const v=await f();if(v)return v}catch(x){e=x}await sleep(every)}throw new Error(`timeout ${t/1000}s: ${l}${e?' ('+e.message+')':''}`)}
const clickText=t=>js(`const want=arguments[0].toLowerCase();const c=[...document.querySelectorAll('button,[role=button],[role=tab],a')].filter(b=>b.getClientRects().length&&(b.getAttribute('aria-label')||b.textContent).replace(/\\s+/g,' ').trim().toLowerCase().includes(want));if(!c.length)return false;c[0].click();return true`,t);
const text=()=>js('return document.body.innerText');
const shot=l=>{n++;sh(`import -window root ${OUT}/${String(n).padStart(2,'0')}-${l}.png`)};
const res=[]; const step=async(name,f)=>{try{const r=await f();res.push('PASS '+name+(r?' - '+r:''))}catch(e){res.push('FAIL '+name+' - '+String(e.message).replace(/\s+/g,' ').slice(0,300));shot('FAIL')}console.log(res[res.length-1])};
const rects=`const R=e=>{if(!e)return null;const r=e.getBoundingClientRect();return {x:Math.round(r.x),y:Math.round(r.y),w:Math.round(r.width),h:Math.round(r.height),r:Math.round(r.right),b:Math.round(r.bottom)}};
const hit=(a,b)=>a&&b&&a.w>0&&b.w>0&&a.x<b.r&&b.x<a.r&&a.y<b.b&&b.y<a.b;
const T=e=>{if(!e)return [];const g=document.createRange();g.selectNodeContents(e);return [...g.getClientRects()].map(r=>({x:Math.round(r.x),y:Math.round(r.y),w:Math.round(r.width),h:Math.round(r.height),r:Math.round(r.right),b:Math.round(r.bottom)}))};`;
const scrollbars=()=>js(`let worst=0,where='';for(const e of document.querySelectorAll('*')){const s=getComputedStyle(e);if(/(auto|scroll)/.test(s.overflowY)&&e.scrollHeight>e.clientHeight+2&&e.getClientRects().length){const t=e.offsetWidth-e.clientWidth-parseFloat(s.borderLeftWidth||0)-parseFloat(s.borderRightWidth||0);if(t>worst){worst=t;where=e.tagName+'.'+String(e.className).slice(0,40)}}}return worst+' px'+(worst?' on '+where:'')`);
let launched=0;
const launch=async()=>{const v=await wd('POST','/session',{capabilities:{alwaysMatch:{'webkitgtk:browserOptions':{binary:APP,args:[]}}}});sid=v.sessionId;await wd('POST',S()+'/timeouts',{script:120000});await wait(()=>js('return document.readyState==="complete"&&!!window.__TAURI__&&document.body.innerText.length>5'),30000,'page');await js("window.__errs=[];addEventListener('error',e=>__errs.push('ERR '+e.message));addEventListener('unhandledrejection',e=>__errs.push('REJ '+e.reason))");launched++;
  for(let i=0;i<8;i++){await sleep(700);if(await clickText('Skip tour'))continue;break}};
fs.mkdirSync(DATA,{recursive:true});
fs.writeFileSync(path.join(DATA,'servers.json'),JSON.stringify({_setupComplete:true,_appSettings:{serversDirectory:path.join(DATA,'servers'),backupsDirectory:path.join(DATA,'backups'),autoBackup:false,showBootSequence:false,autoUpdateCheck:false,defaultRAM:1,tourDone:true}}));
await step('Launch',async()=>{await launch();return (await js('return innerWidth+"x"+innerHeight'))+' viewport'});
await clickText('Close');await sleep(600);
await step('Rail shows ARK and not Minecraft servers / Play',async()=>{await sleep(800);const t=await text();shot('rail');const rail=await js(`return [...document.querySelectorAll('button')].filter(b=>b.getClientRects().length).map(b=>(b.getAttribute('aria-label')||b.textContent||'').trim()).filter(Boolean)`);
  const bad=['Servers','Play'].filter(x=>rail.includes(x));if(bad.length)throw new Error('rail still has '+bad.join(',')+'; rail: '+rail.join('|'));if(!rail.some(x=>/ARK/.test(x)))throw new Error('no ARK item; rail: '+rail.join('|'));return 'rail: '+rail.join(' | ')});
await step('Settings opens; Minecraft-only tabs are hidden',async()=>{await clickText('Settings');await sleep(900);shot('settings');const tabs=await js(`return [...document.querySelectorAll('[role=tab],button')].filter(b=>b.getClientRects().length).map(b=>b.textContent.trim()).filter(x=>x&&x.length<30)`);
  const hidden=['Server defaults','Console','Java'];const shown=hidden.filter(x=>tabs.includes(x));if(shown.length)throw new Error('still visible: '+shown.join(',')+' among '+tabs.join('|'));if(!tabs.includes('General'))throw new Error('no General tab among '+tabs.join('|'));return 'buttons/tabs: '+tabs.join(' | ')});
await step('ARK page opens',async()=>{await clickText('ARK');await sleep(1200);shot('ark');const t=(await text()).replace(/\s+/g,' ');if(/1 OF [0-9]+/.test(t))throw new Error('tour is covering the page');if(!/Make your first ARK server|Your ARK servers/.test(t))throw new Error('ARK page text not found: '+t.slice(0,160));return t.slice(0,140)});
await step('No script errors seen',async()=>{const e=await js('return window.__errs||[]');if(e.length)throw new Error(e.join(' | ').slice(0,300));return 'none'});
fs.writeFileSync(path.join(OUT,'result.txt'),res.join('\n')+'\n');
await wd('DELETE',S());
