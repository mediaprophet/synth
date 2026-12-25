// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Webizen AI Synth studio window and resident tray, using the Aether toolkit.
//!
//! Renders the full 6-pillar Synth Studio & Substantive Capabilities Workbench,
//! automatically starts the non-conflicting local HTTP browser server (`127.0.0.1:8787`),
//! supervises authenticated [`SynthHost`] sessions, inspects local `C:\LLM_files`
//! model residency (`Qwen` / `Gemma 4`), and supports hiding to the background.

use crate::{
    present_capabilities::FullCapabilitiesSnapshot,
    tray_env::{bootstrap_environment, ProducedEnvironment},
    web_server::spawn_background_server,
    SynthHost,
};
use aether::hospitality_lens::{
    AssistiveMicroLensScale, CommonsMaturityBadgeSpec, CommonsMaturityLevel,
    HardwareTierPreviewTag, LiveLookDevRevision, PcPaydownPolicyBadge, PresentationLensKind,
    SourceWhisperToken,
};
use aether::prelude::*;
use std::sync::{
    atomic::AtomicBool,
    Arc, Mutex,
};

mod chrome;
mod tabs;

use chrome::{render_banner_summary, render_header, render_lookdev_section, render_tab_bar};
use tabs::render_tab_body;

#[derive(Clone, Default)]
pub(super) struct View {
    pub(super) resources: Vec<String>,
    pub(super) status: String,
}

#[derive(Props, Clone)]
struct MonitorProps {
    host: Option<Arc<Mutex<SynthHost>>>,
    cancellation: Option<Arc<AtomicBool>>,
    environment: ProducedEnvironment,
    portal_url: String,
}

impl PartialEq for MonitorProps {
    fn eq(&self, other: &Self) -> bool {
        let host_eq = match (&self.host, &other.host) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let cancel_eq = match (&self.cancellation, &other.cancellation) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        host_eq
            && cancel_eq
            && self.portal_url == other.portal_url
            && self.environment.candidate_digest_hex == other.environment.candidate_digest_hex
    }
}

pub fn launch(host: Arc<Mutex<SynthHost>>) -> Result<(), String> {
    launch_with_cancellation(host, None)
}

pub fn launch_with_cancellation(
    host: Arc<Mutex<SynthHost>>,
    cancellation: Option<Arc<AtomicBool>>,
) -> Result<(), String> {
    host.try_lock()
        .map_err(|_| "Synth host is busy")?
        .inspect()?;
    crate::operator::branding::claim_toolkit_identity();
    let environment = bootstrap_environment()?;
    let portal_url =
        spawn_background_server(None).unwrap_or_else(|_| "http://127.0.0.1:8787".to_owned());
    let attributes = aether_native::WindowAttributes::default()
        .with_title(format!(
            "Webizen AI Synth · {} · Studio ({portal_url})",
            environment.mode.label()
        ))
        .with_surface_size(aether_native::LogicalSize::new(1280, 860));
    aether_native::launch_cfg_with_props(
        Monitor,
        MonitorProps {
            host: Some(host),
            cancellation,
            environment,
            portal_url,
        },
        Vec::new(),
        vec![Box::new(attributes)],
    );
    Ok(())
}

/// Launches the standalone Webizen AI Synth tray & studio environment produced by Synth itself
/// (`examples/tray_environment.vibe`) and starts the local browser interface on `127.0.0.1:8787`.
pub fn launch_standalone_environment(
    cancellation: Option<Arc<AtomicBool>>,
) -> Result<(), String> {
    crate::operator::branding::claim_toolkit_identity();
    let environment = bootstrap_environment()?;
    let portal_url =
        spawn_background_server(None).unwrap_or_else(|_| "http://127.0.0.1:8787".to_owned());
    let attributes = aether_native::WindowAttributes::default()
        .with_title(format!(
            "Webizen AI Synth · {} · {portal_url}",
            environment.mode.label()
        ))
        .with_surface_size(aether_native::LogicalSize::new(1280, 860));
    aether_native::launch_cfg_with_props(
        Monitor,
        MonitorProps {
            host: None,
            cancellation,
            environment,
            portal_url,
        },
        Vec::new(),
        vec![Box::new(attributes)],
    );
    Ok(())
}

/// Linux operator window over an already-running Studio HTTP listener (no second bind).
pub fn launch_operator_native(portal_url: String) -> Result<(), String> {
    crate::operator::branding::claim_toolkit_identity();
    let environment = bootstrap_environment()?;
    let attributes = aether_native::WindowAttributes::default()
        .with_title(format!(
            "Webizen AI Synth · {} · {portal_url}",
            environment.mode.label()
        ))
        .with_surface_size(aether_native::LogicalSize::new(1280, 860));
    aether_native::launch_cfg_with_props(
        Monitor,
        MonitorProps {
            host: None,
            cancellation: None,
            environment,
            portal_url,
        },
        Vec::new(),
        vec![Box::new(attributes)],
    );
    Ok(())
}

#[allow(non_snake_case)]
fn Monitor(props: MonitorProps) -> Element {
    let snap = use_hook(FullCapabilitiesSnapshot::collect);
    let cat_count = crate::production::assets::ontology::CATEGORIES.len();
    let mut view = use_signal(|| View {
        status: format!(
            "Mode: {} · Web Portal: {} · {} Ontology Cats ({} Morphisms) · {} MCP Tools · {} Vibe SDK Providers · {} Living-World Pins",
            props.environment.mode.label(),
            props.portal_url,
            cat_count,
            crate::production::assets::ontology::MORPHISMS.len(),
            props.environment.ecosystem.total_mcp_tools,
            props.environment.ecosystem.vibe_sdk_families,
            props.environment.ecosystem.living_world_entries,
        ),
        resources: props
            .environment
            .resources
            .iter()
            .map(|r| {
                format!(
                    "{} · {} · {} bytes · sha256:{}",
                    r.key,
                    r.kind,
                    r.bytes,
                    &r.sha256[..r.sha256.len().min(12)]
                )
            })
            .collect(),
    });
    let message = use_signal(String::new);
    let active_tab = use_signal(|| "environment".to_owned());
    let ontology_cat = use_signal(|| "all".to_owned());
    let mcp_domain = use_signal(|| "all".to_owned());
    let models_signal = use_signal(|| props.environment.discovered_models.clone());
    let active_lens = use_signal(|| PresentationLensKind::SpatialLens);
    let micro_scale = use_signal(|| Some(AssistiveMicroLensScale::default()));
    let lookdev_revision = use_signal(|| LiveLookDevRevision {
        hardware_tier: HardwareTierPreviewTag::H3Desktop,
        ..LiveLookDevRevision::default()
    });
    let maturity_badge =
        use_signal(|| CommonsMaturityBadgeSpec::from_level(CommonsMaturityLevel::M1, 0.92));
    let source_whisper = use_signal(|| {
        SourceWhisperToken::new(
            "urn:oa:annotation:synth:studio:lookdev",
            "did:q42:synth:studio:lookdev",
            "Webizen AI Synth · Timothy Charles Holborn",
            PcPaydownPolicyBadge::default(),
        )
        .unwrap_or_else(|_| SourceWhisperToken {
            annotation_uri: "urn:oa:annotation:synth:studio:lookdev".to_owned(),
            q42_did_anchor: "did:q42:synth:studio:lookdev".to_owned(),
            attributed_to: "Webizen AI Synth · Timothy Charles Holborn".to_owned(),
            open: false,
            paydown: PcPaydownPolicyBadge::default(),
        })
    });

    let polling = props.host.clone();
    let fallback_env = props.environment.clone();
    let portal_for_poll = props.portal_url.clone();

    use_future(move || {
        let host_opt = polling.clone();
        let env = fallback_env.clone();
        let portal = portal_for_poll.clone();
        async move {
            loop {
                if let Some(host) = &host_opt {
                    let next = match host.try_lock() {
                        Ok(h) => match h.inspect() {
                            Ok(s) => View {
                                status: format!(
                                    "Session {} ({:?}) · rev {} · {}@{} · {} · Portal {}",
                                    s.actor_subject,
                                    s.actor_kind,
                                    s.context.document.revision,
                                    s.producer,
                                    s.producer_version,
                                    env.mode.label(),
                                    portal
                                ),
                                resources: s
                                    .resources
                                    .iter()
                                    .map(|(key, kind, bytes)| {
                                        format!("{key} · {kind} · {bytes} bytes")
                                    })
                                    .collect(),
                            },
                            Err(_) => View {
                                status:
                                    "Native source or session unavailable; supervision controls held"
                                        .into(),
                                ..Default::default()
                            },
                        },
                        Err(_) => View {
                            status: "Agent operation running".into(),
                            ..Default::default()
                        },
                    };
                    view.set(next);
                }
                futures_timer::Delay::new(std::time::Duration::from_secs(1)).await;
            }
        }
    });

    let displayed = view.read().clone();
    let env = &props.environment;
    let tab = active_tab.read().clone();
    let selected_cat = ontology_cat.read().clone();
    let selected_dom = mcp_domain.read().clone();
    let current_models = models_signal.read().clone();

    let categories = snap.categories["categories"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let morphisms = snap.morphisms["morphisms"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let nquin_count = crate::production::assets::ontology::ONTOLOGY_NQUINS.len();
    let providers = snap.vibe_sdk["providers"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let pins = snap.living_world["pins"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    rsx! {
        main {
            style: "font-family: system-ui, sans-serif; background: #0b1318; color: #e5f1ea; min-height: 100vh; padding: 22px;",
            {render_header(env, &displayed.status, &props.portal_url, props.cancellation.clone(), message)}
            {render_banner_summary(
                env,
                cat_count,
                morphisms.len(),
                nquin_count,
                snap.mcp_tools.len(),
                providers.len(),
                pins.len(),
                current_models.len(),
            )}
            {render_lookdev_section(
                active_lens,
                micro_scale,
                lookdev_revision,
                maturity_badge,
                source_whisper,
                message,
            )}
            {render_tab_bar(
                active_tab,
                displayed.resources.len(),
                cat_count,
                morphisms.len(),
                snap.mcp_tools.len(),
                providers.len(),
                pins.len(),
                current_models.len(),
            )}
            {render_tab_body(
                &tab,
                env,
                &props.portal_url,
                &displayed,
                cat_count,
                nquin_count,
                &categories,
                &morphisms,
                &selected_cat,
                ontology_cat,
                &snap,
                &selected_dom,
                mcp_domain,
                &providers,
                &pins,
                &current_models,
                models_signal,
                message,
            )}
            p { role: "status", style: "color: #34d399; margin-top: 14px;", "{message}" }
        }
    }
}
