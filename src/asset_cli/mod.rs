// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::poet_host::invoke::studio_store::checkpoint::{self as io, ExpectedFile};
use std::{path::PathBuf, sync::atomic::AtomicBool};
use crate::production::{ProducerRegistry, ProductionLimits};

mod cotter;
mod io_session;
#[cfg(test)]
mod tests;

pub use cotter::run_build_cotter_watercourse_cli;
use io_session::{
    export, mib_bytes, new_destination, parse_mib, prepare_session, read, write_atomic_output_file,
};

pub(super) const USAGE: &str = "synth produce [--profile files] [--quality-profile preview|production16|authoring|exhibit] [--project SLUG [--run-id ID]] --source FILE.vibe [--source EDIT.vibe ...] [--input KEY KIND FILE ...] [--resource-mib N] [--total-mib N] [--package-mib N] [--out NEW.hmc] [--export-dir NEW_DIR] [--present NEW.html]\nsynth produce --reopen SAVED.hmc --out NEW.hmc [--export-dir NEW_DIR] [--present NEW.html]\nsynth present [--profile files] [--quality-profile preview|production16|authoring|exhibit] --source FILE.vibe [--source EDIT.vibe ...] [--input KEY KIND FILE ...] --out NEW.html\nsynth present --reopen SAVED.hmc --out NEW.html";

pub(super) enum CommandMode {
    Produce,
    PresentOnly,
}

pub(super) struct Options {
    pub(super) mode: CommandMode,
    pub(super) profile: Option<String>,
    pub(super) quality_profile: String,
    pub(super) sources: Vec<PathBuf>,
    pub(super) inputs: Vec<(String, String, PathBuf)>,
    pub(super) reopen: Option<PathBuf>,
    pub(super) out: PathBuf,
    pub(super) export: Option<PathBuf>,
    pub(super) present: Option<PathBuf>,
    pub(super) resource_mib: Option<u64>,
    pub(super) total_mib: Option<u64>,
    pub(super) package_mib: Option<u64>,
}

pub(super) fn parse(args: &[String]) -> Result<Options, String> {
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
