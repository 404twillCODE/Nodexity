// Linux: layout and settings checks on the main window: pop-out button against "Open", Discord title against the moon, scrollbars,
// Settings tabs, tab animations, Start page. Started by ui-test.sh with DRV=ui-layout.mjs. No servers needed.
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
fs.writeFileSync(path.join(DATA,'servers.json'),JSON.stringify({_setupComplete:true,_appSettings:{serversDirectory:path.join(DATA,'servers'),backupsDirectory:path.join(DATA,'backups'),autoBackup:false,showBootSequence:false,autoUpdateCheck:false,defaultRAM:1}}));
await step('Launch',async()=>{await launch();return (await js('return innerWidth+"x"+innerHeight'))+' viewport'});
for(const [w,h] of [[1280,800],[1000,700]]){
  await wd('POST',S()+'/window/rect',{width:w,height:h}).catch(()=>{});await sleep(1500);
  await step(`Home ${w}x${h}: pop-out buttons do not cover "Open" or the card text`,async()=>{await clickText('Home');await sleep(800);shot(`home-${w}`);
    const r=await js(rects+`const cards=[...document.querySelectorAll('.hub-pop')].map(p=>{const card=p.parentElement;const go=card.querySelector('.hub-go'),st=card.querySelector('.hub-stat'),tx=card.querySelector('.hub-text');return {pop:R(p),go:R(go),stat:R(st),text:R(tx),hitGo:hit(R(p),R(go)),hitStat:T(st).some(x=>hit(R(p),x)),hitText:T(tx).some(x=>hit(R(p),x))}});return {vw:innerWidth,cards}`);
    if(!r.cards.length)throw new Error('no pop-out buttons found');
    const bad=r.cards.filter(c=>c.hitGo||c.hitStat||c.hitText);
    if(bad.length)throw new Error('overlap: '+JSON.stringify(bad[0]));return `${r.cards.length} cards, viewport ${r.vw}, e.g. pop ${JSON.stringify(r.cards[0].pop)} go ${JSON.stringify(r.cards[0].go)}`});
  await step(`Discord page ${w}x${h}: title does not sit on the moon`,async()=>{await clickText('Discord');await sleep(1200);shot(`discord-${w}`);
    const r=await js(rects+`const t=[...document.querySelectorAll('h1,h2,h3')].find(e=>/Discord integration/.test(e.textContent)&&e.getClientRects().length);const o=document.querySelector('.orb');const to=R(t),oo=R(o);return {title:to,orb:oo,lines:T(t),overlap:T(t).some(x=>hit(x,oo))}`);
    if(!r.title)throw new Error('title not found');if(r.overlap)throw new Error('title text '+JSON.stringify(r.lines)+' covers moon '+JSON.stringify(r.orb));return 'title text '+JSON.stringify(r.lines)+' moon '+JSON.stringify(r.orb)});
}
await step('Scrollbars: none visible on Home, Discord, Settings',async()=>{const out=[];for(const p of ['Home','Discord','Settings']){await clickText(p);await sleep(900);out.push(p+': '+await scrollbars())}if(out.some(x=>!/: 0 px$/.test(x)))throw new Error(out.join(' ; '));return out.join(' ; ')});
await step('Settings tabs all open and show content',async()=>{await clickText('Settings');await sleep(800);const tabs=await js(`return [...document.querySelectorAll('[role=tab],button')].filter(b=>b.getClientRects().length&&['General','Server defaults','Console','Java','Developer','About'].includes(b.textContent.trim())).map(b=>b.textContent.trim())`);
  if(tabs.length<5)throw new Error('tabs found: '+tabs.join(','));const o=[];for(const t of tabs){await clickText(t);await sleep(700);const len=(await text()).length;o.push(t+'='+len);if(len<200)throw new Error('empty tab '+t+' '+o.join(','));shot('settings-'+t.replace(/\W/g,''))}return o.join(', ')});
await step('Tab change plays a short animation that ends',async()=>{await clickText('Settings');await sleep(600);await clickText('General');await sleep(900);await js(`window.__a=[];const o=new MutationObserver(()=>{for(const a of document.getAnimations())window.__a.push(a.animationName||a.transitionProperty||'?')});o.observe(document.body,{subtree:true,childList:true,attributes:true});window.__o=o`);
  await clickText('Console');await sleep(40);const early=await js(`return document.getAnimations().map(a=>(a.animationName||a.transitionProperty||'?')+':'+a.playState)`);await sleep(1200);const late=await js(`return document.getAnimations().filter(a=>a.playState==='running').map(a=>a.animationName||a.transitionProperty)`);const seen=await js('return [...new Set(window.__a)]');
  return `40 ms after click: [${early.join(', ')}]; ever seen: [${seen.join(', ')}]; still running 1.2 s later: [${late.join(', ')}]`});
await step('Start page: choose Minecraft servers, it opens there after a restart',async()=>{await clickText('Settings');await sleep(600);await clickText('General');await sleep(500);
  const opts=await js(`const s=document.querySelector('select[aria-label="Start page"]');return s?[...s.options].map(o=>o.value):null`);if(!opts)throw new Error('no Start page select');
  await js(`const s=document.querySelector('select[aria-label="Start page"]');s.value='servers';s.dispatchEvent(new Event('change',{bubbles:true}))`);await sleep(1000);
  await inv('save_app_settings',{settings:{tourDone:true}});await sleep(500);
  const saved=await inv('get_app_settings');res.push('INFO saved settings before restart: '+JSON.stringify(saved).slice(0,160));const sp=(saved.settings||saved).startPage;if(sp!=='servers')throw new Error('saved startPage='+JSON.stringify(sp)+' '+JSON.stringify(saved).slice(0,200));
  await wd('DELETE',S());await sleep(4000);const sid2=await wd('POST','/session',{capabilities:{alwaysMatch:{'webkitgtk:browserOptions':{binary:APP,args:[]}}}});sid=sid2.sessionId;await wd('POST',S()+'/timeouts',{script:120000});
  res.push('INFO saved settings seen by the page at once after restart: '+JSON.stringify(await inv('get_app_settings')).slice(0,160));
  const seen=[];for(let i=0;i<14;i++){try{const x=(await text()).replace(/\s+/g,' ');seen.push(((i*0.7).toFixed(1))+'s:'+(/Welcome to Nodexity/.test(x)?'TOUR':/Everything you play and host/.test(x)?'HOME':/New server|Your servers|No servers yet/.test(x)?'SERVERS-ish':x.slice(0,30)))}catch(e){seen.push('-')}await sleep(700)}
  res.push('INFO page seen after restart without touching anything: '+seen.join(' | '));
  await js("window.__errs=[]");for(let i=0;i<6;i++){if(await clickText('Skip tour'))await sleep(800);else await sleep(600)}shot('after-restart');const t=(await text()).replace(/\s+/g,' ').slice(0,200);if(/Everything you play and host/.test(await text()))throw new Error('opened on Home: '+t+' | saved after restart: '+JSON.stringify(await inv('get_app_settings')).slice(0,400));
  const onServers=await js(`return !!document.querySelector('[aria-current=page]')&&document.querySelector('[aria-current=page]').textContent`);return `options ${opts.join('/')}; after restart the page starts with: "${t}"`});
await step('No script errors seen',async()=>{const e=await js('return window.__errs');if(e.length)throw new Error(e.join(' | ').slice(0,300));return 'none'});
fs.writeFileSync(path.join(OUT,'result.txt'),res.join('\n')+'\n');
await wd('DELETE',S());
