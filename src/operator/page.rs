// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub fn page_html() -> String {
    r#"<!DOCTYPE html>
<html lang="en"><head>
<meta charset="utf-8"/>
<title>Webizen AI Synth</title>
<link rel="icon" href="/operator/icon.png" type="image/png"/>
<link rel="apple-touch-icon" href="/operator/icon-256.png"/>
<style>
body{font:14px/1.45 system-ui,sans-serif;background:#0b1412;color:#d7eee6;margin:0;padding:24px;}
a{color:#7dd3fc} pre{background:#12211e;padding:12px;border-radius:8px;overflow:auto;max-height:50vh}
button{background:#142523;color:#e5f1ea;border:1px solid #2b4c46;border-radius:6px;padding:7px 12px;margin:0 8px 8px 0;cursor:pointer}
.brand{display:flex;align-items:center;gap:14px;margin-bottom:12px;}
.brand img.emblem{width:48px;height:48px}
.brand img.banner{width:280px;height:98px;border-radius:10px;border:1px solid #1e3330}
</style>
</head><body>
<div class="brand">
<img class="emblem" src="/operator/emblem.svg" alt="Webizen AI Synth"/>
<div>
<h1 style="margin:0">Webizen AI Synth</h1>
<p style="margin:4px 0 0 0;color:#8fb5a7">Operator workbench</p>
</div>
<img class="banner" src="/operator/banner.png" alt="Webizen AI Synth banner"/>
</div>
<p>Webizen AI Synth system tray (Windows / macOS / Linux) plus this page. Close hides to the emerald tray mark; right-click that icon for Show / Operator / Studio / Upgrade / Exit. Biosphere non-fiction requires sourced .q42 evidence before modelling. Encyclopedia: Ecopunk. The operator ticks due jobs every few seconds.</p>
<div id="live" style="display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:10px;margin:16px 0;"></div>
<p>
<button onclick="location.href='/'">Studio</button>
<button id="upgrade-btn" onclick="upgrade()" style="background:#134e4a;color:#99f6e4;border:1px solid #2dd4bf;">Upgrade</button>
<button onclick="refresh(true)">Check remote tags</button>
<button onclick="shutdown()" style="background:#2c1618;color:#fca5a5;border:1px solid #ef4444;">Exit</button>
<a href="https://github.com/mediaprophet/synth/releases">GitHub Releases</a>
</p>
<h2>Install / update</h2>
<p>Upgrade downloads the latest signed portable from GitHub Releases, verifies Ed25519 (<code>synth.release.sha256.v1</code>), and copies it next to this process as <code>synth.new.exe</code> (or the platform equivalent). It never overwrites a locked <code>synth.exe</code>. Prefer the signed installer for a first install. CLI: <code>synth update upgrade</code>, or <code>synth update verify --artifact FILE</code> then <code>synth update apply --artifact FILE</code>.</p>
<pre id="update">Ready.</pre>
<h2>GPU adapter &amp; backend selection</h2>
<p>Default is <strong>Discrete GPU only (Reject on-board Intel iGPU)</strong> with <strong>Vulkan</strong> so Synth never throttles or locks up an integrated GPU on hybrid machines. Persists to <code>.synth/gpu-config.json</code>. CLI: <code>synth gpu set --prefer discrete-only --backend vulkan</code>.</p>
<p>
<select id="gpu-pref" style="padding:7px;background:#12211e;color:#d7eee6;border:1px solid #2b4c46;border-radius:6px;margin-right:8px;">
<option value="discrete-only">Discrete GPU Only (Block Intel/On-board iGPU)</option>
<option value="discrete">Prefer Discrete GPU (Fallback to iGPU if none)</option>
<option value="integrated">Integrated / Low-Power GPU</option>
</select>
<select id="gpu-backend" style="padding:7px;background:#12211e;color:#d7eee6;border:1px solid #2b4c46;border-radius:6px;margin-right:8px;">
<option value="vulkan">Vulkan (Discrete GPU selection)</option>
<option value="cuda">CUDA (NVIDIA Native Compute + Vulkan Companion)</option>
<option value="dx12">DirectX 12 (Windows native)</option>
<option value="metal">Metal (macOS Apple Silicon)</option>
<option value="gl">OpenGL / GLES</option>
<option value="auto">Auto</option>
</select>
<input id="gpu-adapter-filter" type="text" placeholder="Optional adapter filter (e.g. RTX, NVIDIA)" style="width:240px;padding:7px;background:#12211e;color:#d7eee6;border:1px solid #2b4c46;border-radius:6px;margin-right:8px;"/>
<button onclick="saveGpuConfig()" style="background:#134e4a;color:#99f6e4;border:1px solid #2dd4bf;">Apply GPU Selection</button>
</p>
<pre id="gpu-status">loading…</pre>
<h2>Workspace output root &amp; garbage cleanup</h2>
<p>Keep heavy production outputs outside Git source directories (e.g. <code>C:\synth-output</code>). Persists to <code>~/.synth/workspace.json</code> with structured runs under <code>projects/&lt;project&gt;/runs/&lt;run-id&gt;/{artifacts,previews,receipts,scratch}</code> and protected <code>staged/</code> + <code>.synth/</code>. CLI: <code>synth workspace set-root C:\synth-output --sync-clients</code>, <code>synth workspace clean --apply</code>.</p>
<p>
<input id="ws-root" type="text" placeholder="C:\synth-output" style="width:320px;padding:7px;background:#12211e;color:#d7eee6;border:1px solid #2b4c46;border-radius:6px;margin-right:8px;"/>
<button onclick="saveWorkspaceRoot()" style="background:#134e4a;color:#99f6e4;border:1px solid #2dd4bf;">Set Output Root</button>
<button onclick="cleanWorkspace(false)">Dry-run Cleanup</button>
<button onclick="cleanWorkspace(true)" style="background:#3f2a14;color:#fde68a;border:1px solid #f59e0b;">Apply Cleanup</button>
</p>
<pre id="ws-status">loading…</pre>
<h2>Semantic bookmarks</h2>
<p>Paste an RDF dump, SPARQL endpoint, or landing-page URL. Keys go to <code>.synth/secrets.json</code> (gitignored), never GitHub.</p>
<p>
<input id="bm-url" type="url" placeholder="https://query.wikidata.org/sparql" style="width:min(520px,90%);padding:7px;background:#12211e;color:#d7eee6;border:1px solid #2b4c46;border-radius:6px"/>
<button onclick="addBookmark()">Bookmark URL</button>
</p>
<pre id="bookmarks">loading…</pre>
<h2>Jobs</h2>
<p>Download into <code>.synth/inbox</code> (staging), wrap PROV/DCT/DCAT, compile Turtle to <code>.q42</code>. One-shot unless you set an interval. Scheduler runs in this operator process.</p>
<p>
<input id="job-url" type="url" placeholder="https://w3id.org/tern/ontologies/tern.ttl" style="width:min(520px,90%);padding:7px;background:#12211e;color:#d7eee6;border:1px solid #2b4c46;border-radius:6px"/>
<button onclick="addJob()">Add ingest job</button>
<button onclick="runDue()">Run due jobs</button>
</p>
<pre id="jobs">loading…</pre>
<pre id="status">loading…</pre>
<script>
function card(label, value){
  return '<div style="background:#12211e;border:1px solid #233e38;border-radius:8px;padding:10px 14px;"><p style="margin:0;font-size:11px;color:#8fb5a7;">'+label+'</p><p style="margin:4px 0 0 0;font-size:15px;">'+value+'</p></div>';
}
async function refresh(fetchRemote){
  const q = fetchRemote ? '/api/operator?fetch=1' : '/api/operator';
  const r = await fetch(q);
  const j = await r.json();
  document.getElementById('status').textContent = JSON.stringify(j,null,2);
  const live = document.getElementById('live');
  if (live) {
    const events = Array.isArray(j.events) ? j.events.length : 0;
    live.innerHTML = [
      card('APP', j.app || 'Webizen AI Synth'),
      card('PID', j.pid || ''),
      card('VERSION', j.version || ''),
      card('MORPHISMS', j.morphisms || ''),
      card('TRAY', j.tray || ''),
      card('EVENTS', events),
      card('JOBS', (j.jobs && j.jobs.count) || 0),
      card('JOBS DUE', (j.jobs && j.jobs.due) || 0),
      card('RELEASE', (j.update && j.update.github && (j.update.github.tag || j.update.github.error)) || (j.update && j.update.remote_latest_tag) || '')
    ].join('');
  }
}
async function upgrade(){
  const btn = document.getElementById('upgrade-btn');
  const out = document.getElementById('update');
  if (btn) btn.disabled = true;
  if (out) out.textContent = 'Downloading the signed GitHub Release… this can take a few minutes. The running synth.exe is never overwritten.';
  try {
    const r = await fetch('/api/update', {method:'POST', headers:{'content-type':'application/json'}, body: JSON.stringify({action:'upgrade'})});
    const j = await r.json();
    if (out) out.textContent = JSON.stringify(j,null,2);
    refresh(true);
  } catch (e) {
    if (out) out.textContent = String(e);
  }
  if (btn) btn.disabled = false;
}
async function shutdown(){
  await fetch('/api/operator/shutdown', {method:'POST'});
}
async function refreshBookmarks(){
  const r = await fetch('/api/bookmarks');
  const j = await r.json();
  document.getElementById('bookmarks').textContent = JSON.stringify(j,null,2);
}
async function addBookmark(){
  const url = document.getElementById('bm-url').value.trim();
  if(!url) return;
  const r = await fetch('/api/bookmarks', {method:'POST', headers:{'content-type':'application/json'}, body: JSON.stringify({action:'upsert', url})});
  const j = await r.json();
  document.getElementById('bm-url').value = '';
  document.getElementById('bookmarks').textContent = JSON.stringify(j,null,2);
  refreshBookmarks();
}
async function refreshJobs(){
  const r = await fetch('/api/jobs');
  const j = await r.json();
  document.getElementById('jobs').textContent = JSON.stringify(j,null,2);
}
async function addJob(){
  const url = document.getElementById('job-url').value.trim();
  if(!url) return;
  const r = await fetch('/api/jobs', {method:'POST', headers:{'content-type':'application/json'}, body: JSON.stringify({action:'add', url, kind:'ingest'})});
  const j = await r.json();
  document.getElementById('job-url').value = '';
  document.getElementById('jobs').textContent = JSON.stringify(j,null,2);
  refreshJobs();
}
async function runDue(){
  const r = await fetch('/api/jobs', {method:'POST', headers:{'content-type':'application/json'}, body: JSON.stringify({action:'run_due'})});
  const j = await r.json();
  document.getElementById('jobs').textContent = JSON.stringify(j,null,2);
  refreshJobs();
}
async function refreshGpu(){
  const r = await fetch('/api/gpu');
  const j = await r.json();
  const el = document.getElementById('gpu-status');
  if (el) el.textContent = JSON.stringify(j,null,2);
  if (j.gpu_selection_config) {
    const p = document.getElementById('gpu-pref');
    const b = document.getElementById('gpu-backend');
    const f = document.getElementById('gpu-adapter-filter');
    if (p && document.activeElement !== p) p.value = j.gpu_selection_config.preference || 'discrete-only';
    if (b && document.activeElement !== b) b.value = j.gpu_selection_config.backend || 'vulkan';
    if (f && document.activeElement !== f) f.value = j.gpu_selection_config.adapter_name_filter || '';
  }
}
async function saveGpuConfig(){
  const preference = document.getElementById('gpu-pref').value;
  const backend = document.getElementById('gpu-backend').value;
  const rawFilter = document.getElementById('gpu-adapter-filter').value.trim();
  const body = {
    preference,
    backend,
    reject_igpu: preference === 'discrete-only',
    adapter_name_filter: rawFilter ? rawFilter : null
  };
  const r = await fetch('/api/gpu', {method:'POST', headers:{'content-type':'application/json'}, body: JSON.stringify(body)});
  const j = await r.json();
  document.getElementById('gpu-status').textContent = JSON.stringify(j,null,2);
  refresh(false);
}
async function refreshWorkspace(){
  const r = await fetch('/api/workspace');
  const j = await r.json();
  const el = document.getElementById('ws-status');
  if (el) el.textContent = JSON.stringify(j,null,2);
  const inp = document.getElementById('ws-root');
  if (inp && document.activeElement !== inp && (j.effective_output_root || j.configured_output_root)) {
    inp.value = j.effective_output_root || j.configured_output_root;
  }
}
async function saveWorkspaceRoot(){
  const output_root = document.getElementById('ws-root').value.trim();
  if (!output_root) return;
  const r = await fetch('/api/workspace', {method:'POST', headers:{'content-type':'application/json'}, body: JSON.stringify({action:'set_root', output_root, sync_clients: true})});
  const j = await r.json();
  document.getElementById('ws-status').textContent = JSON.stringify(j,null,2);
  refresh(false);
}
async function cleanWorkspace(apply){
  const r = await fetch('/api/workspace', {method:'POST', headers:{'content-type':'application/json'}, body: JSON.stringify({action:'clean', include_dxf: true, apply})});
  const j = await r.json();
  document.getElementById('ws-status').textContent = JSON.stringify(j,null,2);
}
refresh(false);
refreshGpu();
refreshWorkspace();
refreshBookmarks();
refreshJobs();
setInterval(()=>{refresh(false); refreshBookmarks(); refreshJobs();}, 2500);
if (location.hash === '#upgrade') upgrade();
</script>
</body></html>"#
        .to_owned()
}
