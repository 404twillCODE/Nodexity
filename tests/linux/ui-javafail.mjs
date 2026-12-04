// Linux: Java downloads that are cut, stalled, unticked or interrupted by closing the app. Run javafail-test.sh.
import http from 'http';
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

// ---- A proxy of our own between the app and the internet, to cut, stall or slow its downloads.
let mode='pass',rate=0;const socks=new Set(),hosts=new Set();
const proxy=http.createServer();
proxy.on('connect',(req,client,head)=>{if(mode==='refuse'){client.destroy();return}const [h,p]=req.url.split(':');hosts.add(h);const up=net.connect(+p,h,()=>{client.write('HTTP/1.1 200 Connection established\r\n\r\n');if(head.length)up.write(head)});
 socks.add(client);socks.add(up);client.pipe(up);
 up.on('data',d=>{if(mode==='stall'){up.pause();return}client.write(d);if(mode==='slow'){up.pause();setTimeout(()=>up.resume(),d.length/rate*1000)}});
 up.on('end',()=>client.end());const gone=()=>{up.destroy();client.destroy();socks.delete(up);socks.delete(client)};up.on('error',gone);client.on('error',gone);client.on('close',gone)});
await new Promise(r=>proxy.listen(18080,'127.0.0.1',r));
const cut=()=>{mode='refuse';for(const s of socks)s.destroy();socks.clear()};
const slow=mb=>{mode='slow';rate=mb*1048576};
const RT=path.join(DATA,'runtimes');
const folders=()=>{try{return fs.readdirSync(RT).sort()}catch{return []}};
const runs=m=>sh(RT+'/java-'+m+'/bin/java -version 2>&1');
const sound=()=>{for(const f of folders()){const m=/^java-(\d+)$/.exec(f);if(m&&!/version/.test(runs(m[1])))throw new Error(f+' does not run')}return folders().join(' ')||'none'};
const rows=()=>js("return [...document.querySelectorAll('.java-row')].map(r=>r.querySelector('strong').innerText+(r.querySelector('input').checked?' [x] ':' [ ] ')+r.querySelector('.java-detail').innerText)");
const button=()=>js("return document.querySelector('.java-actions button').innerText");
const canContinue=()=>js("const b=document.querySelector('.scan-continue');return !!b&&!b.disabled");
const press=n=>js("[...document.querySelectorAll('.java-actions button')].find(b=>b.innerText.trim().toLowerCase().startsWith(arguments[0])).click()",n);
const untick=m=>js("[...document.querySelectorAll('.java-row')].find(r=>r.querySelector('strong').innerText==='Java '+arguments[0]).querySelector('input').click()",m);
const ready=()=>wait(async()=>(await rows()).length===4&&!/downloading|checking/i.test(await button()),180000,'four rows',1000);
const part=m=>{try{return fs.statSync(path.join(RT,'.downloading-'+m,'download')).size}catch{return 0}};
const toasts=()=>js("return [...document.querySelectorAll('.app-toast')].map(t=>t.innerText.replace(/\\s+/g,' ')).join(' | ')");
const finished=()=>wait(async()=>!/downloading/i.test(await button()),900000,'download ends',1000);
const end=async()=>{try{await wd('DELETE',S())}catch{}sh('pkill -x nodexity');await sleep(2500)};

await step('No system Java is visible',async()=>{if(sh('java -version 2>&1; true').includes('version'))throw new Error('java still runs');return 'hidden'});
await step('Untick Java 8',async()=>{await launch();await ready();const a=await button();await untick(8);await sleep(500);const b=await button();return a+' -> '+b+' | '+(await rows())[0]});
await step('Network cut during Java 17',async()=>{slow(6);await press('download');await wait(()=>part(17)>3e6,120000,'17 under way',200);cut();await finished();await sleep(1000);shot('cut');const r=await rows(),t=await toasts(),f=folders();if(f.some(x=>/downloading/.test(x))||f.includes('java-17')||f.includes('java-8'))throw new Error('left: '+f);return r.join(' / ')+' | folders: '+(f.join(' ')||'none')+' | continue '+await canContinue()+' | toast: '+t.slice(0,120)});
await step('"Check again" while still offline',async()=>{await press('check again');await sleep(25000);shot('offline-check');const r=await rows();return (r.join(' / ')||await js("return document.querySelector('.java-downloads').innerText.slice(0,160)"))});
await step('Retry after the network is back (8 still unticked)',async()=>{mode='pass';await press('check again');await ready();const before=await rows(),b=await button();await press('download');await sleep(1500);await finished();await sleep(1500);shot('retried');const f=folders();sound();if(f.join(' ')!=='java-17 java-21 java-25')throw new Error('folders '+f+' rows '+await rows());return 'offered '+b+' ('+before[0]+') ; folders '+f.join(' ')+' ; continue '+await canContinue()});
await end();fs.rmSync(RT,{recursive:true,force:true});

await step('App killed during a download, then reopened',async()=>{await launch();await ready();slow(3);await press('download');await wait(()=>part(17)>3e6,180000,'17 under way',200);sh('pkill -KILL -x nodexity');try{await wd('DELETE',S())}catch{}await sleep(2500);const left=folders(),size=part(17);mode='pass';await launch();await ready();await sleep(1000);const after=folders(),r=await rows();shot('reopened');if(after.some(x=>/downloading/.test(x)))throw new Error('left after reopening '+after);if(after.includes('java-17')||/downloaded/i.test(r[1]))throw new Error('half download used '+r);return 'left behind: '+left.join(' ')+' ('+size+' bytes) ; after reopening: '+after.join(' ')+' ; '+r.join(' / ')+' ; button '+await button()});
await step('Retry after that',async()=>{await press('download');await sleep(1500);await finished();sound();const f=folders();if(f.length!==4)throw new Error('folders '+f);return f.join(' ')});
await end();fs.rmSync(RT,{recursive:true,force:true});

await step('App killed while unpacking',async()=>{await launch();await ready();for(const m of [17,21,25])await untick(m);await press('download');await wait(()=>fs.existsSync(path.join(RT,'.downloading-8','unpacked')),180000,'unpacking',5);sh('pkill -KILL -x nodexity');try{await wd('DELETE',S())}catch{}await sleep(2500);const left=folders();await launch();await ready();const after=folders(),r=await rows();sound();if(after.includes('java-8')&&!left.includes('java-8'))throw new Error('appeared '+after);await end();return 'left behind: '+left.join(' ')+' ; after reopening: '+(after.join(' ')||'none')+' ; '+r[0]});
fs.rmSync(RT,{recursive:true,force:true});

await step('Window closed with the title bar button during a download',async()=>{await launch();await ready();slow(3);await press('download');await wait(()=>part(8)>3e6,180000,'8 under way',200);await js("document.querySelector('button[aria-label=\"Close window\"]').click()").catch(()=>{});await sleep(5000);const alive=sh('pgrep -x nodexity')!=='';const left=folders();await end();mode='pass';await launch();await ready();const after=folders(),r=await rows();if(after.some(x=>/downloading|java-/.test(x)))throw new Error('after reopening '+after);await press('download');await sleep(1500);await finished();sound();const f=folders();await end();if(f.length!==4)throw new Error('retry gave '+f);return 'process '+(alive?'STILL RUNNING':'ended')+' after close ; left '+left.join(' ')+' ; reopened: '+r[0]+' ; retry: '+f.join(' ')});
fs.rmSync(RT,{recursive:true,force:true});

const downloading=async()=>/downloading/i.test(await button());
const stopShown=()=>js("return [...document.querySelectorAll('.java-actions button')].some(b=>b.innerText.trim().toLowerCase().startsWith('stop'))");
const clean=()=>{const f=folders();if(f.some(x=>/downloading|java-/.test(x)))throw new Error('left: '+f)};
await step('A silent connection is given up on by itself',async()=>{await launch();await ready();for(const m of [17,21,25])await untick(m);slow(3);await press('download');await wait(()=>part(8)>3e6,180000,'8 under way',200);mode='stall';const t=Date.now();await wait(async()=>!(await downloading()),150000,'gives up',1000);const secs=Math.round((Date.now()-t)/1000);await sleep(1500);shot('stalled');const r=await rows();clean();if(!/stopped arriving/.test(r[0]))throw new Error('row '+r[0]);if(secs<50||secs>90)throw new Error('took '+secs);if(await stopShown())throw new Error('Stop still shown');return 'gave up after '+secs+' s: '+r[0]});
await step('Retry after the stall',async()=>{mode='pass';for(const s of socks)s.destroy();await press('download');await sleep(1500);await finished();await sleep(1000);sound();const f=folders();if(f.join(' ')!=='java-8')throw new Error('folders '+f);return f.join(' ')});
await end();fs.rmSync(RT,{recursive:true,force:true});

await step('Stop download while data is arriving',async()=>{await launch();await ready();if(await stopShown())throw new Error('Stop shown before any download');slow(3);await press('download');await wait(()=>part(8)>3e6,180000,'8 under way',200);shot('stop-button');const t=Date.now();await press('stop');await wait(async()=>!(await downloading()),20000,'stops',200);const ms=Date.now()-t;await sleep(1500);shot('stopped');const r=await rows();clean();if(await stopShown())throw new Error('Stop still shown');return 'stopped in '+ms+' ms: '+r.join(' / ')+' ; continue '+await canContinue()});
await step('"Check again" clears the row errors',async()=>{mode='pass';await press('check again');await ready();const r=await rows();shot('checked');if(r.some(x=>/stopped|failed|disconnected/i.test(x)))throw new Error(r.join(' / '));return r.join(' / ')});
await step('Stop download while the connection is silent',async()=>{slow(3);await press('download');await wait(()=>part(8)>3e6,180000,'8 under way',200);mode='stall';await sleep(5000);const t=Date.now();await press('stop');await wait(async()=>!(await downloading()),20000,'stops',200);const ms=Date.now()-t;clean();return 'stopped in '+ms+' ms'});
await step('Download all four after stopping',async()=>{mode='pass';for(const s of socks)s.destroy();await press('download');await sleep(1500);await finished();await sleep(1000);sound();const f=folders();if(f.length!==4)throw new Error('folders '+f+' '+await rows());return f.join(' ')});
await end();fs.rmSync(RT,{recursive:true,force:true});
await step('"Check again" clears a network error once back online',async()=>{await launch();await ready();slow(6);await press('download');await wait(()=>part(8)>3e6,180000,'8 under way',200);cut();await finished();await sleep(1000);const before=(await rows())[0];mode='pass';await press('check again');await ready();const r=await rows();if(!/failed/i.test(before))throw new Error('no error to clear: '+before);if(r.some(x=>/failed|disconnected/i.test(x)))throw new Error(r.join(' / '));return 'before: '+before+' ; after: '+r[0]});
await end();
console.log('hosts used through the proxy: '+[...hosts].join(' '));
proxy.close();for(const s of socks)s.destroy();
console.log('=== SUMMARY');fs.writeFileSync(OUT+'/results.txt',res.join('\n'));
process.exit(0);
