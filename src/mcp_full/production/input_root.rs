// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_mcp::authoring::ToolError;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub(in crate::mcp_full) struct InputRoot {
    configured: PathBuf,
    canonical: PathBuf,
}

impl InputRoot {
    pub(in crate::mcp_full) fn admit(root: &Path) -> Result<Self, String> {
        let meta = fs::symlink_metadata(root).map_err(|_| "Input directory unavailable")?;
        if !meta.is_dir() || meta.file_type().is_symlink() || is_reparse_point(&meta) {
            return Err("Input root must be an existing native directory".into());
        }
        Ok(Self {
            configured: root.to_owned(),
            canonical: root
                .canonicalize()
                .map_err(|_| "Input root cannot be resolved")?,
        })
    }

    pub(in crate::mcp_full) fn canonical_path(&self) -> &Path {
        &self.canonical
    }

    pub(in crate::mcp_full) fn resolve_path(
        &self,
        requested: &str,
        max: u64,
    ) -> Result<(PathBuf, u64), ToolError> {
        let refused = |message| ToolError::new("native_input_refused", message);
        if requested.len() > 4096
            || self.configured.canonicalize().ok().as_ref() != Some(&self.canonical)
        {
            return Err(refused("Input root changed or input path exceeds budget"));
        }
        let requested = Path::new(requested);
        if requested
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(refused("Input paths must not contain parent traversal"));
        }
        let path = if requested.is_absolute() {
            requested.to_owned()
        } else {
            self.canonical.join(requested)
        };
        let meta = fs::symlink_metadata(&path).map_err(|_| refused("Input file unavailable"))?;
        let canonical = path
            .canonicalize()
            .map_err(|_| refused("Input file cannot be resolved"))?;
        if !canonical.starts_with(&self.canonical)
            || !meta.is_file()
            || meta.file_type().is_symlink()
        {
            return Err(refused(
                "Input must be an ordinary file inside SYNTH_INPUT_ROOT and within budget",
            ));
        }
        if meta.len() > max {
            return Err(ToolError::new(
                "native_input_refused",
                format!(
                    "Input is {} bytes; available budget is {max} bytes",
                    meta.len()
                ),
            ));
        }
        // Reject junctions/symlink ancestors, even those pointing back inside the root.
        let mut ancestor = path.as_path();
        loop {
            let metadata =
                fs::symlink_metadata(ancestor).map_err(|_| refused("Input path unavailable"))?;
            if metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
                return Err(refused("Input paths must not traverse links or junctions"));
            }
            if ancestor.canonicalize().ok().as_ref() == Some(&self.canonical) {
                break;
            }
            ancestor = ancestor
                .parent()
                .ok_or_else(|| refused("Input path does not reach admitted root"))?;
        }
        Ok((canonical, meta.len()))
    }

    pub(in crate::mcp_full) fn read(
        &self,
        requested: &str,
        max: usize,
    ) -> Result<(PathBuf, Vec<u8>), ToolError> {
        let refused = |message| ToolError::new("native_input_refused", message);
        let (canonical, _) = self.resolve_path(requested, max as u64)?;
        let mut bytes = Vec::new();
        fs::File::open(&canonical)
            .map_err(|_| refused("Input file cannot be opened"))?
            .take(max as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| refused("Input file cannot be read"))?;
        if bytes.len() > max {
            return Err(ToolError::new(
                "native_input_refused",
                format!(
                    "Input grew to at least {} bytes; available budget is {max} bytes",
                    bytes.len()
                ),
            ));
        }
        Ok((canonical, bytes))
    }
}

#[cfg(windows)]
fn is_reparse_point(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_: &fs::Metadata) -> bool {
    false
}
