// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_previs::{
    decode_openexr2_scanline_image, encode_openexr2_aov6_guides, DecodedOpenExrImage,
    PrevisPixelGuide64,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::story::previs_and_burst::PrevisShotGuideDescriptor;

pub(super) fn sanitize_iri_slug(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = s.trim_matches('_');
    if trimmed.is_empty() {
        "story".to_string()
    } else {
        trimmed.to_string()
    }
}

pub(super) fn pixels_to_exr_bytes(
    width: u32,
    height: u32,
    frame: &[[f32; 4]],
    depth_z: Option<&[f32]>,
) -> Result<Vec<u8>, String> {
    let guides: Vec<PrevisPixelGuide64> = frame
        .iter()
        .enumerate()
        .map(|(idx, px)| {
            let z = depth_z
                .and_then(|dz| dz.get(idx).copied())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(4.0);
            PrevisPixelGuide64::from_raw_aov(
                *px,
                z,
                [0.0, 0.0, 1.0],
                [0.0, 0.0],
                1,
                1.0,
                1,
                1,
                false,
            )
        })
        .collect();
    encode_openexr2_aov6_guides(width, height, &guides)
}

fn collect_sorted_exr_in_dir(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("read `{}` failed: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exr"))
        })
        .collect();
    paths.sort();
    Ok(paths)
}

pub(super) fn collect_sorted_files_recursive_by_ext(
    dir: &Path,
    ext_lower: &str,
    out: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("read `{}` failed: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_sorted_files_recursive_by_ext(&p, ext_lower, out)?;
        } else if p.is_file()
            && p.extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case(ext_lower))
        {
            out.push(p);
        }
    }
    Ok(())
}

pub(super) struct LoadedExrSequence {
    pub shot_groups: Vec<Vec<DecodedOpenExrImage>>,
    pub width: usize,
    pub height: usize,
    pub source_mode: &'static str,
    pub total_frames: usize,
}

fn resolve_previs_guide_exr_path(root: &Path, shot: &PrevisShotGuideDescriptor) -> Option<PathBuf> {
    let canonical = root
        .join("previs/guides")
        .join(format!("{}_aov6.exr", shot.shot_id));
    if canonical.is_file() {
        return Some(canonical);
    }
    let raw = Path::new(&shot.guide_openexr_path);
    if raw.is_file()
        && raw
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().ends_with("_aov6.exr"))
    {
        return Some(raw.to_path_buf());
    }
    let rel = root.join(&shot.guide_openexr_path);
    if rel.is_file()
        && rel
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().ends_with("_aov6.exr"))
    {
        return Some(rel);
    }
    None
}

pub(super) fn load_real_exr_shots(
    root: &Path,
    shots: &[PrevisShotGuideDescriptor],
) -> Result<LoadedExrSequence, String> {
    let renders_dir = root.join("renders");
    let mut all_renders_exr = Vec::new();
    collect_sorted_files_recursive_by_ext(&renders_dir, "exr", &mut all_renders_exr)?;
    let has_renders_exr = !all_renders_exr.is_empty();

    let mut shot_paths: Vec<Vec<PathBuf>> = Vec::new();
    let source_mode: &'static str;

    if has_renders_exr {
        source_mode = "renders";
        if shots.is_empty() {
            let mut by_dir: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
            for p in all_renders_exr {
                let parent = p
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| renders_dir.clone());
                by_dir.entry(parent).or_default().push(p);
            }
            for (_, mut files) in by_dir {
                files.sort();
                shot_paths.push(files);
            }
        } else {
            for s in shots {
                let files = collect_sorted_exr_in_dir(&renders_dir.join(&s.shot_id))?;
                if files.is_empty() {
                    return Err(format!(
                        "fail-closed: missing rendered OpenEXR frames in `renders/{}`",
                        s.shot_id
                    ));
                }
                shot_paths.push(files);
            }
        }
    } else {
        source_mode = "previs_guides_aov6";
        let guides_dir = root.join("previs/guides");
        if shots.is_empty() {
            let mut guides: Vec<PathBuf> = collect_sorted_exr_in_dir(&guides_dir)?
                .into_iter()
                .filter(|p| {
                    p.file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|n| n.to_ascii_lowercase().ends_with("_aov6.exr"))
                })
                .collect();
            guides.sort();
            for g in guides {
                shot_paths.push(vec![g]);
            }
        } else {
            for s in shots {
                let gp = resolve_previs_guide_exr_path(root, s).ok_or_else(|| {
                    format!(
                        "fail-closed: no OpenEXR frames in `renders/{}` and missing fallback guide `previs/guides/{}_aov6.exr`",
                        s.shot_id, s.shot_id
                    )
                })?;
                shot_paths.push(vec![gp]);
            }
        }
    }

    if shot_paths.is_empty() || shot_paths.iter().all(Vec::is_empty) {
        return Err(
            "fail-closed: zero real OpenEXR 2.0 frames found in `renders/<shot_id>/*.exr` or `previs/guides/*_aov6.exr`"
                .to_string(),
        );
    }

    let mut shot_groups = Vec::with_capacity(shot_paths.len());
    let mut expected_dims: Option<(u32, u32)> = None;
    let mut total_frames = 0usize;

    for group in shot_paths {
        let mut decoded_group = Vec::with_capacity(group.len());
        for path in group {
            let bytes = fs::read(&path)
                .map_err(|e| format!("fail-closed: read OpenEXR `{}` failed: {e}", path.display()))?;
            let decoded = decode_openexr2_scanline_image(&bytes).map_err(|e| {
                format!(
                    "fail-closed: corrupt OpenEXR `{}`: {e}",
                    path.display()
                )
            })?;
            let rgba_non_finite = decoded
                .rgba
                .iter()
                .filter(|px| !px.iter().all(|c| c.is_finite()))
                .count();
            let depth_non_finite = decoded
                .depth_z
                .as_ref()
                .map_or(0, |dz| dz.iter().filter(|z| !z.is_finite()).count());
            if decoded.non_finite_count > 0 || rgba_non_finite > 0 || depth_non_finite > 0 {
                return Err(format!(
                    "fail-closed: OpenEXR `{}` contains non-finite (NaN/Inf) samples (channel_count={}, rgba_px={}, depth_z={})",
                    path.display(),
                    decoded.non_finite_count,
                    rgba_non_finite,
                    depth_non_finite
                ));
            }
            if decoded.width < 16 || decoded.height < 16 {
                return Err(format!(
                    "fail-closed: OpenEXR `{}` dimensions {}x{} below minimum 16x16 Anchor92 master floor",
                    path.display(),
                    decoded.width,
                    decoded.height
                ));
            }
            if let Some((ew, eh)) = expected_dims {
                if (decoded.width, decoded.height) != (ew, eh) {
                    return Err(format!(
                        "fail-closed: OpenEXR `{}` dimensions {}x{} mismatch sequence dimensions {ew}x{eh}",
                        path.display(),
                        decoded.width,
                        decoded.height
                    ));
                }
            } else {
                expected_dims = Some((decoded.width, decoded.height));
            }
            total_frames += 1;
            decoded_group.push(decoded);
        }
        shot_groups.push(decoded_group);
    }

    let (w, h) = expected_dims.ok_or_else(|| "no decoded OpenEXR dimensions".to_string())?;
    Ok(LoadedExrSequence {
        shot_groups,
        width: w as usize,
        height: h as usize,
        source_mode,
        total_frames,
    })
}
