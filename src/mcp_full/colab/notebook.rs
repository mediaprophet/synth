// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    colab_inbox_root, load_and_verify_toolchain_pins, sha256_hex, ColabArg,
    COLAB_TOOLCHAIN_PINS_SCHEMA, COLAB_WAVE_SCHEMA_V2, EMBEDDED_COLAB_MANIFEST_PINS_JSON,
    EMBEDDED_COLAB_NOTEBOOK_IPYNB, EMBEDDED_COLAB_WORKER_PY,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

pub(super) fn export_colab_notebook(arg: ColabArg) -> Result<Value, String> {
    let _ = load_and_verify_toolchain_pins()?;
    let target_dir = if let Some(custom) = arg.notebook_out_path.as_deref() {
        if custom.contains("..") {
            return Err("notebook_out_path must not contain '..'".into());
        }
        PathBuf::from(custom)
    } else {
        colab_inbox_root()?.join("exported-notebook")
    };
    fs::create_dir_all(&target_dir).map_err(|e| format!("Failed to create notebook export dir: {e}"))?;
    let nb_path = target_dir.join("synth_colab_ultra_worker.ipynb");
    let py_path = target_dir.join("colab_worker.py");
    let pins_path = target_dir.join("manifest-pins.json");
    fs::write(&nb_path, EMBEDDED_COLAB_NOTEBOOK_IPYNB.as_bytes())
        .map_err(|e| format!("Failed to write notebook: {e}"))?;
    fs::write(&py_path, EMBEDDED_COLAB_WORKER_PY.as_bytes())
        .map_err(|e| format!("Failed to write colab_worker.py: {e}"))?;
    fs::write(&pins_path, EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes())
        .map_err(|e| format!("Failed to write manifest-pins.json: {e}"))?;

    Ok(json!({
        "schema": "synth.colab-notebook-export/v1",
        "status": "ok",
        "notebook_path": nb_path,
        "worker_script_path": py_path,
        "manifest_pins_path": pins_path,
        "notebook_sha256": sha256_hex(EMBEDDED_COLAB_NOTEBOOK_IPYNB.as_bytes()),
        "worker_script_sha256": sha256_hex(EMBEDDED_COLAB_WORKER_PY.as_bytes()),
        "manifest_pins_sha256": sha256_hex(EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes()),
    }))
}

/// Emit the ready-to-execute Python code cells, `manifest-pins.json`, and `colab_worker.py` source
/// so Antigravity / `Poet` / `googlecolab/colab-mcp` (`colab-mcp`) can provision `manifest-pins.json`,
/// mount `/content/scratch` NVMe + Drive atomic checkpointing, detect `Profile A / B / C`, enable
/// `NVML` joule sampling, and run the 6-stage `synth.colab-wave/v2` worker via live kernel execution.
pub(super) fn export_colab_mcp_cells() -> Result<Value, String> {
    let _ = load_and_verify_toolchain_pins()?;
    let pins_py_literal =
        serde_json::to_string(EMBEDDED_COLAB_MANIFEST_PINS_JSON).map_err(|e| e.to_string())?;

    let cell0_md = concat!(
        "# Webizen AI Synth — `synth.colab-wave/v2` Multi-Profile Burst Worker\n",
        "**Copyright (c) 2026 Timothy Charles Holborn** | **CC BY-NC-ND 4.0**\n\n",
        "- **100% Native QualiaDB & Etalon Exclusivity:** Zero third-party RDF stores.\n",
        "- **Hardware Profiles:** `Profile A` (NVIDIA A100/L4 CUDA + Vulkan RAY_QUERY + NVML), ",
        "`Profile B` (~83 GB High-RAM CPU + NVMe `/content/scratch`), ",
        "`Profile C` (Google TPU OpenXLA-Only for `L6QuantumPhysics` dense contractions).\n",
        "- **6-Stage Checkpointed Wave Protocol (`synth.colab-wave/v2`):** ",
        "`01_ingest` -> `02_geometry_lod` -> `03_surface_emf` -> `04_fields_m64_holo` -> `05_qualia_seal` -> `06_etalon_sentinel_gate`."
    );

    let cell1_mount_and_detect = r#"# CELL 1: Mount Drive, Provision NVMe /content/scratch & Drive Checkpoints, and Detect Profile A / B / C
import os, shutil, subprocess
from pathlib import Path
from google.colab import drive

drive.mount('/content/drive')
DRIVE_ROOT = Path('/content/drive/MyDrive/Synth-Colab-Ultra')
CACHE_ROOT = DRIVE_ROOT / 'cache'
WHEELS_CACHE = CACHE_ROOT / 'wheels'
HF_CACHE = CACHE_ROOT / 'huggingface'
BIN_CACHE = CACHE_ROOT / 'bin'
SCRATCH_DIR = Path('/content/scratch')

for d in (
    WHEELS_CACHE,
    HF_CACHE,
    BIN_CACHE,
    DRIVE_ROOT / 'queue' / 'pending',
    DRIVE_ROOT / 'queue' / 'running',
    DRIVE_ROOT / 'queue' / 'completed',
    DRIVE_ROOT / 'queue' / 'checkpoints',
    SCRATCH_DIR,
):
    d.mkdir(parents=True, exist_ok=True)

os.environ['HF_HOME'] = str(HF_CACHE)
os.environ['TORCH_HOME'] = str(CACHE_ROOT / 'torch')
os.environ['QUALIA_INGEST_SCRATCH'] = str(SCRATCH_DIR)

# Detect Profile A (NVIDIA CUDA/Vulkan) vs Profile B (High-RAM CPU) vs Profile C (Google TPU OpenXLA)
gpu_info = ''
try:
    gpu_info = subprocess.check_output(
        ['nvidia-smi', '--query-gpu=name,memory.total', '--format=csv,noheader'],
        stderr=subprocess.DEVNULL,
    ).decode().strip()
except Exception:
    gpu_info = ''

if gpu_info:
    HARDWARE_PROFILE = 'profile_a_nvidia_gpu_cuda_vulkan'
elif os.environ.get('COLAB_TPU_ADDR') or os.environ.get('TPU_NAME'):
    HARDWARE_PROFILE = 'profile_c_google_tpu_openxla'
else:
    HARDWARE_PROFILE = 'profile_b_high_ram_cpu'

os.environ['SYNTH_COLAB_HARDWARE_PROFILE'] = HARDWARE_PROFILE
scratch_usage = shutil.disk_usage(SCRATCH_DIR)
print(f'[Synth Colab v2] Hardware Profile: {HARDWARE_PROFILE}')
print(f'[Synth Colab v2] NVMe Scratch: {SCRATCH_DIR} ({scratch_usage.free // (1024**3)} GiB free)')
if gpu_info:
    print(f'[Synth Colab v2] NVIDIA GPU: {gpu_info}')"#;

    let cell2_pins_and_nvml = format!(
        r#"# CELL 2: Provision manifest-pins.json, Enable NVML Joule Sampling & Verify Pinned Linux x86_64 Toolchain
import json, os, subprocess, sys
from pathlib import Path

PINS_TEXT = {pins_py_literal}
for target in (Path('/content/manifest-pins.json'), Path('/content/drive/MyDrive/Synth-Colab-Ultra/cache/bin/manifest-pins.json')):
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(PINS_TEXT, encoding='utf-8')

pins = json.loads(PINS_TEXT)
print('Provisioned manifest-pins.json:', pins['schema'], 'cache_root=', pins['cache_root'])

# Install cached CUDA wheels if present (Profile A) and ensure pynvml for hardware NVML joule telemetry
cached_wheels = list(Path('/content/drive/MyDrive/Synth-Colab-Ultra/cache/wheels').glob('*.whl'))
if cached_wheels and os.environ.get('SYNTH_COLAB_HARDWARE_PROFILE') == 'profile_a_nvidia_gpu_cuda_vulkan':
    subprocess.run([sys.executable, '-m', 'pip', 'install', '--no-deps'] + [str(w) for w in cached_wheels], check=False)

try:
    import pynvml
    pynvml.nvmlInit()
    h = pynvml.nvmlDeviceGetHandleByIndex(0)
    mw = pynvml.nvmlDeviceGetPowerUsage(h)
    print(f'[Synth Colab NVML] Hardware power telemetry active: {{mw / 1000.0:.2f}} W')
    pynvml.nvmlShutdown()
except Exception:
    subprocess.run([sys.executable, '-m', 'pip', 'install', '-q', 'nvidia-ml-py'], check=False)

import colab_worker
toolchain_report = colab_worker.verify_toolchain_bundle(
    pins,
    Path('/content/drive/MyDrive/Synth-Colab-Ultra/cache/bin'),
    strict=False,
)
print('Toolchain verification report:', json.dumps(toolchain_report, indent=2))"#
    );

    let cell3_auth_and_watchdog = r#"# CELL 3: Configure Bearer Token & 30-Minute Idle Auto-Disconnect Watchdog
import os, secrets
from google.colab import userdata

try:
    token = userdata.get('SYNTH_COLAB_TOKEN')
except Exception:
    token = None

if not token:
    token = secrets.token_urlsafe(32)
    print('Generated ephemeral SYNTH_COLAB_TOKEN (save in Colab Secrets as SYNTH_COLAB_TOKEN for persistence).')

os.environ['SYNTH_COLAB_TOKEN'] = token
IDLE_TIMEOUT_MINUTES = 30
print(f'Bearer auth active. IdleWatchdog set to {IDLE_TIMEOUT_MINUTES} minutes.')
print('NVML joule sampling & 6-stage synth.colab-wave/v2 checkpointing enabled.')"#;

    let cell4_start_worker = r#"# CELL 4: Start the synth.colab-wave/v2 Dual-Transport Worker (HTTP + Drive Queue + NVMe Checkpoints + Gatekeeper)
import colab_worker

colab_worker.run_server(
    port=8099,
    work_root='/content/synth_colab_work',
    drive_root='/content/drive/MyDrive/Synth-Colab-Ultra',
    idle_timeout_minutes=IDLE_TIMEOUT_MINUTES,
    manifest_pins_path='/content/manifest-pins.json',
    strict_toolchain_boot=False,
)"#;

    let cells = vec![
        json!({"index": 0, "cell_type": "markdown", "source": cell0_md}),
        json!({"index": 1, "cell_type": "code", "source": cell1_mount_and_detect}),
        json!({"index": 2, "cell_type": "code", "source": cell2_pins_and_nvml}),
        json!({"index": 3, "cell_type": "code", "source": cell3_auth_and_watchdog}),
        json!({"index": 4, "cell_type": "code", "source": cell4_start_worker}),
    ];

    Ok(json!({
        "schema": "synth.colab-mcp-cells/v2",
        "wave_protocol": COLAB_WAVE_SCHEMA_V2,
        "toolchain_pins_schema": COLAB_TOOLCHAIN_PINS_SCHEMA,
        "colab_mcp_server": "uvx git+https://github.com/googlecolab/colab-mcp",
        "usage": "Use `colab-mcp` tools to write `/content/colab_worker.py` (from `worker_script_py`) and `/content/manifest-pins.json` (from `manifest_pins_json`), then execute `cells` in sequence on the Colab kernel to detect Profile A/B/C, mount `/content/scratch` NVMe + Drive checkpoints, enable NVML joule sampling, verify the pinned Linux x86_64 toolchain, and launch the 6-stage `synth.colab-wave/v2` worker.",
        "cells": cells,
        "manifest_pins_sha256": sha256_hex(EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes()),
        "manifest_pins_json": EMBEDDED_COLAB_MANIFEST_PINS_JSON,
        "worker_script_sha256": sha256_hex(EMBEDDED_COLAB_WORKER_PY.as_bytes()),
        "worker_script_py": EMBEDDED_COLAB_WORKER_PY,
    }))
}
