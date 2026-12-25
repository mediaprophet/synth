// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::{tray_env::ProducedEnvironment, web_server::open_in_system_browser};
use aether::hospitality_components::{
    fauna_sensorium_label, format_micro_scale_label, hardware_tier_label, CommonsMaturityPill,
    HardwareTierBadgeBar, PresentationLensBar, SourceWhisperPanel,
};
use aether::hospitality_lens::{
    AssistiveMicroLensScale, CommonsMaturityBadgeSpec, FaunaSensoriumTag, HardwareTierPreviewTag,
    LiveLookDevRevision, PresentationLensKind, SereneHospitalityTokens, SourceWhisperToken,
};
use aether::prelude::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

pub(super) fn render_header(
    env: &ProducedEnvironment,
    status: &str,
    portal_url: &str,
    cancellation: Option<Arc<AtomicBool>>,
    mut message: Signal<String>,
) -> Element {
    let window_handle = aether_native::use_window();
    let portal_url_click = portal_url.to_owned();
    let operator_url_display = format!("{portal_url}/operator");
    let operator_url_click = operator_url_display.clone();
    let cancel_work = cancellation.clone();
    let has_cancel = cancellation.is_some();

    rsx! {
        header {
            style: "display: flex; align-items: center; justify-content: space-between; border-bottom: 1px solid #1e3330; padding-bottom: 14px; margin-bottom: 16px;",
            div {
                style: "display: flex; align-items: center; gap: 14px;",
                img {
                    src: "{env.emblem_svg_data_uri}",
                    width: "48",
                    height: "48",
                    alt: "Synth Emblem"
                }
                div {
                    h1 { style: "margin: 0; font-size: 21px;", "Webizen AI Synth · Human-Rights Asset, Ontology & MCP Studio" }
                    p { style: "margin: 4px 0 0 0; color: #8fb5a7; font-size: 12px;", "{status}" }
                }
            }
            div {
                style: "display: flex; gap: 8px; flex-wrap: wrap;",
                button {
                    style: "background: #0f293a; color: #7dd3fc; border: 1px solid #0284c7; border-radius: 6px; padding: 7px 12px; cursor: pointer;",
                    onclick: move |_| {
                        open_in_system_browser(&portal_url_click);
                        message.set(format!("Opened {} in system browser", portal_url_click));
                    },
                    "Open Browser Studio ({portal_url})"
                }
                button {
                    style: "background: #142523; color: #a7f3d0; border: 1px solid #2b4c46; border-radius: 6px; padding: 7px 12px; cursor: pointer;",
                    onclick: move |_| {
                        open_in_system_browser(&operator_url_click);
                        message.set(format!("Opened {operator_url_click}"));
                    },
                    "Operator ({operator_url_display})"
                }
                button {
                    style: "background: #132824; color: #a7f3d0; border: 1px solid #10b981; border-radius: 6px; padding: 7px 12px; cursor: pointer;",
                    onclick: move |_| {
                        window_handle.set_visible(false);
                        message.set("Window hidden to resident tray loop (browser server remains active)".into());
                    },
                    "Hide to Tray"
                }
                button {
                    style: "background: #2c1618; color: #fca5a5; border: 1px solid #ef4444; border-radius: 6px; padding: 7px 12px; cursor: pointer;",
                    disabled: !has_cancel,
                    onclick: move |_| {
                        if let Some(cancel) = &cancel_work {
                            cancel.store(true, Ordering::Release);
                            message.set("Cancellation requested for the current preparation".into());
                        }
                    },
                    "Cancel preparation"
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_banner_summary(
    env: &ProducedEnvironment,
    cat_count: usize,
    morphism_count: usize,
    nquin_count: usize,
    mcp_count: usize,
    provider_count: usize,
    pin_count: usize,
    model_count: usize,
) -> Element {
    rsx! {
        div {
            style: "display: flex; align-items: center; gap: 16px; margin-bottom: 16px;",
            img {
                src: "{env.banner_png_data_uri}",
                style: "width: 280px; height: 98px; border-radius: 10px; border: 1px solid #1e3330;",
                alt: "Synth Self-Produced Studio Banner"
            }
            div {
                style: "display: flex; gap: 10px; flex-wrap: wrap;",
                div { style: "background: #12211e; border: 1px solid #233e38; border-radius: 8px; padding: 10px 14px;",
                    p { style: "margin: 0; font-size: 11px; color: #8fb5a7;", "CATEGORICAL ONTOLOGY" }
                    p { style: "margin: 4px 0 0 0; font-size: 15px; font-weight: bold; color: #34d399;", "{cat_count} Cats · {morphism_count} Morphisms · {nquin_count} NQuins" }
                }
                div { style: "background: #12211e; border: 1px solid #233e38; border-radius: 8px; padding: 10px 14px;",
                    p { style: "margin: 0; font-size: 11px; color: #8fb5a7;", "UNIFIED MCP SUITE" }
                    p { style: "margin: 4px 0 0 0; font-size: 15px; font-weight: bold; color: #38bdf8;", "{mcp_count} Tools (QualiaDB 0.0.41 + Synth)" }
                }
                div { style: "background: #12211e; border: 1px solid #233e38; border-radius: 8px; padding: 10px 14px;",
                    p { style: "margin: 0; font-size: 11px; color: #8fb5a7;", "ETALON-VIBE SDK & LIVING WORLD" }
                    p { style: "margin: 4px 0 0 0; font-size: 15px; font-weight: bold; color: #fbbf24;", "{provider_count} SDK Providers · {pin_count} Anatomical Pins" }
                }
                div { style: "background: #12211e; border: 1px solid #233e38; border-radius: 8px; padding: 10px 14px;",
                    p { style: "margin: 0; font-size: 11px; color: #8fb5a7;", "LOCAL LLM VAULT ({env.vault_root})" }
                    p { style: "margin: 4px 0 0 0; font-size: 15px; font-weight: bold; color: #a7f3d0;", "{model_count} Models (Qwen3.5 & Gemma 4)" }
                }
            }
        }
    }
}

pub(super) fn render_lookdev_section(
    mut active_lens: Signal<PresentationLensKind>,
    mut micro_scale: Signal<Option<AssistiveMicroLensScale>>,
    mut lookdev_revision: Signal<LiveLookDevRevision>,
    maturity_badge: Signal<CommonsMaturityBadgeSpec>,
    mut source_whisper: Signal<SourceWhisperToken>,
    mut message: Signal<String>,
) -> Element {
    rsx! {
        section {
            "aria-label": "WP-SOTA-18 Look-Dev & Provenance",
            style: "display: grid; gap: 10px; padding: 12px 14px; margin-bottom: 16px; border-radius: 10px; background: #0f1c1b; border: 1px solid #1e3330;",
            div {
                style: "display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px;",
                PresentationLensBar {
                    active_lens: *active_lens.read(),
                    micro_scale: *micro_scale.read(),
                    hospitality: SereneHospitalityTokens::serene_default(),
                    on_select_lens: move |lens: PresentationLensKind| {
                        active_lens.set(lens);
                        lookdev_revision.with_mut(|rev| rev.set_lens(lens));
                        message.set(format!("Presentation lens: {}", lens.label()));
                    },
                    on_step_micro_scale: move |scale: AssistiveMicroLensScale| {
                        active_lens.set(PresentationLensKind::SpatialLens);
                        micro_scale.set(Some(scale));
                        lookdev_revision.with_mut(|rev| rev.set_micro_scale(scale));
                        message.set(format!(
                            "Assistive Micro Lens: {} ({})",
                            format_micro_scale_label(scale),
                            scale.meronymy_relation()
                        ));
                    },
                }
                div {
                    style: "display: inline-flex; align-items: center; flex-wrap: wrap; gap: 8px;",
                    CommonsMaturityPill {
                        spec: *maturity_badge.read(),
                        on_toggle_source_whisper: move |_| {
                            source_whisper.with_mut(|tok| tok.toggle());
                        },
                    }
                    SourceWhisperPanel {
                        token: source_whisper.read().clone(),
                        on_toggle: move |open: bool| {
                            source_whisper.with_mut(|tok| tok.open = open);
                        },
                    }
                }
            }
            HardwareTierBadgeBar {
                revision: *lookdev_revision.read(),
                on_select_tier: move |tier: HardwareTierPreviewTag| {
                    lookdev_revision.with_mut(|rev| rev.set_hardware_tier(tier));
                    message.set(format!("Look-Dev hardware tier: {}", hardware_tier_label(tier)));
                },
                on_select_sensorium: move |profile: FaunaSensoriumTag| {
                    lookdev_revision.with_mut(|rev| rev.set_fauna_sensorium(profile));
                    message.set(format!("Fauna sensorium: {}", fauna_sensorium_label(profile)));
                },
                on_toggle_cross_spectrum: move |enabled: bool| {
                    lookdev_revision.with_mut(|rev| rev.set_cross_spectrum_overlay(enabled));
                    message.set(format!(
                        "Assistive cross-spectrum overlay: {}",
                        if enabled { "ON" } else { "OFF" }
                    ));
                },
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_tab_bar(
    mut active_tab: Signal<String>,
    res_count: usize,
    cat_count: usize,
    morphism_count: usize,
    mcp_count: usize,
    provider_count: usize,
    pin_count: usize,
    model_count: usize,
) -> Element {
    rsx! {
        div {
            style: "display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 16px;",
            button {
                style: "background: #142523; color: #e5f1ea; border: 1px solid #2b4c46; border-radius: 6px; padding: 7px 12px;",
                onclick: move |_| active_tab.set("environment".into()),
                "1. Environment & Session ({res_count})"
            }
            button {
                style: "background: #142523; color: #e5f1ea; border: 1px solid #2b4c46; border-radius: 6px; padding: 7px 12px;",
                onclick: move |_| active_tab.set("ontology".into()),
                "2. Ontology ({cat_count} Cats · {morphism_count} Morphisms)"
            }
            button {
                style: "background: #142523; color: #e5f1ea; border: 1px solid #2b4c46; border-radius: 6px; padding: 7px 12px;",
                onclick: move |_| active_tab.set("mcp".into()),
                "3. MCP Tool Suite ({mcp_count})"
            }
            button {
                style: "background: #142523; color: #e5f1ea; border: 1px solid #2b4c46; border-radius: 6px; padding: 7px 12px;",
                onclick: move |_| active_tab.set("sdk".into()),
                "4. Etalon-Vibe SDK ({provider_count})"
            }
            button {
                style: "background: #142523; color: #e5f1ea; border: 1px solid #2b4c46; border-radius: 6px; padding: 7px 12px;",
                onclick: move |_| active_tab.set("living".into()),
                "5. Living-World & Cosmic ({pin_count} Pins)"
            }
            button {
                style: "background: #142523; color: #e5f1ea; border: 1px solid #2b4c46; border-radius: 6px; padding: 7px 12px;",
                onclick: move |_| active_tab.set("models".into()),
                "6. Local LLM Vault ({model_count})"
            }
        }
    }
}
