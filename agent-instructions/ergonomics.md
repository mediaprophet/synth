# ergonomics (2)

Human-factors reach envelopes, RULA/REBA musculoskeletal load audits, and inclusive universal-design verification.. Find: `synth_find q=ergonomics`.

**Category:** `[81] ergonomics` (`https://qualiadb.org/ext/qualia/ergonomics#`)  
**Object Space:** `AnthropometricEnvelope10D, PostureLoadScore, ReachWorkspace`  
**Owners / Crates:** `Hypermedia/vol3_pillar14_life_sciences::audit_rula_reba_niosh_cumulative_biomechanical_load`, `Hypermedia/vol3_pillar14_life_sciences::compute_reach_visibility_clearance_and_wearable_fit`

## Morphisms

| ID | Args | Summary |
|---|---|---|
| `qualia.ergonomics.audit_rula_reba_niosh_cumulative_biomechanical_load` | `load_mass_kg?, horiz_cm?, vert_cm?, asymmetry_deg?` | Evaluates workplace, cockpit, surgical, or VR interaction tasks across 5th-to-95th-percentile diverse human bodies: NIOSH lifting index, L4/L5 lumbosacral disc compression/shear, RULA/REBA posture scores, and localized m. |
| `qualia.ergonomics.compute_reach_visibility_clearance_and_wearable_fit` | `stature_p5_m?, stature_p95_m?, control_distance_m?, head_clearance_m?` | Generates 3D fingertip/foot Functional Reach Envelopes, driver/pilot Binocular Visibility Cones, wheelchair turning clearances, and Wearable/Helmet/Exoskeleton Fit maps across population shape manifolds. |

## Notes

Invoke via `capability.invoke` inside `synth_produce_present` or inspect typed QUDT v3.5.3 bounds and binary workspace handles (`Rgba`, `Mesh`, `.10d` `HOLO 0x0306`, `.q42` CBOR-LD `0xD9 0x05 0x01`, `.emf`, `.m64`) via `synth_operation_contracts`.

Back to [README.md](README.md) · contract [../AGENTS.md](../AGENTS.md)
