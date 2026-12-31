//! General-purpose VibeScript authoring, pluggable asset production and native HMC packaging.
//! Domain-specific generators implement [`production::AssetProducer`].
#![recursion_limit = "256"]
#[cfg(not(target_arch = "wasm32"))]
pub mod auto_realism;
pub mod agent;
pub mod agent_index;
pub mod burst_offload;
pub mod changelog_licensing;
#[cfg(not(target_arch = "wasm32"))]
pub mod cli;
pub mod h6_master_export;
mod host;
pub mod inverse_polish;
pub mod mcp_full;
pub mod model_validation;
pub mod my_agents_provenance;
#[cfg(feature = "native-ui")]
pub mod native_ui;
#[cfg(not(target_arch = "wasm32"))]
pub mod operator;
#[cfg(not(target_arch = "wasm32"))]
pub mod pipeline_bridges;
#[cfg(not(target_arch = "wasm32"))]
pub mod pq_tls;
pub mod present;
pub mod present_3d;
pub mod present_capabilities;
pub mod present_portal;
pub mod present_project;
pub mod present_qac;
pub mod present_style;
pub mod production;
pub mod project;
#[cfg(not(target_arch = "wasm32"))]
pub mod providers;
pub mod session_admission;
#[cfg(not(target_arch = "wasm32"))]
pub mod story;
#[cfg(not(target_arch = "wasm32"))]
pub mod substrate_compiler;
pub mod tray_env;
pub mod upgrade_assets;
pub mod vibe_runtime;
pub mod wasm_lite;
pub mod web_server;
pub use host::{HostSnapshot, NativeContext, NativeOutputRoot, SavedCandidate, SynthHost};
pub use my_agents_provenance::{
    validate_directory_asset_readiness, ContractedAgentInstrumentReceipt, CooperativeWorkScopeKind,
    DirectoryAssetReadinessContext, MyAgentsAssetProvenanceEnvelope, ProvenanceLicensingRegime,
    QarConstructAttemptCost,
};
