// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::{
    present_capabilities::{classify_mcp_domain, format_bytes_human, FullCapabilitiesSnapshot},
    tray_env::{discover_local_models, DiscoveredModel, ProducedEnvironment},
};
use aether::prelude::*;
use serde_json::Value;

use super::View;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_tab_body(
    tab: &str,
    env: &ProducedEnvironment,
    portal_url: &str,
    displayed: &View,
    cat_count: usize,
    nquin_count: usize,
    categories: &[Value],
    morphisms: &[Value],
    selected_cat: &str,
    mut ontology_cat: Signal<String>,
    snap: &FullCapabilitiesSnapshot,
    selected_dom: &str,
    mut mcp_domain: Signal<String>,
    providers: &[Value],
    pins: &[Value],
    current_models: &[DiscoveredModel],
    mut models_signal: Signal<Vec<DiscoveredModel>>,
    mut message: Signal<String>,
) -> Element {
    if tab == "environment" {
        rsx! {
            section {
                h2 { "Self-Produced Tray & Studio Environment (examples/tray_environment.vibe)" }
                p { "Domains: World of God (Flora · Fauna · Biosphere · Space) · World of Man (Cars · Streets · Houses · BIM) · World of Mind (↳ Creative Works [schema:CreativeWork] · ↳ Software & Systems [schema:SoftwareApplication])" }
                p { "Candidate SHA-256: {env.candidate_digest_hex} · Local Web Workbench: {portal_url}" }
                for res in env.resources.iter() {
                    p { "{res.key} · {res.kind} · {res.bytes} bytes · sha256:{res.sha256}" }
                }
                h3 { "Active Host Session Resources" }
                for resource in displayed.resources.iter() {
                    p { "{resource}" }
                }
            }
        }
    } else if tab == "ontology" {
        rsx! {
            section {
                h2 { "Categorical Ontology · {cat_count} Categories · {morphisms.len()} Morphisms · {nquin_count} NQuin48 Triples" }
                div {
                    style: "display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px;",
                    button {
                        style: "background: #18302c; color: #6ee7b7; border: 1px solid #10b981; border-radius: 4px; padding: 4px 10px;",
                        onclick: move |_| ontology_cat.set("all".into()),
                        "All ({morphisms.len()})"
                    }
                    for cat in categories.iter() {
                        {
                            let cid = cat["id"].as_str().unwrap_or("").to_owned();
                            let cid_click = cid.clone();
                            let cnt = cat["admitted_morphism_count"].as_u64().unwrap_or(0);
                            rsx! {
                                button {
                                    style: "background: #142523; color: #e5f1ea; border: 1px solid #2b4c46; border-radius: 4px; padding: 4px 10px;",
                                    onclick: move |_| ontology_cat.set(cid_click.clone()),
                                    "{cid} ({cnt})"
                                }
                            }
                        }
                    }
                }
                for m in morphisms.iter().filter(|m| selected_cat == "all" || m["category"].as_str() == Some(selected_cat)) {
                    {
                        let id = m["id"].as_str().unwrap_or("");
                        let cat = m["category"].as_str().unwrap_or("");
                        let dom = m["agentic_utility"]["domain"].as_str().unwrap_or("");
                        let cod = m["agentic_utility"]["codomain"].as_str().unwrap_or("");
                        let summary = m["summary"].as_str().unwrap_or("");
                        rsx! {
                            div {
                                style: "background: #12211e; border: 1px solid #1f3833; border-radius: 6px; padding: 8px 12px; margin-bottom: 6px;",
                                p { style: "margin: 0; font-weight: bold; color: #34d399;", "{id} [{cat}] — {summary}" }
                                p { style: "margin: 3px 0 0 0; font-size: 12px; color: #9ab5a7;", "Domain: {dom} -> Codomain: {cod}" }
                            }
                        }
                    }
                }
            }
        }
    } else if tab == "mcp" {
        rsx! {
            section {
                h2 { "Unified QualiaDB 0.0.41 + Synth MCP Suite ({snap.mcp_tools.len()} Tools)" }
                div {
                    style: "display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px;",
                    for (dom_id, label) in [
                        ("all", "All Tools"),
                        ("synth-authoring", "Synth & Studio Authoring"),
                        ("vibe-sdk", "VibeScript & WGSL Forge"),
                        ("living-cosmic", "Living-World & Cosmic (0.0.41)"),
                        ("semantic-logic", "SPARQL, SHACL & Modalities"),
                        ("science-sim", "Sim, Geo, Vision, Audio & Quantum"),
                    ] {
                        {
                            let d = dom_id.to_owned();
                            rsx! {
                                button {
                                    style: "background: #142523; color: #e5f1ea; border: 1px solid #2b4c46; border-radius: 4px; padding: 4px 10px;",
                                    onclick: move |_| mcp_domain.set(d.clone()),
                                    "{label}"
                                }
                            }
                        }
                    }
                }
                for tool in snap.mcp_tools.iter().filter(|t| selected_dom == "all" || classify_mcp_domain(&t.name) == selected_dom) {
                    div {
                        style: "background: #12211e; border: 1px solid #1f3833; border-radius: 6px; padding: 8px 12px; margin-bottom: 6px;",
                        p { style: "margin: 0; font-weight: bold; color: #38bdf8;", "{tool.name} [{classify_mcp_domain(&tool.name)}]" }
                        p { style: "margin: 3px 0 0 0; font-size: 12px; color: #9ab5a7;", "{tool.description}" }
                    }
                }
            }
        }
    } else if tab == "sdk" {
        rsx! {
            section {
                h2 { "Admitted Etalon-Vibe SDK Providers ({providers.len()} Providers · 5-Field NQuin48 Parity Verified)" }
                for p in providers.iter() {
                    {
                        let alias = p["alias"].as_str().unwrap_or("");
                        let iri = p["iri"].as_str().unwrap_or("");
                        let quins = p["ontology_records"].as_u64().unwrap_or(0);
                        let fns = p["functions"].as_array().cloned().unwrap_or_default();
                        let fn_list: Vec<String> = fns.iter().filter_map(|f| f["path"].as_str().map(str::to_owned)).collect();
                        rsx! {
                            div {
                                style: "background: #12211e; border: 1px solid #1f3833; border-radius: 6px; padding: 8px 12px; margin-bottom: 6px;",
                                p { style: "margin: 0; font-weight: bold; color: #34d399;", "vibe:0.3/{alias} ({quins} NQuin48 triples · {fn_list.len()} functions) — {iri}" }
                                p { style: "margin: 3px 0 0 0; font-size: 12px; color: #9ab5a7;", "{fn_list.join(\" · \")}" }
                            }
                        }
                    }
                }
            }
        }
    } else if tab == "living" {
        rsx! {
            section {
                h2 { "Living-World Biological/Anatomical Engine ({pins.len()} Canonical Pins) & Omniversal Cosmic Coordinates (OCS v2.2.0)" }
                p { "Botanical Golden Angle: 2.399963 rad · Eucalyptus Pipe Exponent: 2.49 · Vertebrate Max Joints: 64 (Cyclic RMF) · Celestial Reference: Earth & Mars (J2000)" }
                for pin in pins.iter() {
                    {
                        let pid = pin["pin_id"].as_str().unwrap_or("");
                        let curie = pin["curie"].as_str().unwrap_or("");
                        let term = pin["scientific_term"].as_str().unwrap_or("");
                        let scale = pin["scale"].as_u64().unwrap_or(0);
                        rsx! {
                            div {
                                style: "background: #12211e; border: 1px solid #1f3833; border-radius: 6px; padding: 7px 12px; margin-bottom: 5px;",
                                p { style: "margin: 0; font-size: 13px;", "{pid} [Scale {scale} · {curie}] — {term}" }
                            }
                        }
                    }
                }
            }
        }
    } else {
        rsx! {
            section {
                div {
                    style: "display: flex; align-items: center; justify-content: space-between;",
                    h2 { "Local LLM Model Vault · {env.vault_root}" }
                    button {
                        style: "background: #132824; color: #a7f3d0; border: 1px solid #10b981; border-radius: 6px; padding: 6px 12px; cursor: pointer;",
                        onclick: move |_| {
                            let (_, refreshed) = discover_local_models();
                            let cnt = refreshed.len();
                            models_signal.set(refreshed);
                            message.set(format!("Rescanned vault: {cnt} model artifacts discovered"));
                        },
                        "Rescan Vault"
                    }
                }
                p { "Target architectures: Qwen3.5-4B/9B-NVFP4, Qwen3.6-35B-A3B-NVFP4, Gemma-4-E4B-NVFP4, Gemma-4-26B-A4B-NVFP4" }
                for DiscoveredModel { name, family, format, path, size_bytes } in current_models.iter() {
                    div {
                        style: "background: #12211e; border: 1px solid #1f3833; border-radius: 6px; padding: 8px 12px; margin-bottom: 6px;",
                        p { style: "margin: 0; font-weight: bold; color: #fbbf24;", "{name} [{family} · {format}] — {format_bytes_human(*size_bytes)}" }
                        p { style: "margin: 3px 0 0 0; font-size: 12px; color: #9ab5a7;", "{path}" }
                    }
                }
            }
        }
    }
}
