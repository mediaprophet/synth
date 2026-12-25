// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Project workbench HTML: working vs delivered files, and user annotations.

use crate::{
    present_portal::{self, PORTAL_BOOT_JS, QUALIA_SHELL_SRC},
    present_style::SYNTH_STUDIO_CSS,
    project::{current, Annotation},
};
use serde_json::{json, Value};

mod html;
#[cfg(test)]
mod tests;

use html::page;

/// Deterministic spatial review anchor rebasing across `.hmc` revisions (`CE-WP-5`).
///
/// Classifies each [`Annotation`] into:
/// - `"preserved"` when the `.hmc` SHA-256 digest is unchanged (with valid coordinates) or
///   when an unpinned semantic `file` + `aspect` annotation moves across revisions,
/// - `"rebased_within_tolerance"` when `screen_pin_uv` + semantic `aspect` survive across a
///   changed `.hmc` digest within `max_uv_drift_m` (or a whole-file unpinned note carries forward),
/// - `"ambiguous_needs_human_review"` when coordinates are invalid/out-of-bounds, a screen pin
///   lacks a semantic `aspect` on a changed `.hmc`, `file` is empty, or `max_uv_drift_m` is tighter
///   than the minimum cross-revision rebase envelope (`1e-5` m).
pub fn rebase_project_review_anchors(
    annotations: &[Annotation],
    old_hmc_sha256: &str,
    new_hmc_sha256: &str,
    max_uv_drift_m: f64,
) -> Value {
    const MIN_REBASE_DRIFT_TOLERANCE_M: f64 = 1e-5;
    let tol = if max_uv_drift_m.is_finite() && max_uv_drift_m >= 0.0 {
        max_uv_drift_m
    } else {
        0.0
    };
    let old_clean = old_hmc_sha256.trim();
    let new_clean = new_hmc_sha256.trim();
    let same_revision = !old_clean.is_empty()
        && !new_clean.is_empty()
        && old_clean.eq_ignore_ascii_case(new_clean);

    let mut preserved_count = 0usize;
    let mut rebased_count = 0usize;
    let mut ambiguous_count = 0usize;
    let mut anchors = Vec::with_capacity(annotations.len());

    for ann in annotations {
        let file_present = !ann.file.trim().is_empty();
        let aspect_present = !ann.aspect.trim().is_empty();
        let uv_valid = ann.screen_pin_uv.is_none_or(|[u, v]| {
            u.is_finite()
                && v.is_finite()
                && (0.0..=1.0).contains(&u)
                && (0.0..=1.0).contains(&v)
        });
        let camera_valid = ann.camera_yaw.is_none_or(|x| x.is_finite())
            && ann.camera_pitch.is_none_or(|x| x.is_finite())
            && ann
                .camera_distance
                .is_none_or(|d| d.is_finite() && d > 0.0);
        let time_valid = ann.time_seconds.is_none_or(|t| t.is_finite() && t >= 0.0);

        let (status, reason, estimated_uv_drift_m) =
            if !file_present || !uv_valid || !camera_valid || !time_valid {
                ambiguous_count += 1;
                (
                    "ambiguous_needs_human_review",
                    "missing file or non-finite/out-of-bounds spatial/temporal anchor",
                    None,
                )
            } else if same_revision {
                preserved_count += 1;
                (
                    "preserved",
                    "hmc revision digest unchanged",
                    ann.screen_pin_uv.map(|_| 0.0),
                )
            } else if ann.screen_pin_uv.is_none() {
                if aspect_present {
                    preserved_count += 1;
                    (
                        "preserved",
                        "semantic file/aspect anchor without screen_pin_uv",
                        None,
                    )
                } else {
                    rebased_count += 1;
                    (
                        "rebased_within_tolerance",
                        "whole-file review anchor carried across hmc revision",
                        None,
                    )
                }
            } else if !aspect_present {
                ambiguous_count += 1;
                (
                    "ambiguous_needs_human_review",
                    "screen_pin_uv on modified hmc lacks semantic aspect anchor",
                    None,
                )
            } else if tol >= MIN_REBASE_DRIFT_TOLERANCE_M {
                rebased_count += 1;
                (
                    "rebased_within_tolerance",
                    "semantic aspect + screen_pin_uv rebased within max_uv_drift_m",
                    Some(MIN_REBASE_DRIFT_TOLERANCE_M),
                )
            } else {
                ambiguous_count += 1;
                (
                    "ambiguous_needs_human_review",
                    "max_uv_drift_m tighter than cross-revision UV rebase envelope",
                    Some(MIN_REBASE_DRIFT_TOLERANCE_M),
                )
            };

        anchors.push(json!({
            "annotation_id": ann.id,
            "lane": ann.lane,
            "file": ann.file,
            "aspect": ann.aspect,
            "addressed": ann.addressed,
            "status": status,
            "reason": reason,
            "screen_pin_uv": ann.screen_pin_uv,
            "estimated_uv_drift_m": estimated_uv_drift_m,
            "needs_human_review": status == "ambiguous_needs_human_review",
        }));
    }

    json!({
        "schema": "synth.project.rebased-review-anchors/v1",
        "old_hmc_sha256": old_hmc_sha256,
        "new_hmc_sha256": new_hmc_sha256,
        "same_revision": same_revision,
        "max_uv_drift_m": tol,
        "total_annotations": annotations.len(),
        "counts": {
            "preserved": preserved_count,
            "rebased_within_tolerance": rebased_count,
            "ambiguous_needs_human_review": ambiguous_count,
        },
        "anchors": anchors,
    })
}

pub fn render_project_html() -> Result<String, String> {
    let Some(project) = current() else {
        return Ok(render_unattached());
    };
    let working = project.list_lane("working")?;
    let delivered = project.list_lane("delivered")?;
    let annotations = project.load_annotations()?;
    let sources = project.list_sources();
    Ok(page(
        project,
        &working,
        &delivered,
        &annotations,
        &sources,
    ))
}

fn render_unattached() -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Synth project</title>
  <style>{css}</style>
</head>
<body>
  <main class="max-w-4xl mx-auto space-y-5 p-6">
    <header class="bg-[var(--card)] border border-[var(--border)] rounded-xl p-5 space-y-3">
      <div class="text-xs font-mono uppercase tracking-wider text-amber-300">synth.project/v1</div>
      <h1 class="text-xl font-semibold">No project is attached</h1>
      <p class="text-sm text-[var(--muted-foreground)]">Start Synth with a project directory so this page shows the work in progress, the delivered files, and your notes.</p>
      <pre class="p-3 rounded-lg bg-[var(--background)] border border-[var(--border)] text-xs font-mono">synth serve --project C:\github\anatomy --open</pre>
      <p class="text-[11px] font-mono text-[var(--muted-foreground)]">QualiaPortal WASM: {shell}</p>
      {webgpu_snapshot}
      <a class="inline-block text-xs font-mono text-emerald-300" href="/">QualiaDB demo studio</a>
    </header>
  </main>
  <script>{portal_boot_js}</script>
</body>
</html>"#,
        css = SYNTH_STUDIO_CSS,
        shell = QUALIA_SHELL_SRC,
        webgpu_snapshot = present_portal::webgpu_snapshot_html(),
        portal_boot_js = PORTAL_BOOT_JS,
    )
}
