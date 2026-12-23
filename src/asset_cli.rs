use qualia_core_db::poet_host::invoke::studio_store::checkpoint::{self as io, ExpectedFile};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
use crate::production::{Candidate, ProducerRegistry, ProductionLimits, ProductionSession, Resource};

const USAGE: &str = "synth produce [--profile files] [--quality-profile preview|production16|authoring|exhibit] [--project SLUG [--run-id ID]] --source FILE.vibe [--source EDIT.vibe ...] [--input KEY KIND FILE ...] [--resource-mib N] [--total-mib N] [--package-mib N] [--out NEW.hmc] [--export-dir NEW_DIR] [--present NEW.html]\nsynth produce --reopen SAVED.hmc --out NEW.hmc [--export-dir NEW_DIR] [--present NEW.html]\nsynth present [--profile files] [--quality-profile preview|production16|authoring|exhibit] --source FILE.vibe [--source EDIT.vibe ...] [--input KEY KIND FILE ...] --out NEW.html\nsynth present --reopen SAVED.hmc --out NEW.html";

enum CommandMode {
    Produce,
    PresentOnly,
}

struct Options {
    mode: CommandMode,
    profile: Option<String>,
    quality_profile: String,
    sources: Vec<PathBuf>,
    inputs: Vec<(String, String, PathBuf)>,
    reopen: Option<PathBuf>,
    out: PathBuf,
    export: Option<PathBuf>,
    present: Option<PathBuf>,
    resource_mib: Option<u64>,
    total_mib: Option<u64>,
    package_mib: Option<u64>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mode = match args.first().map(String::as_str) {
        Some("produce") => CommandMode::Produce,
        Some("present") => CommandMode::PresentOnly,
        _ => return Err(USAGE.into()),
    };
    let mut profile = None;
    let mut quality_profile = None;
    let mut sources = Vec::new();
    let mut inputs = Vec::new();
    let mut reopen = None;
    let mut out = None;
    let mut export = None;
    let mut present = None;
    let mut resource_mib = None;
    let mut total_mib = None;
    let mut package_mib = None;
    let mut project_slug: Option<String> = None;
    let mut run_id: Option<String> = None;
    let mut i = 1;
    let value = |i: usize| {
        args.get(i)
            .filter(|s| !s.is_empty() && !s.starts_with("--"))
            .cloned()
            .ok_or_else(|| USAGE.to_owned())
    };
    while i < args.len() {
        match args[i].as_str() {
            "--source" => {
                sources.push(value(i + 1)?.into());
                i += 2;
            }
            "--profile" if profile.is_none() => {
                profile = Some(value(i + 1)?);
                i += 2;
            }
            "--quality-profile" if quality_profile.is_none() => {
                quality_profile = Some(value(i + 1)?);
                i += 2;
            }
            "--reopen" if reopen.is_none() => {
                reopen = Some(value(i + 1)?.into());
                i += 2;
            }
            "--out" if out.is_none() => {
                out = Some(value(i + 1)?.into());
                i += 2;
            }
            "--export-dir" if matches!(mode, CommandMode::Produce) && export.is_none() => {
                export = Some(value(i + 1)?.into());
                i += 2;
            }
            "--present" if matches!(mode, CommandMode::Produce) && present.is_none() => {
                present = Some(value(i + 1)?.into());
                i += 2;
            }
            "--input" => {
                inputs.push((value(i + 1)?, value(i + 2)?, value(i + 3)?.into()));
                i += 4;
            }
            "--resource-mib" if resource_mib.is_none() => {
                resource_mib = Some(parse_mib(&value(i + 1)?)?);
                i += 2;
            }
            "--total-mib" if total_mib.is_none() => {
                total_mib = Some(parse_mib(&value(i + 1)?)?);
                i += 2;
            }
            "--package-mib" if package_mib.is_none() => {
                package_mib = Some(parse_mib(&value(i + 1)?)?);
                i += 2;
            }
            "--project" if matches!(mode, CommandMode::Produce) && project_slug.is_none() => {
                project_slug = Some(value(i + 1)?);
                i += 2;
            }
            "--run-id" if matches!(mode, CommandMode::Produce) && run_id.is_none() => {
                run_id = Some(value(i + 1)?);
                i += 2;
            }
            _ => return Err(USAGE.into()),
        }
    }
    if reopen.is_some() && (profile.is_some() || !sources.is_empty() || !inputs.is_empty())
        || reopen.is_none() && sources.is_empty()
    {
        return Err(
            "Supply source/input/profile for generation, or only --reopen for strict replay".into(),
        );
    }
    if let Some(slug) = project_slug.as_deref() {
        let root = crate::operator::workspace::effective_output_root().ok_or_else(|| {
            "Configure a workspace root first (`synth workspace set-root C:\\synth-output`) or set SYNTH_OUTPUT_ROOT".to_owned()
        })?;
        let run = crate::operator::workspace::allocate_project_run(&root, slug, run_id.as_deref())?;
        println!("Synth workspace run allocated: {}", run.run_dir.display());
        if out.is_none() {
            out = Some(run.artifacts_dir.join(format!("{}.hmc", run.project)));
        }
        if export.is_none() {
            export = Some(run.artifacts_dir.join("export"));
        }
        if present.is_none() {
            present = Some(run.previews_dir.join(format!("{}.html", run.project)));
        }
    }
    Ok(Options {
        mode,
        profile,
        quality_profile: quality_profile.unwrap_or_else(|| "production16".into()),
        sources,
        inputs,
        reopen,
        out: out.ok_or(USAGE)?,
        export,
        present,
        resource_mib,
        total_mib,
        package_mib,
    })
}

fn parse_mib(text: &str) -> Result<u64, String> {
    text.parse::<u64>()
        .map_err(|_| format!("Byte budget must be a whole number of MiB: {text}"))
}

fn mib_bytes(mib: u64) -> Result<usize, String> {
    let bytes = mib
        .checked_mul(1024 * 1024)
        .ok_or("Byte budget overflow")?;
    usize::try_from(bytes).map_err(|_| "Byte budget overflow".to_owned())
}

fn read(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err("Input must be a regular file".into());
    }
    if meta.len() > max as u64 {
        return Err(format!("Input is {} bytes; available budget is {max} bytes", meta.len()));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > max {
        return Err(format!("Input grew to at least {} bytes; available budget is {max} bytes", bytes.len()));
    }
    Ok(bytes)
}

fn new_destination(path: &Path) -> Result<(), String> {
    if fs::symlink_metadata(path).is_ok() {
        return Err(format!("Output already exists: {}", path.display()));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.is_dir() || path.file_name().is_none() {
        return Err("Output parent must exist".into());
    }
    Ok(())
}

fn export(candidate: &Candidate, directory: &Path) -> Result<(), String> {
    fs::create_dir(directory).map_err(|e| e.to_string())?;
    for resource in candidate.outputs() {
        let path = directory.join(&resource.key);
        fs::create_dir_all(path.parent().ok_or("Missing export parent")?)
            .map_err(|e| e.to_string())?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        file.write_all(&resource.bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn prepare_session(
    options: &Options,
    registry: &ProducerRegistry,
    limits: &ProductionLimits,
    cancel: &AtomicBool,
) -> Result<ProductionSession, String> {
    if let Some(path) = &options.reopen {
        registry.reopen(&read(path, limits.package_bytes)?, limits.clone(), cancel)
    } else {
        if options.inputs.len() > limits.resources
            || options.sources.len() as u64 > limits.source.revisions
        {
            return Err("Input/source count exceeds limits".into());
        }
        let mut inputs = Vec::new();
        let mut total = 0usize;
        for (key, kind, path) in &options.inputs {
            let bytes = read(path, limits.resource_bytes)?;
            total = total
                .checked_add(bytes.len())
                .ok_or("Input size overflow")?;
            if total > limits.total_resource_bytes {
                return Err("Input bytes exceed limits".into());
            }
            inputs.push(Resource {
                key: key.clone(),
                kind: kind.clone(),
                bytes,
            });
        }
        let mut session = registry.session(
            options.profile.as_deref().unwrap_or("files"),
            inputs,
            limits.clone(),
        )?;
        for path in &options.sources {
            let retained = session.sources().iter().try_fold(0usize, |n, source| n.checked_add(source.len())).ok_or("Source history overflow")?;
            let available = session.limits().source.retained_source_bytes.saturating_sub(retained).min(session.limits().source.submission_bytes);
            let bytes = read(path, available)?;
            session.submit(
                std::str::from_utf8(&bytes).map_err(|_| "Source must be UTF-8")?,
                cancel,
            )?;
        }
        Ok(session)
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    if args == ["--help"] || args == ["produce", "--help"] || args == ["present", "--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let options = parse(args)?;
    new_destination(&options.out)?;
    match options.mode {
        CommandMode::Produce => {
            if options.out.extension().and_then(|v| v.to_str()) != Some("hmc") {
                return Err("Output must use .hmc".into());
            }
        }
        CommandMode::PresentOnly => {
            if options.out.extension().and_then(|v| v.to_str()) != Some("html") {
                return Err("Presentation output must use .html".into());
            }
        }
    }
    if let Some(path) = &options.export {
        new_destination(path)?;
    }
    if let Some(path) = &options.present {
        new_destination(path)?;
        if path.extension().and_then(|v| v.to_str()) != Some("html") {
            return Err("Presentation output must use .html".into());
        }
    }
    let mut limits = ProductionLimits::for_quality_profile(&options.quality_profile)?;
    if let Some(mib) = options.resource_mib {
        limits.resource_bytes = mib_bytes(mib)?;
    }
    if let Some(mib) = options.total_mib {
        limits.total_resource_bytes = mib_bytes(mib)?;
    }
    if let Some(mib) = options.package_mib {
        limits.package_bytes = mib_bytes(mib)?;
    }
    let cancel = AtomicBool::new(false);
    let registry = ProducerRegistry::with_builtins();
    let session = prepare_session(&options, &registry, &limits, &cancel)?;
    let candidate = session.candidate().ok_or("No candidate")?;
    // Verify a fresh source replay before creating any output.
    registry.reopen(candidate.bundle(), limits.clone(), &cancel)?;

    if matches!(options.mode, CommandMode::PresentOnly) {
        let html = crate::present::render_session_html(&session)?;
        crate::present::write_presentation_file(&options.out, &html, limits.package_bytes)?;
        println!(
            "Synth {}/{} presentation written: {}",
            session.profile().0,
            session.profile().1,
            options.out.display()
        );
        return Ok(());
    }

    let saved = io::save_bundle(
        &options.out,
        candidate.bundle(),
        ExpectedFile::Absent,
        limits.package_bytes,
    )?;
    println!(
        "Synth {}/{} candidate saved: {}",
        session.profile().0,
        session.profile().1,
        saved.path.display()
    );
    println!(
        "SHA-256: {}; outputs: {}; revision: {}",
        candidate.sha256(),
        candidate.outputs().len(),
        candidate.revision()
    );
    if let Some(warning) = saved.durability_warning {
        eprintln!("{warning}");
    }
    if let Some(directory) = options.export {
        export(candidate, &directory)?;
        println!("Exported: {}", directory.display());
    }
    if let Some(present_path) = options.present {
        let html = crate::present::render_session_html(&session)?;
        crate::present::write_presentation_file(&present_path, &html, limits.package_bytes)?;
        println!("Presented: {}", present_path.display());
    }
    Ok(())
}

pub const BUILD_COTTER_WATERCOURSE_USAGE: &str =
    "Usage: synth build-cotter-watercourse --out-hmc <PATH> [--out-catchment-m64 <PATH>] [--hydrology-q42 <PATH>] [--water-optics-emf <PATH>] [--chunks-per-axis <1..16>]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildCotterWatercourseArgs {
    pub out_hmc: PathBuf,
    pub out_catchment_m64: Option<PathBuf>,
    pub hydrology_q42: Option<PathBuf>,
    pub water_optics_emf: Option<PathBuf>,
    pub chunks_per_axis: usize,
}

pub fn parse_build_cotter_watercourse_args(
    args: &[String],
) -> Result<BuildCotterWatercourseArgs, String> {
    let mut out_hmc: Option<PathBuf> = None;
    let mut out_catchment_m64: Option<PathBuf> = None;
    let mut hydrology_q42: Option<PathBuf> = None;
    let mut water_optics_emf: Option<PathBuf> = None;
    let mut chunks_per_axis: usize = 1;

    let mut i = 0usize;
    while i < args.len() {
        let next_val = |idx: usize, flag: &str| -> Result<&String, String> {
            let v = args
                .get(idx + 1)
                .ok_or_else(|| format!("{flag} requires a value. {BUILD_COTTER_WATERCOURSE_USAGE}"))?;
            if v.trim().is_empty() || v.starts_with("--") {
                return Err(format!("{flag} requires a non-empty path/value. {BUILD_COTTER_WATERCOURSE_USAGE}"));
            }
            Ok(v)
        };
        match args[i].as_str() {
            "--out-hmc" if out_hmc.is_none() => {
                out_hmc = Some(PathBuf::from(next_val(i, "--out-hmc")?));
                i += 2;
            }
            "--out-catchment-m64" if out_catchment_m64.is_none() => {
                out_catchment_m64 = Some(PathBuf::from(next_val(i, "--out-catchment-m64")?));
                i += 2;
            }
            "--hydrology-q42" if hydrology_q42.is_none() => {
                hydrology_q42 = Some(PathBuf::from(next_val(i, "--hydrology-q42")?));
                i += 2;
            }
            "--water-optics-emf" if water_optics_emf.is_none() => {
                water_optics_emf = Some(PathBuf::from(next_val(i, "--water-optics-emf")?));
                i += 2;
            }
            "--chunks-per-axis" => {
                let raw = next_val(i, "--chunks-per-axis")?;
                let parsed = raw
                    .parse::<usize>()
                    .map_err(|_| format!("Invalid --chunks-per-axis '{raw}' (expected 1..=16)"))?;
                if !(1..=16).contains(&parsed) {
                    return Err(format!("--chunks-per-axis {parsed} out of 1..=16 range"));
                }
                chunks_per_axis = parsed;
                i += 2;
            }
            other => {
                return Err(format!(
                    "Unknown build-cotter-watercourse flag '{other}'. {BUILD_COTTER_WATERCOURSE_USAGE}"
                ));
            }
        }
    }

    let out_hmc = out_hmc.ok_or_else(|| {
        format!("Missing required --out-hmc <PATH>. {BUILD_COTTER_WATERCOURSE_USAGE}")
    })?;
    if let Some(ref m64_p) = out_catchment_m64 {
        if m64_p == &out_hmc {
            return Err("--out-hmc and --out-catchment-m64 must point to distinct files".into());
        }
    }
    Ok(BuildCotterWatercourseArgs {
        out_hmc,
        out_catchment_m64,
        hydrology_q42,
        water_optics_emf,
        chunks_per_axis,
    })
}

fn write_atomic_output_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating parent dir '{}': {e}", parent.display()))?;
    }
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("cotter-out");
    let tmp = path.with_file_name(format!(".{fname}.tmp.{}", std::process::id()));
    fs::write(&tmp, bytes)
        .map_err(|e| format!("Failed writing temporary file '{}': {e}", tmp.display()))?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Failed renaming '{}' -> '{}': {e}", tmp.display(), path.display()));
    }
    Ok(())
}

/// Deterministic CLI subcommand `synth build-cotter-watercourse` (`WP-12`, `WP-13`, `WP-49`).
pub fn run_build_cotter_watercourse_cli(args: &[String]) -> Result<(), String> {
    use asset_production_vibe::cotter_watercourse::build_cotter_river_water_hmc;
    use asset_production_vibe::hmc_toc_metadata::decode_hmc_entry_meta;
    use asset_production_vibe::m64_domain_emitters::{
        catchment_strata::{build_cotter_bend_catchment_m64, CotterCatchmentM64Config},
        validate_domain_m64_bytes, M64EntityDomain,
    };

    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{BUILD_COTTER_WATERCOURSE_USAGE}");
        return Ok(());
    }
    let parsed = parse_build_cotter_watercourse_args(args)?;
    let max_opt_bytes = 64 * 1024 * 1024;
    let q42_bytes = match &parsed.hydrology_q42 {
        Some(p) => Some(read(p, max_opt_bytes)?),
        None => None,
    };
    let emf_bytes = match &parsed.water_optics_emf {
        Some(p) => Some(read(p, max_opt_bytes)?),
        None => None,
    };

    let hmc_bytes = build_cotter_river_water_hmc(q42_bytes.as_deref(), emf_bytes.as_deref())?;
    let reader = qualia_core_db::bundle::BundleReader::parse(&hmc_bytes)
        .map_err(|e| format!("Generated Cotter River .hmc failed BundleReader verification: {e}"))?;
    if !reader.is_page_aligned_4096() {
        return Err("Generated Cotter River .hmc missing 4096-byte page alignment".into());
    }
    let water_entry = reader
        .entry("geometry/water-surface.10d")
        .ok_or("Generated Cotter River .hmc missing geometry/water-surface.10d")?;
    let toc_meta = water_entry
        .meta
        .as_deref()
        .ok_or_else(|| "Generated Cotter River .hmc missing CBOR TOC BundleEntry.meta".to_string())
        .and_then(decode_hmc_entry_meta)?;
    if toc_meta.inline_envelope.is_none() {
        return Err("Generated Cotter River .hmc missing TOC inline_envelope".into());
    }
    write_atomic_output_file(&parsed.out_hmc, &hmc_bytes)?;
    let hmc_sha256 = crate::upgrade_assets::discover::sha256_hex(&hmc_bytes);

    let catchment_report = if let Some(ref m64_path) = parsed.out_catchment_m64 {
        let cfg = CotterCatchmentM64Config {
            chunks_per_axis: parsed.chunks_per_axis,
            ..CotterCatchmentM64Config::default()
        };
        let m64_bytes = build_cotter_bend_catchment_m64(&cfg)?;
        let summary =
            validate_domain_m64_bytes(&m64_bytes, Some(M64EntityDomain::GeologicalTerrain))?;
        write_atomic_output_file(m64_path, &m64_bytes)?;
        serde_json::json!({
            "path": m64_path.display().to_string(),
            "bytes": m64_bytes.len(),
            "sha256": crate::upgrade_assets::discover::sha256_hex(&m64_bytes),
            "chunk_count": summary.chunk_count,
            "total_records": summary.total_records,
            "chunk_record_mode": summary.chunk_record_mode,
            "elevation_datum_ahd_m": summary.elevation_datum[0],
            "spatial_origin_lat_lon": summary.spatial_origin,
        })
    } else {
        serde_json::Value::Null
    };

    let receipt = serde_json::json!({
        "schema": "qualia.synth.cotter-watercourse/v1",
        "hmc_path": parsed.out_hmc.display().to_string(),
        "hmc_bytes": hmc_bytes.len(),
        "hmc_sha256": hmc_sha256,
        "reach_z_range_m": [-305.0, 305.0],
        "bank_skirt_tuck_m": 0.8,
        "inline_envelope": toc_meta.inline_envelope,
        "catchment_m64": catchment_report,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[cfg(test)]
mod quality_profile_tests {
    use super::*;
    #[test]
    fn help_and_parser_expose_the_shared_bounded_quality_profiles() {
        assert!(USAGE.contains("--quality-profile preview|production16|authoring"));
        let options = parse(&["produce","--source","fixture.vibe","--out","fixture.hmc","--quality-profile","production16"].map(String::from)).unwrap();
        assert_eq!(options.quality_profile,"production16");
        let limits = ProductionLimits::for_quality_profile(&options.quality_profile).unwrap();
        assert_eq!(limits.resource_bytes,128*1024*1024);
        assert_eq!(limits.asset_work_units,2_000_000_000);
        let authoring = ProductionLimits::for_quality_profile("authoring").unwrap();
        assert_eq!(authoring.total_resource_bytes, limits.total_resource_bytes);
        let defaulted = parse(&["produce","--source","fixture.vibe","--out","fixture.hmc"].map(String::from)).unwrap();
        assert_eq!(defaulted.quality_profile,"production16");
        assert!(ProductionLimits::for_quality_profile("unbounded").is_err());
    }

    #[test]
    fn build_cotter_watercourse_cli_writes_verified_610m_hmc_and_catchment_m64() {
        let dir = std::env::temp_dir().join(format!(
            "synth-wp49-cotter-cli-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let hmc_path = dir.join("lush-woodland-water.hmc");
        let m64_path = dir.join("catchment-600m.m64");

        run_build_cotter_watercourse_cli(&[
            "--out-hmc".into(),
            hmc_path.display().to_string(),
            "--out-catchment-m64".into(),
            m64_path.display().to_string(),
        ])
        .expect("run_build_cotter_watercourse_cli");

        let hmc_bytes = fs::read(&hmc_path).expect("hmc written");
        let bundle = qualia_core_db::bundle::BundleReader::parse(&hmc_bytes).unwrap();
        assert!(bundle.is_page_aligned_4096());
        assert!(bundle.entry("geometry/water-surface.10d").is_some());

        let m64_bytes = fs::read(&m64_path).expect("catchment m64 written");
        let sum = asset_production_vibe::m64_domain_emitters::validate_domain_m64_bytes(
            &m64_bytes,
            Some(asset_production_vibe::m64_domain_emitters::M64EntityDomain::GeologicalTerrain),
        )
        .expect("valid geological strata m64");
        assert!((sum.elevation_datum[0] - 531.40).abs() < 0.05);

        let _ = fs::remove_dir_all(&dir);
    }
}
