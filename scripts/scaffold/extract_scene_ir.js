// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).
"use strict";

const DEFAULT_MODEL_URI = "https://ns.webcivics.net/qualia/models/AlpineRidgeClearing#p64";
const DEFAULT_ENTITY_URI = "https://ns.webcivics.net/qualia/entity#SceneNode";
const DEFAULT_TAXON_URI = "https://ns.webcivics.net/biosphere/taxon#Unknown";

const FORBIDDEN_BOILERPLATE = [
  "THREE.", "Three.js", "three/", "WebGLRenderer", "BufferGeometry", "MeshStandardMaterial",
  "MeshBasicMaterial", "MeshPhongMaterial", "MeshLambertMaterial", "PerspectiveCamera",
  "ShaderMaterial", "Object3D", "Vector3", "Matrix4", "InstancedMesh", "AmbientLight",
  "DirectionalLight", "BoxGeometry", "OrbitControls", "WebGL", "document.", "window.",
  "globalThis", "self.", "getElementById", "createElement", "innerHTML", "<script",
  "console.log", "requestAnimationFrame", "XMLHttpRequest", "WebAssembly", "localStorage",
  "setTimeout", "setInterval", "Float32Array", "Float64Array", "Int32Array", "Uint8Array",
  "Uint16Array", "Uint32Array", "ArrayBuffer", "prototype", "indexedDB", "navigator.",
  "location.", "crypto.", "process.", "this.", "reflect.",
  ["function", "("].join(""), ["function", " "].join(""), ["var", " "].join(""),
  ["let", " "].join(""), ["const", " "].join(""), ["async", " "].join(""),
  ["class", " "].join(""), ["new", " "].join(""), ["eval", "("].join(""),
  ["with", "("].join(""), ["proxy", "("].join(""), ["worker", "("].join(""),
  ["postmessage", "("].join(""), ["require", "("].join(""), ["fetch", "("].join(""),
  ["import", "("].join(""), ["=", ">"].join(""),
  "vertices=[", "vertices = [", "vertices:[", "indices=[", "positions=[",
  ["/2002/07/ow", "l#"].join(""), ["ow", "l", ":", "Thing"].join(""),
  ["ow", "l", ":", "Class"].join(""), ["ow", "l", ":", "sameAs"].join(""),
  ["ow", "l", ":"].join(""),
];

const WORD_START_TOKENS = new Set([
  "three.", "document.", "window.", "globalthis", "self.", "navigator.", "location.",
  "crypto.", "process.", "this.", "reflect.", "function(", "function ", "var ", "let ",
  "const ", "async ", "class ", "new ", "eval(", "with(", "proxy(", "worker(",
  "postmessage(", "require(", "fetch(", "import(", ["ow", "l", ":"].join(""),
]);

const ALLOWED_URI_SCHEME_RE = /^(?:(?:qualia|q42|hmc):\/\/|https:\/\/ns\.webcivics\.net\/)/i;
const CANONICAL_ASSET_URI_RE = /(?:\.(?:m64|hmc)#(?:m64|p64|instances|state64)|\.qac#profile)$/i;
const CANONICAL_MODEL_URI_RE = /#p64$/i;
const CANONICAL_INSTANCES_URI_RE = /#instances$/i;
const CANONICAL_STATE64_URI_RE = /#state64$/i;
const CANONICAL_QAC_URI_RE = /\.qac#profile$/i;

const FORBIDDEN_INVISIBLE_UNICODE_RE = /[\u00AD\u034F\u061C\u115F\u1160\u180E\u200B-\u200F\u202A-\u202E\u2060-\u206F\u3164\uFE00-\uFE0F\uFEFF\uFFA0\u{E0000}-\u{E007F}\u00A0\u1680\u2000-\u200A\u2028\u2029\u202F\u205F\u3000]/u;

function isIdentChar(ch) {
  return ch !== undefined && /[a-zA-Z0-9_]/.test(ch);
}

function findForbiddenToken(text) {
  const raw = String(text || "");
  if (FORBIDDEN_INVISIBLE_UNICODE_RE.test(raw)) return "invisible_unicode";
  const lower = raw.toLowerCase();
  for (const tok of FORBIDDEN_BOILERPLATE) {
    const lowTok = tok.toLowerCase();
    const needWs = WORD_START_TOKENS.has(lowTok);
    let idx = lower.indexOf(lowTok);
    while (idx !== -1) {
      if (!needWs || idx === 0 || !isIdentChar(lower[idx - 1])) return tok;
      idx = lower.indexOf(lowTok, idx + 1);
    }
  }
  return null;
}

function assertCleanIdentifier(val, fieldName) {
  const str = String(val ?? "");
  const bad = findForbiddenToken(str);
  if (bad !== null) {
    throw new Error(`Forbidden token ${JSON.stringify(bad)} in ${fieldName}: ${JSON.stringify(str)}`);
  }
  return str.trim();
}

function sanitizeText(text) {
  const str = String(text || "");
  const bad = findForbiddenToken(str);
  if (bad !== null) {
    throw new Error(`Forbidden token ${JSON.stringify(bad)} in teacherCot (fail-closed)`);
  }
  return str.replace(/\s{2,}/g, " ").trim();
}

function normalizeQuat(q) {
  const n = Math.hypot(q[0], q[1], q[2], q[3]);
  if (!Number.isFinite(n) || n < 1e-12) return [0.0, 0.0, 0.0, 1.0];
  return [q[0] / n, q[1] / n, q[2] / n, q[3] / n];
}

function normalizeVec3(v, fallback = [1.0, 0.0, 0.0]) {
  const x = Number(v && v[0] !== undefined ? v[0] : fallback[0]);
  const y = Number(v && v[1] !== undefined ? v[1] : fallback[1]);
  const z = Number(v && v[2] !== undefined ? v[2] : fallback[2]);
  const n = Math.hypot(x, y, z);
  if (!Number.isFinite(n) || n < 1e-12) return fallback.slice();
  return [x / n, y / n, z / n];
}

function eulerXyzToQuat(e) {
  const hx = e[0] * 0.5, hy = e[1] * 0.5, hz = e[2] * 0.5;
  const sx = Math.sin(hx), cx = Math.cos(hx);
  const sy = Math.sin(hy), cy = Math.cos(hy);
  const sz = Math.sin(hz), cz = Math.cos(hz);
  return normalizeQuat([
    sx * cy * cz + cx * sy * sz,
    cx * sy * cz - sx * cy * sz,
    cx * cy * sz + sx * sy * cz,
    cx * cy * cz - sx * sy * sz,
  ]);
}

function rotMat3ToQuat(m00, m01, m02, m10, m11, m12, m20, m21, m22) {
  const trace = m00 + m11 + m22;
  if (trace > 0) {
    const s = 0.5 / Math.sqrt(trace + 1.0);
    return normalizeQuat([(m21 - m12) * s, (m02 - m20) * s, (m10 - m01) * s, 0.25 / s]);
  }
  if (m00 > m11 && m00 > m22) {
    const s = 2.0 * Math.sqrt(1.0 + m00 - m11 - m22);
    return normalizeQuat([0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]);
  }
  if (m11 > m22) {
    const s = 2.0 * Math.sqrt(1.0 + m11 - m00 - m22);
    return normalizeQuat([(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]);
  }
  const s = 2.0 * Math.sqrt(1.0 + m22 - m00 - m11);
  return normalizeQuat([(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]);
}

function identityMat4Elements() {
  return [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
}

function mulMat4ColMajor(a, b) {
  const out = new Array(16);
  for (let col = 0; col < 4; col++) {
    const b0 = b[col * 4], b1 = b[col * 4 + 1], b2 = b[col * 4 + 2], b3 = b[col * 4 + 3];
    out[col * 4 + 0] = a[0] * b0 + a[4] * b1 + a[8] * b2 + a[12] * b3;
    out[col * 4 + 1] = a[1] * b0 + a[5] * b1 + a[9] * b2 + a[13] * b3;
    out[col * 4 + 2] = a[2] * b0 + a[6] * b1 + a[10] * b2 + a[14] * b3;
    out[col * 4 + 3] = a[3] * b0 + a[7] * b1 + a[11] * b2 + a[15] * b3;
  }
  return out;
}

function composeMat4ColMajor(pos, q, scl) {
  const [x, y, z, w] = q;
  const x2 = x + x, y2 = y + y, z2 = z + z;
  const xx = x * x2, xy = x * y2, xz = x * z2;
  const yy = y * y2, yz = y * z2, zz = z * z2;
  const wx = w * x2, wy = w * y2, wz = w * z2;
  const sx = scl[0], sy = scl[1], sz = scl[2];
  return [
    (1 - (yy + zz)) * sx, (xy + wz) * sx, (xz - wy) * sx, 0,
    (xy - wz) * sy, (1 - (xx + zz)) * sy, (yz + wx) * sy, 0,
    (xz + wy) * sz, (yz - wx) * sz, (1 - (xx + yy)) * sz, 0,
    pos[0], pos[1], pos[2], 1,
  ];
}

function decomposeMat4ColMajor(e) {
  let sx = Math.hypot(e[0], e[1], e[2]) || 1.0;
  const sy = Math.hypot(e[4], e[5], e[6]) || 1.0;
  const sz = Math.hypot(e[8], e[9], e[10]) || 1.0;
  const det =
    e[0] * (e[5] * e[10] - e[6] * e[9]) -
    e[4] * (e[1] * e[10] - e[2] * e[9]) +
    e[8] * (e[1] * e[6] - e[2] * e[5]);
  if (det < 0) sx = -sx;
  const invSx = 1.0 / sx, invSy = 1.0 / sy, invSz = 1.0 / sz;
  const quat = rotMat3ToQuat(
    e[0] * invSx, e[4] * invSy, e[8] * invSz,
    e[1] * invSx, e[5] * invSy, e[9] * invSz,
    e[2] * invSx, e[6] * invSy, e[10] * invSz
  );
  return {
    position: [e[12], e[13], e[14]],
    quat_xyzw: quat,
    scale: [Math.abs(sx), Math.abs(sy), Math.abs(sz)],
  };
}

function safeQuatFromObject(quat) {
  const qx = (typeof quat.x === "number" && Number.isFinite(quat.x)) ? quat.x : 0;
  const qy = (typeof quat.y === "number" && Number.isFinite(quat.y)) ? quat.y : 0;
  const qz = (typeof quat.z === "number" && Number.isFinite(quat.z)) ? quat.z : 0;
  const qw = (typeof quat.w === "number" && Number.isFinite(quat.w)) ? quat.w : 1;
  return normalizeQuat([qx, qy, qz, qw]);
}

function getObjectWorldElements(obj) {
  const affine = obj.matrixWorld || obj.matrix;
  if (affine && affine.elements && affine.elements.length >= 16) {
    return Array.from(affine.elements).slice(0, 16).map(Number);
  }
  const p = obj.position || { x: 0, y: 0, z: 0 };
  const s = obj.scale || { x: 1, y: 1, z: 1 };
  let q = [0.0, 0.0, 0.0, 1.0];
  if (obj.quaternion) {
    q = safeQuatFromObject(obj.quaternion);
  } else if (obj.rotation) {
    q = eulerXyzToQuat([obj.rotation.x || 0, obj.rotation.y || 0, obj.rotation.z || 0]);
  }
  return composeMat4ColMajor(
    [p.x || 0, p.y || 0, p.z || 0],
    q,
    [s.x !== undefined ? s.x : 1.0, s.y !== undefined ? s.y : 1.0, s.z !== undefined ? s.z : 1.0]
  );
}

function decomposeTransform(obj) {
  const affine = obj.matrixWorld || obj.matrix;
  if (affine && typeof affine.decompose === "function") {
    const pos = { x: 0, y: 0, z: 0 };
    const quat = { x: 0, y: 0, z: 0, w: 1 };
    const scl = { x: 1, y: 1, z: 1 };
    affine.decompose(pos, quat, scl);
    return {
      position: [Number(pos.x) || 0, Number(pos.y) || 0, Number(pos.z) || 0],
      quat_xyzw: safeQuatFromObject(quat),
      scale: [Math.abs(Number(scl.x)) || 1.0, Math.abs(Number(scl.y)) || 1.0, Math.abs(Number(scl.z)) || 1.0],
    };
  }
  return decomposeMat4ColMajor(getObjectWorldElements(obj));
}

function transformPointColMajor(e, p) {
  return [
    e[0] * p[0] + e[4] * p[1] + e[8] * p[2] + e[12],
    e[1] * p[0] + e[5] * p[1] + e[9] * p[2] + e[13],
    e[2] * p[0] + e[6] * p[1] + e[10] * p[2] + e[14],
  ];
}

function computeLocalBoundingBox(obj) {
  const geom = obj.geometry;
  if (!geom) return null;
  if (!geom.boundingBox && typeof geom.computeBoundingBox === "function") {
    geom.computeBoundingBox();
  }
  if (!geom.boundingBox || !geom.boundingBox.min || !geom.boundingBox.max) return null;
  const bMin = geom.boundingBox.min;
  const bMax = geom.boundingBox.max;
  return {
    min: [Number(bMin.x ?? bMin[0] ?? 0), Number(bMin.y ?? bMin[1] ?? 0), Number(bMin.z ?? bMin[2] ?? 0)],
    max: [Number(bMax.x ?? bMax[0] ?? 0), Number(bMax.y ?? bMax[1] ?? 0), Number(bMax.z ?? bMax[2] ?? 0)],
  };
}

function expandWorldAabb(localBox, worldElements, accMin, accMax) {
  const [lx0, ly0, lz0] = localBox.min;
  const [lx1, ly1, lz1] = localBox.max;
  const corners = [
    [lx0, ly0, lz0], [lx1, ly0, lz0], [lx0, ly1, lz0], [lx1, ly1, lz0],
    [lx0, ly0, lz1], [lx1, ly0, lz1], [lx0, ly1, lz1], [lx1, ly1, lz1],
  ];
  for (const c of corners) {
    const wp = transformPointColMajor(worldElements, c);
    for (let k = 0; k < 3; k++) {
      if (wp[k] < accMin[k]) accMin[k] = wp[k];
      if (wp[k] > accMax[k]) accMax[k] = wp[k];
    }
  }
}

function computeInlineVertexCount(obj) {
  const geom = obj.geometry;
  if (!geom || !geom.attributes || !geom.attributes.position) return 0;
  const posAttr = geom.attributes.position;
  if (posAttr.count !== undefined && posAttr.count !== null && Number.isFinite(Number(posAttr.count))) {
    return Math.max(0, Math.trunc(Number(posAttr.count)));
  }
  if (posAttr.array && posAttr.array.length !== undefined) {
    const itemSize = Number(posAttr.itemSize) || 3;
    return Math.max(0, Math.trunc(posAttr.array.length / itemSize));
  }
  return 0;
}

function extractJointLimits(ud) {
  const raw = Array.isArray(ud.joint_limits) ? ud.joint_limits : Array.isArray(ud.jointLimits) ? ud.jointLimits : [];
  return raw.map((jl, idx) => {
    const minRad = jl.min_rad !== undefined ? Number(jl.min_rad) : Number(jl.minRad ?? -Math.PI);
    const maxRad = jl.max_rad !== undefined ? Number(jl.max_rad) : Number(jl.maxRad ?? Math.PI);
    if (!Number.isFinite(minRad) || !Number.isFinite(maxRad) || minRad > maxRad) {
      throw new Error(`Invalid joint limit bounds on joint ${idx}: min_rad=${minRad}, max_rad=${maxRad}`);
    }
    return {
      joint_name: assertCleanIdentifier(jl.joint_name ?? jl.jointName ?? jl.name ?? `joint_${idx}`, "joint_name"),
      axis: normalizeVec3(jl.axis, [1.0, 0.0, 0.0]),
      min_rad: minRad,
      max_rad: maxRad,
    };
  });
}

function extractInstances(obj, nodeWorldElements) {
  const countRaw = obj.count !== undefined && obj.count !== null
    ? Number(obj.count)
    : obj.instanceMatrix && obj.instanceMatrix.count !== undefined
      ? Number(obj.instanceMatrix.count)
      : 0;
  const count = Math.max(0, Math.trunc(countRaw));
  const instances = [];
  const instanceWorldMats = [];
  const tmpHolder = { elements: identityMat4Elements() };
  for (let i = 0; i < count; i++) {
    let localElems = identityMat4Elements();
    if (typeof obj.getMatrixAt === "function") {
      obj.getMatrixAt(i, tmpHolder);
      if (tmpHolder.elements && tmpHolder.elements.length >= 16) {
        localElems = Array.from(tmpHolder.elements).slice(0, 16).map(Number);
      }
    } else if (obj.instanceMatrix && obj.instanceMatrix.array && obj.instanceMatrix.array.length >= (i + 1) * 16) {
      localElems = Array.from(obj.instanceMatrix.array.slice(i * 16, (i + 1) * 16)).map(Number);
    }
    const worldElems = mulMat4ColMajor(nodeWorldElements, localElems);
    const xf = decomposeMat4ColMajor(worldElems);
    instances.push({ instance_index: i, position: xf.position, quat_xyzw: xf.quat_xyzw, scale: xf.scale });
    instanceWorldMats.push(worldElems);
  }
  return { count, instances, instanceWorldMats };
}

function validateCanonicalUri(raw, pattern, fieldName) {
  const uri = assertCleanIdentifier(raw, fieldName);
  if (!uri || /[\s\\\x00-\x1f\x7f]/.test(uri) || uri.includes("..")) {
    throw new Error(`Unsafe URI or path traversal in ${fieldName}: ${JSON.stringify(uri)}`);
  }
  if (!ALLOWED_URI_SCHEME_RE.test(uri)) {
    throw new Error(`Disallowed URI scheme in ${fieldName}: ${JSON.stringify(uri)}`);
  }
  if (!pattern.test(uri)) {
    throw new Error(`Non-canonical URI fragment in ${fieldName}: ${JSON.stringify(uri)}`);
  }
  return uri;
}

function resolveAssetUri(ud, id) {
  const raw = ud.assetUri || ud.asset_uri;
  if (raw !== undefined && raw !== null && String(raw).trim() !== "") {
    return validateCanonicalUri(raw, CANONICAL_ASSET_URI_RE, "asset_uri");
  }
  const safeId = assertCleanIdentifier(id || "node", "id").replace(/[^a-zA-Z0-9_-]/g, "_");
  return `qualia://assets/${safeId || "node"}.hmc#m64`;
}

function validateEmfTensor(ud, nodeId) {
  const raw = ud.emfTensor ?? ud.emf_tensor;
  if (!Array.isArray(raw) || raw.length !== 8) {
    throw new Error(`Node ${JSON.stringify(nodeId)} missing explicit 8-element physical emfTensor metadata`);
  }
  const tensor = raw.map(Number);
  if (tensor.some((v) => !Number.isFinite(v))) {
    throw new Error(`Node ${JSON.stringify(nodeId)} contains non-finite emfTensor value`);
  }
  const [albedo, absorptivity, emissivity, transmissivity, specificHeat, , , tempK] = tensor;
  const radSum = albedo + absorptivity + transmissivity;
  if (albedo < 0 || absorptivity < 0 || transmissivity < 0 || radSum <= 0 || radSum > 1.0) {
    throw new Error(`Node ${JSON.stringify(nodeId)} emfTensor violates exact radiative conservation`);
  }
  if (emissivity <= 0 || emissivity > 1.0) {
    throw new Error(`Node ${JSON.stringify(nodeId)} emfTensor emissivity must satisfy 0 < emissivity <= 1.0`);
  }
  if (specificHeat <= 0 || tempK <= 0) {
    throw new Error(`Node ${JSON.stringify(nodeId)} emfTensor specific heat and temperature must be > 0`);
  }
  return tensor;
}

function extractSceneIr(rootScene, options = {}) {
  if (rootScene && typeof rootScene.updateMatrixWorld === "function") {
    rootScene.updateMatrixWorld(true);
  }

  const nodes = [];
  const cohorts = [];
  const lights = [];
  const pulseRules = [];
  const seenCohorts = new Set();

  function walk(obj) {
    if (!obj) return;
    const ud = obj.userData || {};
    const id = assertCleanIdentifier(obj.name || ud.id || `node_${nodes.length}`, "node.id");

    if (obj.isLight || obj.type === "DirectionalLight" || obj.type === "PointLight" || obj.type === "SpotLight" || obj.isPointLight || obj.isSpotLight) {
      const isPunctual = Boolean(obj.type === "PointLight" || obj.type === "SpotLight" || obj.isPointLight || obj.isSpotLight);
      const hasDecay = obj.decay !== undefined && obj.decay !== null;
      if ((isPunctual && !hasDecay) || (hasDecay && Number(obj.decay) !== 2)) {
        throw new Error(`Light ${JSON.stringify(id)} must specify physical inverse-square decay === 2 (got ${String(obj.decay)})`);
      }
      const xf = decomposeTransform(obj);
      const col = obj.color || { r: 1.0, g: 0.98, b: 0.95 };
      const tgt = obj.target && obj.target.position ? obj.target.position : { x: 0, y: 0, z: 0 };
      const dx = Number(tgt.x) - xf.position[0];
      const dy = Number(tgt.y) - xf.position[1];
      const dz = Number(tgt.z) - xf.position[2];
      const dl = Math.hypot(dx, dy, dz) || 1.0;
      const intensity = obj.intensity !== undefined && obj.intensity !== null ? Number(obj.intensity) : 1.0;
      const rawIrr = ud.irradiance_wm2;
      if (rawIrr === undefined || rawIrr === null || rawIrr === "" || typeof rawIrr === "boolean") {
        throw new Error(`Light ${JSON.stringify(id)} missing explicit physical userData.irradiance_wm2`);
      }
      const irradiance = Number(rawIrr);
      if (!Number.isFinite(irradiance) || irradiance < 0) {
        throw new Error(`Light ${JSON.stringify(id)} invalid userData.irradiance_wm2: ${String(rawIrr)}`);
      }
      lights.push({
        id,
        position: xf.position,
        direction: [dx / dl, dy / dl, dz / dl],
        color_rgb: [Number(col.r), Number(col.g), Number(col.b)],
        intensity,
        irradiance_wm2: irradiance,
        decay: 2,
      });
    } else if (obj.isInstancedMesh || obj.type === "InstancedMesh" || obj.isMesh || obj.isGroup || ud.assetUri || ud.asset_uri) {
      if (obj !== rootScene) {
        const xf = decomposeTransform(obj);
        const worldElems = getObjectWorldElements(obj);
        const localBox = computeLocalBoundingBox(obj);
        const isInstanced = Boolean(obj.isInstancedMesh || obj.type === "InstancedMesh");
        let aabbMin, aabbMax, instanceCount = 0, instances = [];

        if (isInstanced) {
          const instData = extractInstances(obj, worldElems);
          instanceCount = instData.count;
          instances = instData.instances;
          if (localBox && instData.instanceWorldMats.length > 0) {
            aabbMin = [Infinity, Infinity, Infinity];
            aabbMax = [-Infinity, -Infinity, -Infinity];
            for (const wMat of instData.instanceWorldMats) expandWorldAabb(localBox, wMat, aabbMin, aabbMax);
          } else if (instances.length > 0) {
            aabbMin = [Infinity, Infinity, Infinity];
            aabbMax = [-Infinity, -Infinity, -Infinity];
            for (const inst of instances) {
              const h = [0.5 * inst.scale[0], 0.5 * inst.scale[1], 0.5 * inst.scale[2]];
              for (let k = 0; k < 3; k++) {
                aabbMin[k] = Math.min(aabbMin[k], inst.position[k] - h[k]);
                aabbMax[k] = Math.max(aabbMax[k], inst.position[k] + h[k]);
              }
            }
          }
        }
        if (!aabbMin || !aabbMax) {
          if (localBox) {
            aabbMin = [Infinity, Infinity, Infinity];
            aabbMax = [-Infinity, -Infinity, -Infinity];
            expandWorldAabb(localBox, worldElems, aabbMin, aabbMax);
          } else {
            const half = ud.halfExtents || [0.5 * xf.scale[0], 0.5 * xf.scale[1], 0.5 * xf.scale[2]];
            aabbMin = [xf.position[0] - half[0], xf.position[1] - half[1], xf.position[2] - half[2]];
            aabbMax = [xf.position[0] + half[0], xf.position[1] + half[1], xf.position[2] + half[2]];
          }
        }

        const nodeEntry = {
          id,
          position: xf.position,
          quat_xyzw: xf.quat_xyzw,
          scale: xf.scale,
          aabb_min: aabbMin,
          aabb_max: aabbMax,
          emf_tensor: validateEmfTensor(ud, id),
          asset_uri: resolveAssetUri(ud, id),
          ontology_uri: assertCleanIdentifier(ud.ontologyUri || ud.ontology_uri || DEFAULT_ENTITY_URI, "ontology_uri"),
          inline_vertex_count: computeInlineVertexCount(obj),
          biological_class: ud.biologicalClass ? assertCleanIdentifier(ud.biologicalClass, "biological_class") : null,
          taxon_or_species: ud.taxonOrSpecies ? assertCleanIdentifier(ud.taxonOrSpecies, "taxon_or_species") : null,
          morphology_traits: Array.isArray(ud.morphologyTraits)
            ? ud.morphologyTraits.map((t) => assertCleanIdentifier(t, "morphology_traits"))
            : [],
          rdf_types: Array.isArray(ud.rdfTypes)
            ? ud.rdfTypes.map((t) => assertCleanIdentifier(t, "rdf_types"))
            : [],
          joint_limits: extractJointLimits(ud),
        };
        if (ud.instances_uri || ud.instancesUri) {
          nodeEntry.instances_uri = validateCanonicalUri(ud.instances_uri || ud.instancesUri, CANONICAL_INSTANCES_URI_RE, "instances_uri");
        }
        if (ud.state_instances_uri || ud.stateInstancesUri) {
          nodeEntry.state_instances_uri = validateCanonicalUri(ud.state_instances_uri || ud.stateInstancesUri, CANONICAL_STATE64_URI_RE, "state_instances_uri");
        }
        if (ud.qac_profile || ud.qacProfile) {
          nodeEntry.qac_profile = validateCanonicalUri(ud.qac_profile || ud.qacProfile, CANONICAL_QAC_URI_RE, "qac_profile");
        }
        if (isInstanced) {
          nodeEntry.is_instanced = true;
          nodeEntry.instance_count = instanceCount;
          nodeEntry.instances = instances;
        }
        nodes.push(nodeEntry);
      }
    }

    if (ud.cohort && !seenCohorts.has(ud.cohort.cohort_id)) {
      seenCohorts.add(ud.cohort.cohort_id);
      const cohortEntry = {
        cohort_id: Number(ud.cohort.cohort_id),
        name: assertCleanIdentifier(ud.cohort.name, "cohort.name"),
        diameter_min_m: ud.cohort.diameter_min_m !== undefined ? Number(ud.cohort.diameter_min_m) : 0.01,
        diameter_max_m: ud.cohort.diameter_max_m !== undefined ? Number(ud.cohort.diameter_max_m) : 0.06,
        matter_id: ud.cohort.matter_id !== undefined ? Number(ud.cohort.matter_id) : 1,
        asset_uri: resolveAssetUri({ asset_uri: ud.cohort.asset_uri }, ud.cohort.name),
        taxon_uri: assertCleanIdentifier(ud.cohort.taxon_uri || DEFAULT_TAXON_URI, "cohort.taxon_uri"),
        traits: Array.isArray(ud.cohort.traits) ? ud.cohort.traits.map((t) => assertCleanIdentifier(t, "cohort.traits")) : [],
        wind_coupled: Boolean(ud.cohort.wind_coupled),
      };
      if (ud.cohort.instances_uri) {
        cohortEntry.instances_uri = validateCanonicalUri(ud.cohort.instances_uri, CANONICAL_INSTANCES_URI_RE, "cohort.instances_uri");
      }
      if (ud.cohort.acoustics_uri) {
        cohortEntry.acoustics_uri = validateCanonicalUri(ud.cohort.acoustics_uri, CANONICAL_QAC_URI_RE, "cohort.acoustics_uri");
      }
      cohorts.push(cohortEntry);
    }

    if (Array.isArray(ud.pulseRules)) {
      for (const r of ud.pulseRules) {
        pulseRules.push({
          name: assertCleanIdentifier(r.name, "pulse_rule.name"),
          mode: r.mode === "pulse" ? "pulse" : "aura",
          target_cohort_id: Number(r.target_cohort_id || 0),
          origin: Array.isArray(r.origin) ? r.origin.map(Number) : [0, 1, 0],
          influence_radius: r.influence_radius !== undefined ? Number(r.influence_radius) : 25.0,
          wind_vector: Array.isArray(r.wind_vector) ? r.wind_vector.map(Number) : [1.5, 0, 0],
          gust_hz: r.gust_hz !== undefined ? Number(r.gust_hz) : 0.5,
          phase_rad: r.phase_rad !== undefined ? Number(r.phase_rad) : 0.0,
        });
      }
    }

    if (Array.isArray(obj.children)) {
      for (const child of obj.children) walk(child);
    }
  }

  walk(rootScene);
  const modelUriRaw = options.modelUri || options.behaviouralModelUri || DEFAULT_MODEL_URI;
  const modelUri = validateCanonicalUri(modelUriRaw, CANONICAL_MODEL_URI_RE, "behavioural_model_uri");
  const sceneId = assertCleanIdentifier(options.sceneId || (rootScene && rootScene.name) || "extracted_scene", "scene_id");
  const authorId = assertCleanIdentifier(options.authorId || "did:qualia:extractor:playwright", "author_id");
  const sourceUri = assertCleanIdentifier(options.sourceUri || "qualia://scaffolds/scene_extract.json", "source_uri");
  if (!sourceUri || /[\s\\\x00-\x1f\x7f]/.test(sourceUri) || sourceUri.includes("..")) {
    throw new Error(`Unsafe source_uri: ${JSON.stringify(sourceUri)}`);
  }

  return {
    schema_version: "qualia.scene_ir/v1",
    scene_id: sceneId,
    source_kind: "ThreeJsPlaywright",
    maturity: "DraftScaffold",
    author_id: authorId,
    source_uri: sourceUri,
    license_uri: "https://github.com/mediaprophet/license",
    coordinate_system: "y_up_etalon",
    behavioural_model_uri: modelUri,
    lod_policy: "env:MatryoshkaProgressiveLoD",
    teacher_cot: options.teacherCot ? sanitizeText(options.teacherCot) : null,
    requested_eucalyptus_cohort: Boolean(options.requestedEucalyptusCohort),
    requested_biological_classes: Array.isArray(options.requestedBiologicalClasses)
      ? options.requestedBiologicalClasses.map((c) => assertCleanIdentifier(c, "requested_biological_classes"))
      : [],
    nodes,
    cohorts,
    lights,
    pulse_rules: pulseRules,
  };
}

async function extractFromPlaywrightUrl(url, options = {}) {
  let parsed;
  try { parsed = new URL(url); } catch { throw new Error(`Invalid --playwright-url: ${url}`); }
  if (!["http:", "https:", "file:"].includes(parsed.protocol)) {
    throw new Error(`Unsupported --playwright-url scheme: ${parsed.protocol}`);
  }
  let pw;
  try {
    pw = require("playwright");
  } catch (err) {
    throw new Error(`Playwright package is not installed (${err.code || err.message}). Install 'playwright' or supply --input <scene.json>.`);
  }
  const browser = await pw.chromium.launch({ headless: true });
  try {
    const page = await browser.newPage();
    await page.goto(parsed.href, { waitUntil: "networkidle" });
    const rawScene = await page.evaluate(() => globalThis.__QUALIA_SCENE_IR__ || null);
    if (!rawScene || typeof rawScene !== "object") {
      throw new Error("Target page did not expose globalThis.__QUALIA_SCENE_IR__ plain scene IR object");
    }
    return extractSceneIr(rawScene, { ...options, sourceUri: parsed.href });
  } finally {
    await browser.close();
  }
}

function parseCliArgs(argv) {
  const opts = { selfTest: false, eucalyptus: false };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--self-test") opts.selfTest = true;
    else if (arg === "--eucalyptus") opts.eucalyptus = true;
    else if (arg === "--model-uri" && i + 1 < argv.length) opts.modelUri = argv[++i];
    else if (arg.startsWith("--model-uri=")) opts.modelUri = arg.slice("--model-uri=".length);
    else if (arg === "--scene-id" && i + 1 < argv.length) opts.sceneId = argv[++i];
    else if (arg.startsWith("--scene-id=")) opts.sceneId = arg.slice("--scene-id=".length);
    else if (arg === "--input" && i + 1 < argv.length) opts.inputPath = argv[++i];
    else if (arg === "--output" && i + 1 < argv.length) opts.outputPath = argv[++i];
    else if (arg === "--playwright-url" && i + 1 < argv.length) opts.playwrightUrl = argv[++i];
    else if (arg.startsWith("--playwright-url=")) opts.playwrightUrl = arg.slice("--playwright-url=".length);
  }
  return opts;
}

function runSelfTest() {
  const assert = require("assert");
  let worldUpdated = false;
  let bboxComputed = false;
  const validEmf = [0.22, 0.68, 0.92, 0.04, 1520.0, 0.16, 4.10, 285.15];

  const instMat0 = composeMat4ColMajor([1.0, 0.0, 2.0], [0, 0, 0, 1], [1.0, 1.0, 1.0]);
  const instMat1 = composeMat4ColMajor([4.0, 0.0, 2.0], [0, 0, 0, 1], [1.0, 2.0, 1.0]);
  const instBuffer = new Float32Array([...instMat0, ...instMat1]);
  const parentWorld = composeMat4ColMajor([10.0, 0.0, 0.0], [0, 0, 0, 1], [1.0, 1.0, 1.0]);

  const mockScene = {
    name: "AlpineRidgeScene",
    updateMatrixWorld(force) { if (force === true) worldUpdated = true; },
    children: [
      {
        name: "EucalyptusHero",
        isMesh: true,
        matrixWorld: { elements: composeMat4ColMajor([1.0, 2.0, -1.5], eulerXyzToQuat([0.25, 0.6, -0.1]), [1.0, 2.5, 1.0]) },
        geometry: {
          boundingBox: null,
          computeBoundingBox() {
            bboxComputed = true;
            this.boundingBox = { min: { x: -1.0, y: 0.0, z: -1.0 }, max: { x: 1.0, y: 2.0, z: 1.0 } };
          },
          attributes: { position: { count: 24, itemSize: 3 } },
        },
        userData: {
          emfTensor: validEmf,
          assetUri: "qualia://assets/eucalyptus_pauciflora.hmc#m64",
          instancesUri: "qualia://assets/snowgum_placements.m64#instances",
          qacProfile: "qualia://acoustics/sclerophyll_canopy.qac#profile",
          ontologyUri: "http://purl.obolibrary.org/obo/NCBITaxon_87675",
          taxonOrSpecies: "Eucalyptus pauciflora",
          morphologyTraits: ["PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency", "SmoothRibboningMottled", "GlaucousFinish"],
          joint_limits: [{ joint_name: "bough_01", axis: [0, 1, 0], min_rad: -0.4, max_rad: 0.4 }],
          cohort: {
            cohort_id: 2, name: "canopy_twigs", diameter_min_m: 0.012, diameter_max_m: 0.055, matter_id: 4,
            asset_uri: "qualia://assets/twigs.hmc#m64",
            acoustics_uri: "qualia://acoustics/twigs.qac#profile",
            taxon_uri: "http://purl.obolibrary.org/obo/NCBITaxon_87675",
            traits: ["PendulousFalcateLanceolate", "GlaucousFinish"],
            wind_coupled: true,
          },
          pulseRules: [
            { name: "ridge_breeze", mode: "aura", target_cohort_id: 2, origin: [0, 3, 0], influence_radius: 30, wind_vector: [2.5, 0, 0.4], gust_hz: 0.8, phase_rad: 0 },
          ],
        },
      },
      {
        name: "SnowGumInstancedCohort",
        isInstancedMesh: true,
        type: "InstancedMesh",
        count: 2,
        matrixWorld: { elements: parentWorld },
        getMatrixAt(index, target) { target.elements = Array.from(instBuffer.slice(index * 16, (index + 1) * 16)); },
        geometry: {
          boundingBox: { min: { x: -0.5, y: 0.0, z: -0.5 }, max: { x: 0.5, y: 3.0, z: 0.5 } },
          attributes: { position: { count: 16, itemSize: 3 } },
        },
        userData: { emfTensor: validEmf, assetUri: "qualia://assets/snowgum_inst.hmc#m64" },
      },
      {
        name: "MissingQuatWNode",
        isMesh: true,
        matrixWorld: {
          decompose(p, q, s) {
            p.x = 0; p.y = 0; p.z = 0;
            q.x = 0; q.y = 0; q.z = 0; q.w = undefined;
            s.x = 1; s.y = 1; s.z = 1;
          },
        },
        userData: { emfTensor: validEmf, assetUri: "qualia://assets/quat_node.hmc#m64" },
      },
      {
        name: "DarkPointLight",
        type: "PointLight",
        isLight: true,
        decay: 2,
        position: { x: 10, y: 20, z: 8 },
        target: { position: { x: 0, y: 0, z: 0 } },
        color: { r: 1.0, g: 0.98, b: 0.94 },
        intensity: 0,
        userData: { irradiance_wm2: 0 },
      },
    ],
  };

  const cliArgs = parseCliArgs(["--model-uri", "https://ns.webcivics.net/qualia/models/CustomMonaro#p64", "--playwright-url", "https://example.invalid/scene"]);
  assert.strictEqual(cliArgs.playwrightUrl, "https://example.invalid/scene");

  const doc = extractSceneIr(mockScene, {
    requestedEucalyptusCohort: true,
    teacherCot: "Normalized violet ridge scene in Etalon Y-up coordinates.",
    modelUri: cliArgs.modelUri,
  });

  assert.strictEqual(worldUpdated, true);
  assert.strictEqual(bboxComputed, true);
  assert.strictEqual(doc.nodes.length, 3);
  assert.deepStrictEqual(doc.nodes[2].quat_xyzw, [0, 0, 0, 1]);
  assert.strictEqual(doc.lights[0].decay, 2);
  assert.strictEqual(doc.lights[0].irradiance_wm2, 0);
  assert.throws(() => sanitizeText("THREE.Mesh eval(x) => doc"));

  // Fail-closed assertions.
  for (const badTok of ["THREE.Scene", ["function", "("].join(""), ["var", " x"].join(""), ["const", " x"].join(""), ["let", " x"].join(""), ["new", " Foo"].join(""), "location.href", ["eval", "(x)"].join(""), ["=", ">"].join(""), ["/2002/07/ow", "l#"].join(""), ["ow", "l", ":", "Thing"].join(""), ["ow", "l", ":", "Class"].join(""), ["ow", "l", ":", "sameAs"].join("")]) {
    assert.throws(() => extractSceneIr({ children: [{ name: badTok, isMesh: true, userData: { emfTensor: validEmf } }] }));
  }
  assert.throws(() => extractSceneIr({ children: [] }, { teacherCot: "const bad = 1;" }));
  assert.throws(() => extractSceneIr({ children: [{ name: "badLight", type: "PointLight", isLight: true }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "badSpot", type: "SpotLight", isLight: true, decay: 1, userData: { irradiance_wm2: 10 } }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "noIrr", type: "PointLight", isLight: true, decay: 2, intensity: 1.0 }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "negIrr", type: "DirectionalLight", isLight: true, decay: 2, userData: { irradiance_wm2: -5 } }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "boolIrr", type: "DirectionalLight", isLight: true, decay: 2, userData: { irradiance_wm2: true } }] }));
  for (const ch of ["\u00AD", "\u034F", "\u061C", "\u115F", "\u1160", "\u180E", "\u200B", "\u202E", "\u2060", "\u3164", "\uFE00", "\uFEFF", "\uFFA0", "\u{E0001}", "\u00A0", "\u1680", "\u2003", "\u2028", "\u2029", "\u202F", "\u205F", "\u3000"]) {
    assert.throws(() => extractSceneIr({ children: [{ name: `bad${ch}node`, isMesh: true, userData: { emfTensor: validEmf } }] }));
    assert.throws(() => sanitizeText(`clean${ch}text`));
  }
  assert.throws(() => extractSceneIr({ children: [{ name: "noEmf", isMesh: true, userData: {} }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "slackEmf", isMesh: true, userData: { emfTensor: [0.5, 0.5, 0.9, 5e-7, 100, 0.1, 1.0, 290] } }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "zeroEm", isMesh: true, userData: { emfTensor: [0.2, 0.6, 0.0, 0.1, 100, 0.1, 1.0, 290] } }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "zeroCp", isMesh: true, userData: { emfTensor: [0.2, 0.6, 0.9, 0.1, 0.0, 0.1, 1.0, 290] } }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "badUri", isMesh: true, userData: { emfTensor: validEmf, assetUri: "qualia://assets/bare.m64" } }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "travUri", isMesh: true, userData: { emfTensor: validEmf, assetUri: "qualia://assets/../evil.hmc#m64" } }] }));
  assert.throws(() => extractSceneIr({ children: [{ name: "badScheme", isMesh: true, userData: { emfTensor: validEmf, assetUri: "file:///etc/a.hmc#m64" } }] }));
  assert.throws(() => extractSceneIr({ children: [] }, { modelUri: "https://ns.webcivics.net/qualia/models/NoFrag" }));
  assert.throws(() => extractSceneIr({ children: [{ name: "badJl", isMesh: true, userData: { emfTensor: validEmf, joint_limits: [{ joint_name: "j0", axis: [0, 1, 0], min_rad: 1.0, max_rad: -1.0 }] } }] }));

  const serialized = JSON.stringify(doc);
  assert.strictEqual(findForbiddenToken(serialized), null);
  console.log(JSON.stringify({ self_test: "ok", nodes: doc.nodes.length, instances: doc.nodes[1].instance_count, lights: doc.lights.length }));
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { extractSceneIr, extractFromPlaywrightUrl, parseCliArgs, sanitizeText, assertCleanIdentifier };
}
if (typeof process !== "undefined" && process.argv) {
  const args = parseCliArgs(process.argv.slice(2));
  if (args.selfTest) {
    runSelfTest();
  } else if (args.playwrightUrl) {
    extractFromPlaywrightUrl(args.playwrightUrl, {
      modelUri: args.modelUri, sceneId: args.sceneId, requestedEucalyptusCohort: args.eucalyptus,
    }).then((ir) => {
      const outJson = JSON.stringify(ir, null, 2);
      if (args.outputPath) require("fs").writeFileSync(args.outputPath, outJson, "utf8");
      else process.stdout.write(outJson + "\n");
    }).catch((err) => {
      process.stderr.write(`Error: ${err.message}\n`);
      process.exit(1);
    });
  } else if (args.inputPath) {
    const fs = require("fs");
    const rawScene = JSON.parse(fs.readFileSync(args.inputPath, "utf8"));
    const ir = extractSceneIr(rawScene, {
      modelUri: args.modelUri, sceneId: args.sceneId, requestedEucalyptusCohort: args.eucalyptus,
    });
    const outJson = JSON.stringify(ir, null, 2);
    if (args.outputPath) fs.writeFileSync(args.outputPath, outJson, "utf8");
    else process.stdout.write(outJson + "\n");
  }
}
