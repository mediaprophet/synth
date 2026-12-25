// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::{
    fs,
    io::{Read, Write},
    path::Path,
    sync::atomic::AtomicBool,
};
use crate::production::{Candidate, ProducerRegistry, ProductionLimits, ProductionSession, Resource};
use super::Options;

pub(super) fn parse_mib(text: &str) -> Result<u64, String> {
    text.parse::<u64>()
        .map_err(|_| format!("Byte budget must be a whole number of MiB: {text}"))
}

pub(super) fn mib_bytes(mib: u64) -> Result<usize, String> {
    let bytes = mib
        .checked_mul(1024 * 1024)
        .ok_or("Byte budget overflow")?;
    usize::try_from(bytes).map_err(|_| "Byte budget overflow".to_owned())
}

pub(super) fn read(path: &Path, max: usize) -> Result<Vec<u8>, String> {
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

pub(super) fn new_destination(path: &Path) -> Result<(), String> {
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

pub(super) fn export(candidate: &Candidate, directory: &Path) -> Result<(), String> {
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

pub(super) fn prepare_session(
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

pub(super) fn write_atomic_output_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if fs::symlink_metadata(path).is_ok() {
        return Err(format!("Refusing to overwrite existing output '{}'", path.display()));
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating parent dir '{}': {e}", parent.display()))?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("Refusing to write existing output '{}': {e}", path.display()))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| format!("Failed writing output '{}': {e}", path.display()))
}
