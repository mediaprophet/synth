// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Shared CLI entry point for `synth` and `synth-atlas` binaries.

#[path = "../asset_cli/mod.rs"]
mod asset_cli;
#[cfg(all(feature = "preview", not(target_arch = "wasm32")))]
#[path = "../native_preview/mod.rs"]
mod native_preview;

mod commands;
mod gamification;
#[cfg(not(target_arch = "wasm32"))]
mod semantic_cli;

use commands::{run_convert_3d_cli, run_gpu_cli, run_serve_cli, run_validate_model_cli};
#[cfg(not(target_arch = "wasm32"))]
use semantic_cli::{run_bioportal_cli, run_compile_q42_cli, run_sparql_cli};

pub(crate) fn is_synth_audit_argv0(argv0: Option<&str>) -> bool {
    let Some(raw) = argv0 else {
        return false;
    };
    std::path::Path::new(raw)
        .file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|stem| stem.eq_ignore_ascii_case("synth-audit"))
}

pub fn run() {
    crate::session_admission::init_gpu_policy_on_startup();
    let argv0 = std::env::args().next();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if is_synth_audit_argv0(argv0.as_deref()) {
        #[cfg(not(target_arch = "wasm32"))]
        let audit_res = if args.is_empty() {
            synth_audit::cli::run_cli_args(&["--help".into()])
        } else {
            synth_audit::cli::run_cli_args(&args)
        };
        #[cfg(target_arch = "wasm32")]
        let audit_res: Result<(), String> = Err("synth-audit requires a native build".to_owned());
        if let Err(error) = audit_res {
            eprintln!("synth-audit: {error}");
            std::process::exit(1);
        }
        return;
    }
    let result = if args.is_empty() || args.as_slice() == ["--help"] {
        println!("Synth commands:\n  find            Search QualiaDB/Etalon/Hypermedia morphisms and MCP tools (synth find xpbd)\n  capabilities    Inspect the admitted Vibe SDK providers and the product card (development tool)\n  ontology        Inspect the category-theoretic ontology taxonomy and morphisms\n  operations      List shared-library asset operations and ontological contracts\n  profiles        List available production profiles\n  mcp             Run the comprehensive QualiaDB + Synth MCP JSON-RPC 2.0 server over stdio\n  mcp-tools       Print the unified QualiaDB + Synth MCP tool catalogue as JSON\n  story           Multi-scene storytelling pipeline (init, ingest, adapt-audience, bible, script, previs, burst, assemble)
  gamification    Zero-float gamification, scoring, awards, league, bench, project & referee CLI (mission|score|awards|league|bench|project|referee|audit-evidence|space-spectral)\n  env             Bootstrap and inspect Synth's self-produced tray & studio environment\n  serve           Run the local Synth Studio HTTP workbench (default: 8787)\n  operator        Webizen AI Synth operator at /operator\n  workspace       Configure external production output root (e.g. C:\\synth-output), project/run layout, and garbage cleanup\n  gpu             Inspect or select GPU adapter preference (discrete-only, discrete, integrated, name:<gpu>) and backend (vulkan, cuda, dx12, metal, gl)\n  bookmark        Semantic datasource bookmarks in .synth/\n  colab           Google Colab Ultra heavy-compute burst extension (TRELLIS.2-4B 3D O-Voxel & High-RAM .q42 compilation)\n  job             Download / wrap / compile jobs with a scheduler\n  compile         Compile an ontology/RDF file (.owl/.rdf/.xml/.n3/.ttl/.nt/.nq/.trig/.jsonld/.yaml) into a .q42 volume via QualiaDB\n  sparql          Query a .q42 volume, resident graph, or remote/bookmarked SPARQL endpoint\n  update          Check GitHub tags; verify/apply a signed release\n  convert-3d      Convert an existing 3D file (.glb/.gltf, .obj, .stl, legacy .10d) to Holographic .10d v2 + license contract\n  cook-dag        Cook a Master .hmc procedural material DAG on demand at tier H0..H6 (512..16384/UDIM) without mutating the Master\n  qprod           9-stage v1.9 production pipeline (init, status, advance, accept, seal) for Characterized Form, Characterized Place, Chronicle & Weave\n  upgrade-assets  Batch-upgrade legacy .10d/.hmc/.m64/.q42.yaml/.n3 assets with .qar backups, PNG->KTX2 cooking, flora LOD rebinding & OntologicalIndex verification\n  build-cotter-watercourse  Emit deterministic 610 m Cotter River spline-ribbon .hmc (--out-hmc) and optional Cotter Bend catchment-600m.m64 (--out-catchment-m64)\n  burst-offload   Read-only Master burst render/bake dispatch and CNSA 2.0 QECP-87 derived-cache receipt verification (WP-SOTA-20)\n  h6-master-export  Arbitrary-resolution N-tile 16-bit OpenEXR, < 1 LSB seam gate, OUT-05 Harding < 3 Hz gate, CMAF & HOA/WFS .qac export (WP-SOTA-22)\n  hero-materials  32-material hero library list/validate/compile and Phase 3 vertical slice packager (WP-SOTA-19)\n  auto-realism    Zero-prompt 36-technique PBR/spectral/cinematography & 11-guild foliage/flora/fungi/lichen/bryophyte/kelp pipeline\n  audit           General-purpose, JavaScript-free, VibeScript-driven audit & pure-CDP browser suite (vibe, check, preflight, diff, inspect, serve, codebase)\n  validate-model  Run computational model form validation (REQ-8.1)\n  verify-outputs  Run multi-format output & render verification (REQ-9.1)\n  scaffold|forge|arena  P64 specialist scaffold transpiler, forge emitter, and 5-gate arena verifier (requires --features p64-forge)\n  changelog       Inspect or update signed SVN-style changelog & dual-regime license contract (REQ-6)\n  sessions        Inspect multi-agent resource admission slots & GPU runtime profile (REQ-4 & REQ-5)\n  tray            Launch the Webizen AI Synth resident tray & studio (requires native-ui feature)\n  produce         Generate or strictly reopen an asset HMC\n  present         Generate a self-contained HTML showcase for Antigravity / Browser Preview\n  preview         Render .10d PNGs and interactive HTML turntable/motion scrubber");
        asset_cli::run(&["--help".into()])
    } else if args.first().is_some_and(|arg| arg == "cook-dag") {
        crate::production::svt_cook::run_cook_dag_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "qprod") {
        crate::production::qprod_pipeline::run_qprod_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "upgrade-assets") {
        crate::upgrade_assets::run_upgrade_assets_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "build-cotter-watercourse") {
        asset_cli::run_build_cotter_watercourse_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "burst-offload") {
        crate::pipeline_bridges::run_burst_offload_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "h6-master-export") {
        crate::pipeline_bridges::run_h6_master_export_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "hero-materials") {
        crate::pipeline_bridges::run_hero_materials_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "auto-realism") {
        crate::auto_realism::run_auto_realism_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "audit") {
        #[cfg(not(target_arch = "wasm32"))]
        {
            synth_audit::cli::run_cli_args(&args[1..])
        }
        #[cfg(target_arch = "wasm32")]
        {
            Err("`synth audit` requires a native build".to_owned())
        }
    } else if args.first().is_some_and(|arg| arg == "story") {
        crate::story::run_story_cli(&args[1..])
    } else if args.first().is_some_and(|arg| {
        matches!(
            arg.as_str(),
            "gamification"
                | "mission"
                | "score"
                | "awards"
                | "league"
                | "bench"
                | "project"
                | "referee"
                | "audit-evidence"
                | "space-spectral"
        )
    }) {
        gamification::run_gamification_cli(&args)
    } else if args.first().is_some_and(|arg| arg == "gpu") {
        run_gpu_cli(&args)
    } else if args.as_slice() == ["--version"] || args.as_slice() == ["version"] {
        println!(
            "{}",
            serde_json::to_string_pretty(&crate::session_admission::build_identity_and_drift_report()).unwrap()
        );
        Ok(())
    } else if args.first().is_some_and(|arg| arg == "sessions") {
        let report = serde_json::json!({
            "sessions": crate::session_admission::session_admission_status(),
            "gpu_runtime_profile": crate::session_admission::detect_runtime_and_gpu_profile(None),
            "build_identity": crate::session_admission::build_identity_and_drift_report(),
        });
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
        Ok(())
    } else if args.first().is_some_and(|arg| arg == "verify-outputs") {
        if args.get(1..).is_some_and(|rest| rest.iter().any(|a| a == "--help" || a == "-h")) {
            println!("Usage: synth verify-outputs [EXPORT_DIR]\n  Recursively verifies .10d, .hmc, .q42, .m64, .emf, .png, .svg, and media outputs up to depth 4.");
            Ok(())
        } else {
            let dir = args.get(1).cloned().unwrap_or_else(|| ".".into());
            crate::model_validation::verify_multi_format_outputs(serde_json::json!({ "export_dir": dir }))
                .map(|rep| println!("{}", serde_json::to_string_pretty(&rep).unwrap()))
        }
    } else if args.first().is_some_and(|arg| arg == "validate-model") {
        run_validate_model_cli(&args)
    } else if args.first().is_some_and(|arg| arg == "changelog") {
        if args.get(1..).is_some_and(|rest| rest.iter().any(|a| a == "--help" || a == "-h")) {
            println!("Usage: synth changelog [PROJECT_DIR]\n  Inspect signed SVN-style changelog and dual-regime license contract.");
            Ok(())
        } else {
            let dir = args.get(1).cloned();
            crate::changelog_licensing::dispatch_changelog_license_mcp(serde_json::json!({
                "action": "inspect",
                "project_dir": dir
            }))
            .map(|rep| println!("{}", serde_json::to_string_pretty(&rep).unwrap()))
        }
    } else if args.first().is_some_and(|arg| arg == "convert-3d") {
        run_convert_3d_cli(&args)
    } else if args.first().is_some_and(|arg| arg == "find") {
        let q = args[1..].join(" ");
        if q.trim().is_empty() {
            Err("Usage: synth find <keyword>   e.g. synth find xpbd".into())
        } else {
            println!(
                "{}",
                serde_json::to_string_pretty(&crate::agent_index::search(&q, 20)).unwrap()
            );
            Ok(())
        }
    } else if args.as_slice() == ["capabilities"] {
        crate::vibe_runtime::inspect().and_then(|report| {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
            );
            Ok(())
        })
    } else if args.first().is_some_and(|arg| arg == "ontology") {
        let category = args.get(1).map(String::as_str);
        let payload = if category.is_some() {
            crate::production::assets::ontology::morphisms_json(category)
        } else {
            serde_json::json!({
                "categories": crate::production::assets::ontology::categories_json(),
                "morphisms": crate::production::assets::ontology::morphisms_json(None),
            })
        };
        println!("{}", serde_json::to_string_pretty(&payload).unwrap());
        Ok(())
    } else if args.as_slice() == ["operations"] {
        println!(
            "{}",
            serde_json::to_string_pretty(&crate::production::assets::catalogue()).unwrap()
        );
        Ok(())
    } else if args.as_slice() == ["profiles"] {
        for (id, version) in crate::production::ProducerRegistry::with_builtins().profiles() {
            println!("{id}@{version}");
        }
        Ok(())
    } else if args.as_slice() == ["mcp"] {
        crate::mcp_full::run_standalone_stdio()
    } else if args.as_slice() == ["mcp-tools"] {
        println!(
            "{}",
            serde_json::to_string_pretty(&crate::mcp_full::catalogue_json()).unwrap()
        );
        Ok(())
    } else if args.first().is_some_and(|arg| arg == "env") {
        crate::tray_env::bootstrap_environment().and_then(|env| {
            if args.len() == 3 && args[1] == "--present" {
                std::fs::write(&args[2], env.showcase_html.as_bytes())
                    .map_err(|e| e.to_string())?;
            } else if args.len() != 1 {
                return Err("Usage: synth env [--present OUT.html]".to_owned());
            }
            let report = crate::tray_env::environment_report_json()?;
            println!(
                "{}",
                serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
            );
            Ok(())
        })
    } else if args.first().is_some_and(|arg| arg == "serve") {
        run_serve_cli(&args)
    } else if args.first().is_some_and(|arg| arg == "operator") {
        crate::operator::run_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "workspace") {
        crate::operator::workspace::run_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "bookmark") {
        crate::operator::bookmarks::run_cli(&args[1..])
    } else if args.first().is_some_and(|arg| arg == "bioportal") {
        #[cfg(not(target_arch = "wasm32"))]
        {
            run_bioportal_cli(&args[1..])
        }
        #[cfg(target_arch = "wasm32")]
        {
            Err("synth bioportal is only available on native targets".to_owned())
        }
    } else if args.first().is_some_and(|arg| arg == "colab") {
        #[cfg(not(target_arch = "wasm32"))]
        {
            crate::mcp_full::colab::run_cli(&args[1..])
        }
        #[cfg(target_arch = "wasm32")]
        {
            Err("synth colab is only available on native targets".to_owned())
        }
    } else if args.first().is_some_and(|arg| arg == "job") {
        crate::operator::jobs::run_cli(&args[1..])
    } else if args
        .first()
        .is_some_and(|arg| arg == "compile" || arg == "compile-q42")
    {
        #[cfg(not(target_arch = "wasm32"))]
        {
            run_compile_q42_cli(&args[1..])
        }
        #[cfg(target_arch = "wasm32")]
        {
            Err("synth compile is only available on native targets".to_owned())
        }
    } else if args
        .first()
        .is_some_and(|arg| arg == "sparql" || arg == "query" || arg == "query-sparql")
    {
        #[cfg(not(target_arch = "wasm32"))]
        {
            run_sparql_cli(&args[1..])
        }
        #[cfg(target_arch = "wasm32")]
        {
            Err("synth sparql is only available on native targets".to_owned())
        }
    } else if args.first().is_some_and(|arg| arg == "update") {
        crate::operator::update::run_cli(&args[1..])
    } else if args.as_slice() == ["tray"] {
        #[cfg(feature = "native-ui")]
        {
            crate::native_ui::launch_standalone_environment(None)
        }
        #[cfg(not(feature = "native-ui"))]
        {
            Err("Webizen AI Synth tray & studio requires building with `--features native-ui` (use `synth env` to inspect the self-produced environment)".to_owned())
        }
    } else if args.first().is_some_and(|arg| arg == "preview") {
        #[cfg(all(feature = "preview", not(target_arch = "wasm32")))]
        {
            native_preview::run(&args[1..])
        }
        #[cfg(any(not(feature = "preview"), target_arch = "wasm32"))]
        {
            Err("Native `.10d` preview requires a native build with --features preview".to_owned())
        }
    } else if args.first().is_some_and(|arg| matches!(arg.as_str(), "scaffold" | "forge" | "arena")) {
        run_p64_forge_subcommand(&args)
    } else {
        asset_cli::run(&args)
    };
    if let Err(error) = result {
        eprintln!("Synth: {error}");
        std::process::exit(1);
    }
}

fn run_p64_forge_subcommand(args: &[String]) -> Result<(), String> {
    #[cfg(not(feature = "p64-forge"))]
    {
        let _ = args;
        Err("`synth scaffold|forge|arena` requires building with `--features p64-forge` (or run `cargo test -p synth-p64-forge`)".to_owned())
    }
    #[cfg(feature = "p64-forge")]
    {
        let cmd = args.first().map(String::as_str).unwrap_or("");
        if args.get(1..).is_some_and(|rest| synth_p64_forge::cli::has_help_flag(cmd, rest)) {
            println!("{}", synth_p64_forge::cli::usage_for(cmd)?);
            return Ok(());
        }
        synth_p64_forge::cli::run_p64_subcommand(args)
    }
}

#[cfg(test)]
mod tests {
    use super::is_synth_audit_argv0;

    #[test]
    fn is_synth_audit_argv0_matches_expected_names_only() {
        assert!(is_synth_audit_argv0(Some("synth-audit")));
        assert!(is_synth_audit_argv0(Some("synth-audit.exe")));
        assert!(is_synth_audit_argv0(Some("SYNTH-AUDIT.EXE")));
        assert!(is_synth_audit_argv0(Some(
            r"C:\Users\Hp\AppData\Local\Programs\Webizen AI Synth\synth-audit.exe"
        )));
        assert!(is_synth_audit_argv0(Some("/usr/bin/synth-audit")));
        assert!(!is_synth_audit_argv0(Some("synth")));
        assert!(!is_synth_audit_argv0(Some("synth.exe")));
        assert!(!is_synth_audit_argv0(Some("synth-mcp.exe")));
        assert!(!is_synth_audit_argv0(None));
    }
}
