// shots.mjs <base> <sessionid> <outdir> [names…]: headless Chrome over DevTools,
// one fresh page per shot: set the viewport, open the Connections tab, run the
// scenario in the page, save a PNG and the in-page audit. Node 22+, no deps.
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [base, sid, outdir, ...only] = process.argv.slice(2);
mkdirSync(outdir, { recursive: true });
const prof = mkdtempSync(join(tmpdir(), 'cx-shots-'));
const chrome = spawn('google-chrome', ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${prof}`, '--no-first-run',
  '--no-default-browser-check', '--hide-scrollbars', '--force-color-profile=srgb', 'about:blank'], { stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let port;
for (let i = 0; i < 100 && !port; i++) {
  await sleep(100);
  const f = join(prof, 'DevToolsActivePort');
  if (existsSync(f)) port = readFileSync(f, 'utf8').split('\n')[0];
}
const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const ws = new WebSocket(targets.find((t) => t.type === 'page').webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener('open', r));
let seq = 0;
const pending = new Map();
const errors = [];
ws.addEventListener('message', (e) => {
  const m = JSON.parse(e.data);
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
  if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text);
  if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') errors.push(m.params.args.map((a) => a.value ?? a.description).join(' '));
  if (m.method === 'Log.entryAdded' && m.params.entry.level === 'error') errors.push(m.params.entry.text + ' ' + (m.params.entry.url || ''));
});
const send = (method, params = {}) => new Promise((r) => { const id = ++seq; pending.set(id, r); ws.send(JSON.stringify({ id, method, params })); });
await send('Runtime.enable'); await send('Log.enable'); await send('Page.enable'); await send('Network.enable');
await send('Network.setCookie', { name: 'sessionid', value: sid, url: base + '/' });

const HELP = `const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function waitFor(fn,ms=60000){const t=Date.now();while(Date.now()-t<ms){const v=fn();if(v)return v;await sleep(250);}throw new Error('timed out waiting');}
const set=(id,v)=>{const e=document.getElementById(id);e.value=v;e.dispatchEvent(new Event('input',{bubbles:true}));};
const startBtn=()=>[...document.querySelectorAll('.au-dlg .au-btn')].find(b=>b.textContent==='Start');
async function openForm(){(await waitFor(()=>document.querySelector('.au-cx-build'))).click();await waitFor(()=>document.getElementById('au-cx-service'));await sleep(700);}
function scripted(steps){window.__script={i:0,steps};window.__agConnectorsModel=async function(){const S=window.__script;const st=S.steps[S.i++]||{text:'(end)'};if(st.calls){const calls=st.calls.map((c,k)=>({id:'s'+S.i+k,name:c[0],arguments:JSON.stringify(c[1])}));return{kind:'tool_calls',tool_calls:calls,assistant_message:{role:'assistant',content:'',tool_calls:calls.map(c=>({id:c.id,type:'function',function:{name:c.name,arguments:c.arguments}}))}};}return{kind:'text',content:st.text,assistant_message:{role:'assistant',content:st.text}};};}
function audit(){const vw=innerWidth;const dlg=document.querySelector('.au-dlg[aria-labelledby="au-cx-dlg-t"]');const scope=dlg||document.querySelector('.au-cx');
 const r=e=>e.getBoundingClientRect();
 const ctl=[...scope.querySelectorAll('.au-btn:not(.au-btn-sm), input.au-in')].filter(e=>e.getClientRects().length).map(e=>Math.round(r(e).height));
 const overflow=[...scope.querySelectorAll('*')].filter(e=>e.getClientRects().length&&(r(e).right>vw+0.5||r(e).left<-0.5)).map(e=>e.className).slice(0,6);
 const clipped=[...scope.querySelectorAll('*')].filter(e=>e.scrollWidth>e.clientWidth+1&&getComputedStyle(e).overflowX==='visible'&&e.getClientRects().length).map(e=>e.className).slice(0,6);
 const unlabeled=[...scope.querySelectorAll('input,textarea,select')].filter(e=>e.getClientRects().length&&!e.getAttribute('aria-label')&&!(e.id&&document.querySelector('label[for="'+e.id+'"]'))&&!e.closest('label')).length;
 const hints=[...scope.querySelectorAll('.au-hint')].filter(e=>e.getClientRects().length).length;
 return {vw,docW:document.documentElement.scrollWidth,controlHeights:[...new Set(ctl)],overflow,clipped,unlabeled,hintsShown:hints,dialog:dlg?[Math.round(r(dlg).left),Math.round(r(dlg).right)]:null};}
`;
const PLAN = `[{calls:[['check_mcp',{service:'Demo Plan'}]]},{calls:[['propose_plan',{auth:'An API key in the X-Api-Key header.',credential:{name:'demo_plan',kind:'header',how_to_create:'Account > Developer > API keys, read-only scope.'},actions:[{name:'list_projects_for_the_current_workspace',does:'Lists every project in the workspace, newest first, with its owner and status',params:'base_url, api_key, limit',returns:'projects [{id, name, owner, status}]'},{name:'get_project',does:'Gets one project',params:'base_url, api_key, id',returns:'project'},{name:'archive_project',does:'Archives a project',params:'base_url, api_key, id',returns:'project'}]}]]},{text:'There is no MCP server for Demo Plan. Here is the plan; please confirm or decline it.'}]`;
const SCEN = {
  list: `await waitFor(()=>document.querySelector('.au-cx-build')); await sleep(400);`,
  form: `await openForm();`,
  'form-details': `await openForm(); document.querySelector('.au-dlg .au-details-in').click(); await sleep(300);`,
  'form-error': `await openForm(); startBtn().click(); await sleep(300);`,
  plan: (w) => `await openForm(); scripted(${PLAN}); set('au-cx-service','Plan ${w}'); set('au-cx-goal','Manage projects.'); startBtn().click(); await waitFor(()=>document.querySelector('.au-cx-plan')); await sleep(600); document.querySelector('.au-cx-plan').scrollIntoView({block:'center'}); await sleep(200);`,
  report: (w) => `await openForm(); const s=await (await fetch('http://127.0.0.1:34296/scripted-model.js?shots=1&lib=conn_shot_${w}')).text(); (0,eval)(s);
    set('au-cx-service','Shot ${w}'); set('au-cx-goal','List, read and create FakeSvc items.'); set('au-cx-docs','http://127.0.0.1:34296/docs'); startBtn().click();
    (await waitFor(()=>[...document.querySelectorAll('.au-cx-plan .au-btn')].find(b=>b.textContent==='Confirm plan'))).click();
    await waitFor(()=>document.querySelector('.au-cx-wide .au-dlg-status').textContent==='Finished', 180000); await sleep(600);
    const b=document.querySelector('.au-cx-wide .au-dlg-body'); b.scrollTop=b.scrollHeight; await sleep(200);`,
  zoom2: `document.body.style.zoom=2; await waitFor(()=>document.querySelector('.au-cx-build')); document.querySelector('.au-cx').scrollIntoView(); await sleep(400);`,
  'zoom2-form': `document.body.style.zoom=2; await openForm();`,
  'zoom2-page-dialog': `document.body.style.zoom=2; (await waitFor(()=>[...document.querySelectorAll('.au-btn')].find(b=>b.textContent.includes('Add server')))).click(); await sleep(900); const d=document.querySelector('.au-dlg'); window.__pd=[Math.round(d.getBoundingClientRect().left),Math.round(d.getBoundingClientRect().right)];`,
};
const PLANS = [
  ['list', 375], ['list', 768], ['list', 1440],
  ['form', 375], ['form', 768], ['form', 1440],
  ['form-details', 375], ['form-details', 1440], ['form-error', 1440],
  ['plan', 375], ['plan', 768], ['plan', 1440],
  ['report', 375], ['report', 1440],
  ['zoom2', 1440], ['zoom2-form', 1440], ['zoom2-page-dialog', 1440],
];
const results = {};
let n = 0;
for (const [name, w] of PLANS) {
  n++;
  if (only.length && !only.includes(name)) continue;
  await send('Emulation.setDeviceMetricsOverride', { width: w, height: w < 768 ? 812 : w < 1440 ? 1024 : 900, deviceScaleFactor: 1, mobile: w < 768 });
  errors.length = 0;
  await send('Page.navigate', { url: base + '/automations/index.html?shot=' + n + '#connections' });
  await sleep(2500);
  const code = typeof SCEN[name] === 'function' ? SCEN[name](w) : SCEN[name];
  const r = await send('Runtime.evaluate', { expression: `(async()=>{${HELP}\n${code}\nconst a=audit(); a.pageDialog=window.__pd||null; return a;})()`, awaitPromise: true, returnByValue: true, timeout: 240000 });
  const file = `${String(n).padStart(2, '0')}-${name}-${w}.png`;
  const shot = await send('Page.captureScreenshot', { format: 'png' });
  writeFileSync(join(outdir, file), Buffer.from(shot.result.data, 'base64'));
  results[file] = { audit: r.result?.result?.value ?? r.result?.exceptionDetails?.exception?.description ?? r, consoleErrors: [...errors] };
  console.log(file, JSON.stringify(results[file]));
}
writeFileSync(join(outdir, 'audit.json'), JSON.stringify(results, null, 1));
ws.close(); chrome.kill();
