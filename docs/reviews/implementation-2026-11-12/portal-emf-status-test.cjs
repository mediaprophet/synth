// Source-level host contract test. Does not qualify WASM, WebGPU or pixels.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const source = fs.readFileSync(path.resolve(__dirname, '../../../src/present_portal.rs'), 'utf8');
const boot = source.match(/pub const PORTAL_BOOT_JS: &str = r#"([\s\S]*?)"#;/)[1];
new Function(boot); // Parse the complete emitted script without booting a browser.
const helpers = boot.slice(boot.indexOf('function setPortalStatus('), boot.indexOf('async function bootSynthPortals('));
const checks = `
return (async function () {
  function host(inline) {
    const status = {textContent: ''};
    return {status, dataset: {meshB64: 'mesh', emfB64: inline ? 'field' : ''},
      querySelector: () => status};
  }
  let state = 1, loads = 0;
  const portal = {
    load_10d: () => ({triangle_count: 12, vertex_count: 24}),
    load_emf: () => { loads++; return {nx: 8, ny: 8, nz: 8, cell_count: 512, display_status: 'pending'}; },
    emf_display_state: () => state
  };
  const inline = host(true);
  await loadPortalMesh(portal, inline, 'mesh.10d');
  assert.equal(loads, 1);
  assert.match(inline.status.textContent, /512 cells.*field retained; awaiting WebGPU/);
  state = 2;
  refreshEmfStatus(portal, inline);
  assert.match(inline.status.textContent, /field uploaded to WebGPU/);
  state = 1;
  refreshEmfStatus(portal, inline);
  assert.match(inline.status.textContent, /awaiting WebGPU/);
  state = 3;
  refreshEmfStatus(portal, inline);
  assert.match(inline.status.textContent, /field view unavailable on this renderer/);
  assert.doesNotMatch(inline.status.textContent, /uploaded/);
  const fetched = host(false);
  await loadPortalMesh(portal, fetched, 'mesh.10d');
  assert.equal(loads, 2);
  assert.match(fetched.status.textContent, /512 cells.*field view unavailable on this renderer/);
  const legacy = host(true);
  await loadPortalMesh({load_10d: portal.load_10d, load_emf: () => ({nx: 8, cell_count: 512})}, legacy, 'mesh.10d');
  assert.match(legacy.status.textContent, /field display unverified/);
  assert.doesNotMatch(legacy.status.textContent, /uploaded|field retained/);
  console.log('PASS: inline/fetched EMF receipts, adoption/recovery status changes, WebGL2 unavailable, stale API unverified; full boot JS parses');
})();
`;
new Function('assert', 'window', 'fetch', 'b64ToU8', 'siblingUrl', helpers + checks)(
  assert, {__qualiaAnatomyInit: {renderer: 'webgl2'}},
  async () => ({ok: true, status: 200, arrayBuffer: async () => new ArrayBuffer(1)}),
  () => new Uint8Array(1), () => 'mesh.emf'
).catch(error => { console.error(error); process.exitCode = 1; });
