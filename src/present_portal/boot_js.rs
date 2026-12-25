// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Browser WebGPU adapter snapshot + QualiaPortal boot script.

/// Browser WebGPU adapter snapshot + QualiaPortal boot.
/// Field names match Qualia `browser-capability` adapter info (vendor/architecture/device/description/features).
/// Does not copy `hypermedia.discourse.inspect_engine_telemetry`'s 256-frame ring-buffer table.
pub const PORTAL_BOOT_JS: &str = r#"
window.SYNTH_PORTAL_SHELL = '/qualia/js/qualia-shell.js';
async function snapshotWebGpuAdapter() {
  const el = document.getElementById('webgpu-snapshot');
  if (!el) return;
  const lines = [
    'WebGPU capability snapshot (browser adapter.info)',
    'hypermedia.discourse.inspect_engine_telemetry names the 256-frame ring buffer / VRAM ledger — not forked here'
  ];
  const gpu = navigator.gpu;
  if (!gpu || typeof gpu.requestAdapter !== 'function') {
    lines.push('navigator.gpu: absent');
    lines.push('gpu: unavailable');
    el.textContent = lines.join('\n');
    return;
  }
  try {
    const adapter = await gpu.requestAdapter();
    if (!adapter) {
      lines.push('requestAdapter: null');
      lines.push('gpu: unavailable');
      el.textContent = lines.join('\n');
      return;
    }
    const info = adapter.info || {};
    lines.push('vendor: ' + (info.vendor || ''));
    lines.push('architecture: ' + (info.architecture || ''));
    lines.push('device: ' + (info.device || ''));
    lines.push('description: ' + (info.description || ''));
    const feats = adapter.features && typeof adapter.features.forEach === 'function'
      ? Array.from(adapter.features).sort().join(', ')
      : '';
    lines.push('features: ' + (feats || '(none advertised)'));
    if (info.isFallbackAdapter || adapter.isFallbackAdapter) lines.push('isFallbackAdapter: true');
    el.textContent = lines.join('\n');
  } catch (err) {
    lines.push('requestAdapter failed: ' + (err && err.message ? err.message : err));
    lines.push('gpu: unavailable');
    el.textContent = lines.join('\n');
  }
}
function b64ToU8(b64) {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}
function siblingUrl(meshUrl, ext) {
  if (typeof meshUrl !== 'string') return '';
  const lower = meshUrl.toLowerCase();
  if (!lower.endsWith('.10d')) return '';
  const suffix = ext.charAt(0) === '.' ? ext : '.' + ext;
  return meshUrl.slice(0, meshUrl.length - 4) + suffix;
}
function setPortalStatus(host, text) {
  const el = host.querySelector('.synth-portal-status');
  if (el) el.textContent = text;
}
function markPortalGpu(host, live) {
  host.classList.toggle('portal-gpu-live', !!live);
  const card = host.closest('.resource-card');
  if (card) card.classList.toggle('portal-gpu-live', !!live);
}
const emfDisplayStates = ['empty', 'pending', 'uploaded', 'unavailable'];
function refreshEmfStatus(portal, host) {
  const context = host.__synthEmfStatus;
  if (!context) return;
  const state = typeof portal.emf_display_state === 'function'
    ? emfDisplayStates[portal.emf_display_state()] || 'unverified' : context.receiptState;
  if (context.lastState === state) return;
  context.lastState = state;
  const label = state === 'uploaded' ? 'field uploaded to WebGPU'
    : state === 'pending' ? 'field retained; awaiting WebGPU'
    : state === 'unavailable' ? 'field retained; field view unavailable on this renderer'
    : 'field display unverified';
  setPortalStatus(host, context.base + ' · ' + label);
}
function acceptEmfReceipt(portal, host, meshStatus, receipt) {
  const nx = receipt && receipt.nx;
  const cells = receipt && receipt.cell_count;
  const base = meshStatus + ' · .emf'
    + (nx != null ? ' ' + nx + '×' + (receipt.ny ?? '?') + '×' + (receipt.nz ?? '?') : '')
    + (typeof cells === 'number' ? ' (' + cells + ' cells)' : '');
  host.__synthEmfStatus = { base, receiptState: receipt && receipt.display_status || 'unverified', lastState: null };
  refreshEmfStatus(portal, host);
}
async function loadSiblingEmf(portal, host, meshUrl, meshStatus) {
  const emfB64 = host.dataset.emfB64 || '';
  if (emfB64) {
    try {
      const emfBytes = b64ToU8(emfB64);
      const emfReceipt = portal.load_emf(emfBytes);
      acceptEmfReceipt(portal, host, meshStatus, emfReceipt);
      return (host.querySelector('.synth-portal-status') || {}).textContent || meshStatus;
    } catch (err) {
      return meshStatus + ' · .emf skipped (' + (err && err.message ? err.message : err) + ')';
    }
  }
  const emfUrl = host.dataset.emfUrl || siblingUrl(meshUrl, '.emf');
  if (!emfUrl) {
    return meshStatus + ' · mesh-only (no field)';
  }
  try {
    const emfRes = await fetch(emfUrl);
    if (emfRes.status === 404) {
      return meshStatus + ' · mesh-only (no field)';
    }
    if (!emfRes.ok) {
      return meshStatus + ' · .emf ' + emfRes.status + ' (mesh kept)';
    }
    const emfBytes = new Uint8Array(await emfRes.arrayBuffer());
    const emfReceipt = portal.load_emf(emfBytes);
    acceptEmfReceipt(portal, host, meshStatus, emfReceipt);
    return (host.querySelector('.synth-portal-status') || {}).textContent || meshStatus;
  } catch (err) {
    return meshStatus + ' · .emf skipped (' + (err && err.message ? err.message : err) + ')';
  }
}
async function loadSiblingQac(portal, host, baseStatus) {
  const qacB64 = host.dataset.qacB64 || '';
  const qacUrl = host.dataset.qacUrl || '';
  if (!qacB64 && !qacUrl) {
    return baseStatus;
  }
  if (typeof portal.load_qac !== 'function') {
    return baseStatus + ' · .qac wasm api absent';
  }
  try {
    let qacBytes;
    if (qacB64) {
      qacBytes = b64ToU8(qacB64);
    } else {
      const qacRes = await fetch(qacUrl);
      if (qacRes.status === 404) {
        return baseStatus + ' · .qac absent';
      }
      if (!qacRes.ok) {
        return baseStatus + ' · .qac ' + qacRes.status + ' (mesh kept)';
      }
      qacBytes = new Uint8Array(await qacRes.arrayBuffer());
    }
    portal.load_qac.length >= 2 ? portal.load_qac(qacBytes, 1) : portal.load_qac(qacBytes);
    return baseStatus + ' · .qac loaded';
  } catch (err) {
    return baseStatus + ' · .qac skipped (' + (err && err.message ? err.message : err) + ')';
  }
}
async function loadPortalMesh(portal, host, meshUrl) {
  const meshB64 = host.dataset.meshB64 || '';
  let bytes;
  if (meshB64) {
    bytes = b64ToU8(meshB64);
    setPortalStatus(host, 'Loading inline .10d');
  } else {
    if (!meshUrl) {
      setPortalStatus(host, 'QualiaPortal ready · no fetchable .10d URL (PNG contact sheet is the review)');
      return;
    }
    setPortalStatus(host, 'Fetching ' + meshUrl.split('/').pop());
    const response = await fetch(meshUrl);
    if (!response.ok) throw new Error(response.status + ' ' + meshUrl);
    bytes = new Uint8Array(await response.arrayBuffer());
  }
  const receipt = portal.load_10d(bytes);
  const tris = receipt && (receipt.triangle_count ?? receipt.total_triangles);
  const verts = receipt && receipt.vertex_count;
  const renderer = window.__qualiaAnatomyInit && window.__qualiaAnatomyInit.renderer || 'unknown';
  let meshStatus = (tris != null ? tris : '?') + ' triangles · ' + (verts != null ? verts : '?') + ' verts · QualiaPortal/' + renderer;
  setPortalStatus(host, meshStatus);
  const afterEmfStatus = await loadSiblingEmf(portal, host, meshUrl, meshStatus);
  const finalStatus = await loadSiblingQac(portal, host, afterEmfStatus);
  setPortalStatus(host, finalStatus);
}
async function bootSynthPortals() {
  const hosts = document.querySelectorAll('[data-synth-portal]');
  const http = location.protocol === 'http:' || location.protocol === 'https:';
  if (!http) {
    hosts.forEach(function (host) {
      setPortalStatus(host, 'file:// cannot load QualiaPortal WASM. PNG contact sheet is the always-works review.');
      markPortalGpu(host, false);
    });
    return;
  }
  if (!hosts.length) return;
  let loadQualiaPortal, startPortalLoop;
  try {
    const mod = await import(window.SYNTH_PORTAL_SHELL);
    loadQualiaPortal = mod.loadQualiaPortal;
    startPortalLoop = mod.startPortalLoop;
  } catch (err) {
    hosts.forEach(function (host) {
      setPortalStatus(host, 'QualiaPortal WASM unavailable (' + (err && err.message ? err.message : err) + '). PNG / degraded 2D only. Serve ' + window.SYNTH_PORTAL_SHELL);
      markPortalGpu(host, false);
    });
    return;
  }
  for (const host of hosts) {
    if (host.dataset.portalBooted === '1') continue;
    host.dataset.portalBooted = '1';
    const canvas = host.querySelector('canvas.synth-portal-canvas');
    const meshUrl = host.dataset.meshUrl || '';
    let yaw = 0.6, pitch = 0.3, zoom = 3.5, spinning = true, drag = null;
    let loaded = null;
    try {
      loaded = await loadQualiaPortal(canvas, { allowWebGl2: true });
    } catch (err) {
      setPortalStatus(host, 'Degraded 2D / PNG — QualiaPortal GPU unavailable (' + (err && err.message ? err.message : err) + ')');
      markPortalGpu(host, false);
      continue;
    }
    const portal = loaded && loaded.portal;
    const renderer = (loaded && loaded.renderer) || (window.__qualiaAnatomyInit && window.__qualiaAnatomyInit.renderer) || null;
    const gpuOk = !!portal && (renderer === 'webgpu' || renderer === 'webgl2');
    if (!gpuOk) {
      const detail = (loaded && loaded.portalError && (loaded.portalError.message || loaded.portalError)) || '';
      setPortalStatus(host, 'Degraded 2D / PNG — QualiaPortal GPU unavailable' + (detail ? ' · ' + detail : ''));
      markPortalGpu(host, false);
      continue;
    }
    markPortalGpu(host, true);
    const liveCanvas = loaded.canvas || canvas;
    liveCanvas.classList.add('synth-portal-canvas');
    if (typeof portal.set_camera === 'function') portal.set_camera(yaw, pitch, zoom);
    startPortalLoop(liveCanvas, function () {
      refreshEmfStatus(portal, host);
      if (spinning && portal && typeof portal.set_camera === 'function') {
        yaw += 0.008;
        portal.set_camera(yaw, pitch, zoom);
      }
    }, function (next) {
      next.classList.add('synth-portal-canvas');
    });
    liveCanvas.onpointerdown = function (event) {
      drag = { x: event.clientX, y: event.clientY, yaw: yaw, pitch: pitch };
      spinning = false;
      liveCanvas.setPointerCapture(event.pointerId);
    };
    liveCanvas.onpointermove = function (event) {
      if (!drag) return;
      yaw = drag.yaw + (event.clientX - drag.x) * 0.01;
      pitch = drag.pitch + (event.clientY - drag.y) * 0.01;
      if (portal && typeof portal.set_camera === 'function') portal.set_camera(yaw, pitch, zoom);
    };
    liveCanvas.onpointerup = function () { drag = null; };
    try {
      await loadPortalMesh(portal, host, meshUrl);
    } catch (err) {
      setPortalStatus(host, 'QualiaPortal load_10d failed: ' + (err && err.message ? err.message : err) + ' · PNG contact sheet remains');
    }
  }
}
window.bootSynthPortals = bootSynthPortals;
window.snapshotWebGpuAdapter = snapshotWebGpuAdapter;
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', function () {
    snapshotWebGpuAdapter();
    bootSynthPortals();
  });
} else {
  snapshotWebGpuAdapter();
  bootSynthPortals();
}
"#;
