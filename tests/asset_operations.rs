pub use qualia_core_db::{
    render::compile_10d::decode_10d_mesh,
    specialized_libs::computer_vision::cv::codecs::png_decode::decode_png,
};
pub use std::sync::atomic::{AtomicBool, Ordering};
pub use synth::production::{bundle_read_limits, ProducerRegistry, ProductionLimits, Resource};

pub const EXAMPLE: &str = include_str!("../examples/production.vibe");
pub const GRANT: &str = "requires [capability(\"capability.invoke\")];";

#[path = "asset_operations_suites/session_replay_and_rollback.rs"]
mod session_replay_and_rollback;

#[path = "asset_operations_suites/locus_glyph_and_ui_layout.rs"]
mod locus_glyph_and_ui_layout;

#[path = "asset_operations_suites/radiance_color_photo_and_psd.rs"]
mod radiance_color_photo_and_psd;

#[path = "asset_operations_suites/manifold_10d_emf_and_m64.rs"]
mod manifold_10d_emf_and_m64;

#[path = "asset_operations_suites/kinetics_acoustics_and_chronicle_mp4.rs"]
mod kinetics_acoustics_and_chronicle_mp4;

#[path = "asset_operations_suites/discourse_documents_and_charts.rs"]
mod discourse_documents_and_charts;

#[path = "asset_operations_suites/deterministic_hmc_reproducibility.rs"]
mod deterministic_hmc_reproducibility;

#[path = "asset_operations_suites/generative_locus_sdf_and_surface_gi.rs"]
mod generative_locus_sdf_and_surface_gi;

#[path = "asset_operations_suites/xpbd_navigation_vox0_and_diegetic_movie.rs"]
mod xpbd_navigation_vox0_and_diegetic_movie;

#[path = "asset_operations_suites/living_world_anatomy_and_continuum.rs"]
mod living_world_anatomy_and_continuum;

#[path = "asset_operations_suites/catalog_domain_and_actuation_coverage.rs"]
mod catalog_domain_and_actuation_coverage;
