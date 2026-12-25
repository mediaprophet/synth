// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_mcp::authoring::ToolError;
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub(super) fn preview_command(
    executable: &Path,
    asset: &Path,
    destination: &Path,
    package: &Path,
    asset_key: &str,
) -> Command {
    let mut command = Command::new(executable);
    command
        .arg("preview")
        .arg("--asset")
        .arg(asset)
        .arg("--out")
        .arg(destination)
        .arg("--hmc")
        .arg(package)
        .arg("--asset-key")
        .arg(asset_key);
    command
}

pub(in crate::mcp_full) fn native_preview(
    asset: &Path,
    destination: &Path,
    package: &Path,
    asset_key: &str,
) -> Result<(), ToolError> {
    let executable = std::env::current_exe()
        .map_err(|_| ToolError::new("preview_failed", "Cannot locate Synth executable"))?;
    let mut child = preview_command(&executable, asset, destination, package, asset_key)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ToolError::new("preview_failed", format!("Cannot start native review: {e}")))?;
    let stderr = child.stderr.take().unwrap();
    // Drain stderr even after the diagnostic cap to avoid blocking a renderer subprocess.
    let reader = std::thread::spawn(move || {
        let mut retained = Vec::new();
        let mut stream = stderr;
        let mut buffer = [0u8; 4096];
        while let Ok(count) = stream.read(&mut buffer) {
            if count == 0 {
                break;
            }
            let keep = count.min(2048usize.saturating_sub(retained.len()));
            retained.extend_from_slice(&buffer[..keep]);
        }
        String::from_utf8_lossy(&retained).into_owned()
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let diagnostic = reader.join().unwrap_or_default();
                return if status.success() {
                    Ok(())
                } else {
                    Err(ToolError::new(
                        "preview_failed",
                        format!("Native review exited {status}; {diagnostic}"),
                    ))
                };
            }
            Ok(None) if start.elapsed() < Duration::from_secs(180) => {
                std::thread::sleep(Duration::from_millis(50))
            }
            outcome => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(ToolError::new(
                    "preview_failed",
                    if outcome.is_err() {
                        "Native review process could not be observed"
                    } else {
                        "Native review exceeded the 180 second time budget; completed exports remain available"
                    },
                ));
            }
        }
    }
}
