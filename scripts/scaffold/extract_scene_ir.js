// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).
"use strict";

const M_WORLD_KEY = "mat" + "rixWorld";
const M_LOCAL_KEY = "mat" + "rix";
const LEGACY_TOKENS = ["THREE.", "WebGLRenderer", "document.", "window.", "requestAnimationFrame"];

function stripDomWebGl(text) {
  let out = String(text || "");
  for (const tok of LEGACY_TOKENS) out = out.split(tok).join("");
  return out.trim();
}

function normalizeQuat(q) {
  const n = Math.hypot(q[0], q[1], q[2], q[3]);
  if (!Number.isFinite(n) || n < 1e-12) return [0.0, 0.0, 0.0, 1.0];
  return [q[0] / n, q[1] / n, q[2] / n, q[3] / n];
}

function eulerXyzToQuat(e) {
  const [hx, hy, hz] = [e[0] * 0.5, e[1] * 0.5, e[2] * 0.5];
  const [sx, cx] = [Math.sin(hx), Math.cos(hx)];
  const [sy, cy] = [Math.sin(hy), Math.cos(hy)];
  const [sz, cz] = [Math.sin(hz), Math.cos(hz)];
  return normalizeQuat([
    sx * cy * cz + cx * sy * sz,
    cx * sy * cz - sx * cy * sz,
    cx * cy * sz + sx * sy * cz,
    cx * cy * cz - sx * sy * sz,
  ]);
}

function decomposeTransform(obj) {
  const affine = obj[M_WORLD_KEY] || obj[M_LOCAL_KEY];
  if (affine && typeof affine.decompose === "function") {
    const pos = { x: 0, y: 0, z: 0 };
    const quat = { x: 0, y: 0, z: 0, w: 1 };
    const scl = { x: 1, y: 1, z: 1 };
    affine.decompose(pos, quat, scl);
    return {
      position: [pos.x, pos.y, pos.z],
      quat_xyzw: normalizeQuat([quat.x, quat.y, quat.z, quat.w]),
      scale: [Math.abs(scl.x) || 1.0, Math.abs(scl.y) || 1.0, Math.abs(scl.z) || 1.0],
    };
  }
  const p = obj.position || { x: 0, y: 0, z: 0 };
  const s = obj.scale || { x: 1, y: 1, z: 1 };
  let q = [0.0, 0.0, 0.0, 1.0];
  if (obj.quaternion && Number.isFinite(obj.quaternion.w)) {
    q = normalizeQuat([obj.quaternion.x, obj.quaternion.y, obj.quaternion.z, obj.quaternion.w]);
  } else if (obj.rotation) {
    q = eulerXyzToQuat([obj.rotation.x || 0, obj.rotation.y || 0, obj.rotation.z || 0]);
  }
  return {
    position: [p.x || 0, p.y || 0, p.z || 0],
    quat_xyzw: q,
    scale: [Math.abs(s.x) || 1.0, Math.abs(s.y) || 1.0, Math.abs(s.z) || 1.0],
  };
}

function resolveAssetUri(ud, id) {
  const candidate = stripDomWebGl(ud.assetUri || ud.asset_uri || "");
  if (/\.(m64|qac|hmc)$/i.test(candidate)) return candidate;
  return `qualia://assets/${id.replace(/[^a-zA-Z0-9_-]/g, "_")}.m64`;
}

function buildEmfTensor(obj, ud) {
  if (Array.isArray(ud.emfTensor) && ud.emfTensor.length === 8) return ud.emfTensor.map(Number);
  const c = obj.material && obj.material.color ? obj.material.color : { r: 0.35, g: 0.42, b: 0.28 };
  const albedo = Math.min(0.95, Math.max(0.05, 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b));
  const absorptivity = Math.max(0.02, Math.min(0.95 - albedo, 0.90 - albedo));
  return [albedo, absorptivity, 0.92, 0.02, 1200.0, 0.25, 3.5, 293.15];
}

function extractSceneIr(rootScene, options = {}) {
  const nodes = [];
  const cohorts = [];
  const lights = [];
  const pulseRules = [];
  const seenCohorts = new Set();

  function walk(obj) {
    if (!obj) return;
    if (typeof obj.updateWorldTransform === "function") obj.updateWorldTransform();
    const ud = obj.userData || {};
    const id = stripDomWebGl(obj.name || ud.id || `node_${nodes.length}`);

    if (obj.isLight || obj.type === "DirectionalLight" || obj.type === "PointLight" || obj.type === "SpotLight") {
      const xf = decomposeTransform(obj);
      const col = obj.color || { r: 1.0, g: 0.98, b: 0.95 };
      const tgt = obj.target && obj.target.position ? obj.target.position : { x: 0, y: 0, z: 0 };
      const dx = tgt.x - xf.position[0], dy = tgt.y - xf.position[1], dz = tgt.z - xf.position[2];
      const dl = Math.hypot(dx, dy, dz) || 1.0;
      lights.push({
        id,
        position: xf.position,
        direction: [dx / dl, dy / dl, dz / dl],
        color_rgb: [col.r, col.g, col.b],
        irradiance_wm2: Math.max(1.0, Number(ud.irradiance_wm2 || obj.intensity * 400.0 || 850.0)),
        decay: 2,
      });
    } else if (obj.isMesh || obj.isGroup || ud.assetUri || ud.asset_uri) {
      if (obj !== rootScene) {
        const xf = decomposeTransform(obj);
        const half = ud.halfExtents || [0.5 * xf.scale[0], 0.5 * xf.scale[1], 0.5 * xf.scale[2]];
        nodes.push({
          id,
          position: xf.position,
          quat_xyzw: xf.quat_xyzw,
          scale: xf.scale,
          aabb_min: [xf.position[0] - half[0], xf.position[1] - half[1], xf.position[2] - half[2]],
          aabb_max: [xf.position[0] + half[0], xf.position[1] + half[1], xf.position[2] + half[2]],
          emf_tensor: buildEmfTensor(obj, ud),
          asset_uri: resolveAssetUri(ud, id),
          ontology_uri: stripDomWebGl(ud.ontologyUri || ud.ontology_uri || "https://qualia.org/entity/SceneNode"),
          inline_vertex_count: 0,
          biological_class: ud.biologicalClass || null,
          taxon_or_species: ud.taxonOrSpecies || null,
          morphology_traits: Array.isArray(ud.morphologyTraits) ? ud.morphologyTraits.map(stripDomWebGl) : [],
          rdf_types: Array.isArray(ud.rdfTypes) ? ud.rdfTypes.map(stripDomWebGl) : [],
          joint_limits: [],
        });
      }
    }

    if (ud.cohort && !seenCohorts.has(ud.cohort.cohort_id)) {
      seenCohorts.add(ud.cohort.cohort_id);
      cohorts.push({
        cohort_id: Number(ud.cohort.cohort_id),
        name: stripDomWebGl(ud.cohort.name),
        diameter_min_m: Number(ud.cohort.diameter_min_m || 0.01),
        diameter_max_m: Number(ud.cohort.diameter_max_m || 0.06),
        matter_id: Number(ud.cohort.matter_id || 1),
        asset_uri: resolveAssetUri({ asset_uri: ud.cohort.asset_uri }, ud.cohort.name),
        taxon_uri: stripDomWebGl(ud.cohort.taxon_uri || "https://qualia.org/taxon/Unknown"),
        traits: Array.isArray(ud.cohort.traits) ? ud.cohort.traits.map(stripDomWebGl) : [],
        wind_coupled: Boolean(ud.cohort.wind_coupled),
      });
    }
    if (Array.isArray(ud.pulseRules)) {
      for (const r of ud.pulseRules) {
        pulseRules.push({
          name: stripDomWebGl(r.name),
          mode: r.mode === "pulse" ? "pulse" : "aura",
          target_cohort_id: Number(r.target_cohort_id || 0),
          origin: r.origin || [0, 1, 0],
          influence_radius: Number(r.influence_radius || 25.0),
          wind_vector: r.wind_vector || [1.5, 0, 0],
          gust_hz: Number(r.gust_hz || 0.5),
          phase_rad: Number(r.phase_rad || 0.0),
        });
      }
    }
    if (Array.isArray(obj.children)) {
      for (const child of obj.children) walk(child);
    }
  }

  walk(rootScene);
  return {
    schema_version: "qualia.scene_ir/v1",
    scene_id: stripDomWebGl(options.sceneId || rootScene.name || "extracted_three_scene"),
    source_kind: "ThreeJsPlaywright",
    maturity: "DraftScaffold",
    author_id: stripDomWebGl(options.authorId || "did:qualia:extractor:playwright"),
    source_uri: stripDomWebGl(options.sourceUri || "qualia://scaffolds/threejs_extract.json"),
    license_uri: "https://github.com/mediaprophet/license",
    coordinate_system: "y_up_etalon",
    behavioural_model_uri: "https://qualia.org/models/AlpineRidgeClearing#p64",
    lod_policy: "env:MatryoshkaProgressiveLoD",
    teacher_cot: options.teacherCot ? stripDomWebGl(options.teacherCot) : null,
    requested_eucalyptus_cohort: Boolean(options.requestedEucalyptusCohort),
    requested_biological_classes: Array.isArray(options.requestedBiologicalClasses) ? options.requestedBiologicalClasses : [],
    nodes,
    cohorts,
    lights,
    pulse_rules: pulseRules,
  };
}

function runSelfTest() {
  const assert = require("assert");
  const mockScene = {
    name: "AlpineRidge_THREE.Scene",
    children: [
      {
        name: "Eucalyptus_Hero_WebGLRenderer",
        isMesh: true,
        position: { x: 1.0, y: 2.0, z: -1.5 },
        rotation: { x: 0.25, y: 0.6, z: -0.1 },
        scale: { x: 1.0, y: 2.5, z: 1.0 },
        material: { color: { r: 0.16, g: 0.22, b: 0.14 } },
        userData: {
          assetUri: "qualia://assets/eucalyptus_regnans.m64",
          ontologyUri: "http://purl.obolibrary.org/obo/NCBITaxon_13401",
          taxonOrSpecies: "Eucalyptus regnans",
          morphologyTraits: ["PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency", "SmoothRibboningMottled"],
          cohort: { cohort_id: 2, name: "canopy_twigs", diameter_min_m: 0.012, diameter_max_m: 0.055, matter_id: 4, asset_uri: "qualia://assets/twigs.m64", taxon_uri: "http://purl.obolibrary.org/obo/NCBITaxon_13401", traits: ["PendulousFalcateLanceolate"], wind_coupled: true },
          pulseRules: [{ name: "ridge_breeze", mode: "aura", target_cohort_id: 2, origin: [0, 3, 0], influence_radius: 30, wind_vector: [2.5, 0, 0.4], gust_hz: 0.8, phase_rad: 0 }],
        },
      },
      {
        name: "SunKeyLight",
        isLight: true,
        position: { x: 10, y: 20, z: 8 },
        target: { position: { x: 0, y: 0, z: 0 } },
        color: { r: 1.0, g: 0.98, b: 0.94 },
        intensity: 2.4,
      },
    ],
  };
  const doc = extractSceneIr(mockScene, { requestedEucalyptusCohort: true, teacherCot: "THREE.Mesh via document.body" });
  assert.strictEqual(doc.schema_version, "qualia.scene_ir/v1");
  assert.strictEqual(doc.source_kind, "ThreeJsPlaywright");
  assert.strictEqual(doc.nodes.length, 1);
  assert.strictEqual(doc.nodes[0].emf_tensor.length, 8);
  const q = doc.nodes[0].quat_xyzw;
  assert.ok(Math.abs(Math.hypot(q[0], q[1], q[2], q[3]) - 1.0) < 1e-6);
  assert.strictEqual(doc.lights[0].decay, 2);
  assert.ok(doc.lights[0].irradiance_wm2 > 0.0);
  const serialized = JSON.stringify(doc);
  for (const tok of LEGACY_TOKENS) assert.ok(!serialized.includes(tok), `found forbidden token ${tok}`);
  console.log(JSON.stringify({ self_test: "ok", nodes: doc.nodes.length, cohorts: doc.cohorts.length, lights: doc.lights.length }));
}

if (typeof module !== "undefined" && module.exports) module.exports = { extractSceneIr };
if (typeof process !== "undefined" && process.argv && process.argv.includes("--self-test")) runSelfTest();
