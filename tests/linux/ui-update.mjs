// AppImage updates itself from a local feed. Cases: good update, bad checksum.
import fs from 'fs'; import path from 'path'; import http from 'http'; import crypto from 'crypto'; import {execSync} from 'child_process';
const APP=process.env.APP,OUT=process.env.OUT,DATA=process.env.NODEXITY_DATA_DIR,WD='http://127.0.0.1:4555';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));const sh=c=>{try{return execSync(c,{encoding:'utf8',stdio:['ignore','pipe','pipe']}).trim()}catch(e){return ''}};
const built=fs.readFileSync(APP),next=Buffer.concat([built,Buffer.from('newer-build')]);
const D=path.join(process.env.HOME,'bin');fs.mkdirSync(D,{recursive:true});const exe=path.join(D,'Nodexity-linux-x86_64.AppImage');
fs.mkdirSync(DATA,{recursive:true});let bad=false;
const srv=http.createServer((q,r)=>{const b='http://127.0.0.1:'+srv.address().port;if(q.url==='/latest')r.end(JSON.stringify({tag_name:'v9.9.9',assets:[{name:'Nodexity-linux-x86_64.AppImage',size:next.length,digest:'sha256:'+(bad?'0'.repeat(64):crypto.createHash('sha256').update(next).digest('hex')),browser_download_url:b+'/f'}]}));else r.end(next)});
await new Promise(r=>srv.listen(4556,'127.0.0.1',r));
let sid;async function wd(m,p,b){const r=await fetch(WD+p,{method:m,body:b?JSON.stringify(b):undefined});const j=await r.json();if(j.value&&j.value.error)throw new Error(j.value.message);return j.value}
const js=(x,...a)=>wd('POST','/session/'+sid+'/execute/sync',{script:x,args:a});const text=()=>js('return document.body.innerText');
const click=n=>js("const b=[...document.querySelectorAll('button')].filter(b=>!b.disabled&&b.innerText.trim().toLowerCase()===arguments[0]).pop();if(b)b.click();return !!b",n);
const waitText=async(n,t)=>{const e=Date.now()+t;while(Date.now()<e){if((await text()).includes(n))return;await sleep(400)}throw new Error('never saw '+n+' :: '+(await text()).slice(0,400))};
const pids=()=>sh('pgrep -x nodexity').split('\n').filter(Boolean);let n=0;const shot=x=>sh(`import -window root ${OUT}/u${++n}-${x}.png`);
const step=async(l,f)=>{try{const r=await f();console.log('PASS '+l+(r?' - '+r:''))}catch(e){console.log('FAIL '+l+' - '+e.message.replace(/\s+/g,' ').slice(0,500));shot('FAIL')}};
const fresh=()=>{fs.writeFileSync(exe,built);fs.chmodSync(exe,0o755);fs.rmSync(exe+'.old',{force:true});fs.rmSync(path.join(DATA,'last-version'),{force:true});fs.writeFileSync(path.join(DATA,'servers.json'),JSON.stringify({_setupComplete:true,_appSettings:{autoBackup:false,showBootSequence:false,serversDirectory:path.join(DATA,'servers')}}))};
const launch=async()=>{sid=(await wd('POST','/session',{capabilities:{alwaysMatch:{'webkitgtk:browserOptions':{binary:exe,args:[]}}}})).sessionId;for(let i=0;i<60;i++){if(await js('return document.body.innerText.length>5'))break;await sleep(500)}};
const stop=async()=>{try{await wd('DELETE','/session/'+sid)}catch{}sh('pkill -x nodexity');await sleep(2500)};
for(const mode of ['FUSE','extract-and-run']){
 if(mode==='FUSE')delete process.env.X;
 const fuse=mode==='FUSE';
 // WebKitWebDriver hands its own environment to the app, so the mode is picked by a wrapper
 const run=path.join(D,'run-'+mode+'.sh');fs.writeFileSync(run,'#!/bin/bash\n'+(fuse?'unset APPIMAGE_EXTRACT_AND_RUN':'export APPIMAGE_EXTRACT_AND_RUN=1')+'\nexport NODEXITY_UPDATE_FEED=http://127.0.0.1:4556/latest\nexec '+exe+' "$@"\n');fs.chmodSync(run,0o755);
 const L=async()=>{sid=(await wd('POST','/session',{capabilities:{alwaysMatch:{'webkitgtk:browserOptions':{binary:run,args:[]}}}})).sessionId;for(let i=0;i<60;i++){if(await js('return document.body.innerText.length>5'))break;await sleep(500)}};
 let ok=false;
 await step(mode+': starts, shows What\'s new once',async()=>{bad=true;fresh();await L();await waitText("What's new",15000);shot('whatsnew');await click('close');ok=true;const p=pids()[0];return 'APPIMAGE='+sh(`tr '\\0' '\\n' </proc/${p}/environ | grep -E '^(APPIMAGE|APPDIR)=' | tr '\\n' ' '`)});
 if(!ok){await stop();continue}
 await step(mode+': bad checksum is refused',async()=>{await waitText('Nodexity 9.9.9 is ready',25000);shot('offer');if(!await click('update now'))throw new Error('no UPDATE NOW: '+(await text()).slice(-200));await waitText('does not match',60000);shot('refused');if(!fs.readFileSync(exe).equals(built))throw new Error('file changed');const left=fs.readdirSync(D).filter(f=>/download|old/.test(f));return 'kept old file, leftovers: '+(left.join()||'none')});
 await stop();
 await step(mode+': good update replaces and restarts',async()=>{bad=false;await L();await waitText('Nodexity 9.9.9 is ready',25000);if((await text()).includes("What's new"))throw new Error("What's new repeated");const old=pids();await click('update now').catch(()=>{});const e=Date.now()+60000;while(Date.now()<e&&!(pids().length&&!pids().some(p=>old.includes(p))))await sleep(500);await sleep(18000);shot('after');const same=fs.readFileSync(exe).equals(next);const now=pids();const m='replaced '+same+', old pid gone '+!now.some(p=>old.includes(p))+', running '+now.length+', exec bit '+!!(fs.statSync(exe).mode&0o111)+', .old removed '+!fs.existsSync(exe+'.old')+', parent env APPIMAGE='+sh(`tr '\\0' '\\n' </proc/${now[0]}/environ | grep -E '^(APPIMAGE|APPDIR)=' | tr '\\n' ' '`);if(!same||!now.length||now.some(p=>old.includes(p)))throw new Error(m);return m});
 await stop();sh('pkill -9 -x nodexity');
 console.log(mode+' mounts left: '+sh('mount | grep -c .mount_Nodex'));
}
srv.close();process.exit(0);
