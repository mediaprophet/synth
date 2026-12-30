// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Cross-platform Chromium/Edge discovery, GPU launch profiles, and persistent
//! shader cache management (preserving Dawn/ANGLE shader binaries while wiping
//! HTTP, cookie, and storage state between runs).

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

/// Web state paths cleared before/after every run while keeping GPU shader caches intact.
pub const WEB_STATE_TO_WIPE: &[&str] = &[
    "Default/Cache",
    "Default/Code Cache",
    "Default/Network",
    "Default/Local Storage",
    "Default/Session Storage",
    "Default/IndexedDB",
    "Default/Service Worker",
    "Default/Storage",
    "Default/Cookies",
    "Default/Cookies-journal",
    "Default/History",
    "Default/Web Data",
    "Default/Preferences",
    "Default/Bookmarks",
];

static ACTIVE_PROFILE_DIRS: LazyLock<Mutex<HashSet<PathBuf>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GpuProfile {
    WebGpu,
    WebGl2,
    NoGpu,
    Custom(Vec<String>),
}

impl Default for GpuProfile {
    fn default() -> Self {
        Self::WebGpu
    }
}

impl GpuProfile {
    pub fn bucket_name(&self) -> &'static str {
        match self {
            Self::WebGpu => "webgpu",
            Self::WebGl2 => "webgl2",
            Self::NoGpu => "nogpu",
            Self::Custom(_) => "custom",
        }
    }

    pub fn from_name(name: &str) -> Result<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "webgpu" => Ok(Self::WebGpu),
            "webgl2" | "webgl" => Ok(Self::WebGl2),
            "nogpu" | "none" | "no-gpu" => Ok(Self::NoGpu),
            other => bail!("unknown GPU profile '{other}' (expected webgpu|webgl2|nogpu)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BrowserChannel {
    #[default]
    Auto,
    Chrome,
    MsEdge,
    Chromium,
}

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub executable_path: Option<PathBuf>,
    pub channel: BrowserChannel,
    pub headless: bool,
    pub gpu_profile: GpuProfile,
    pub force_swiftshader: bool,
    pub adapter_luid: Option<String>,
    pub extra_args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub persistent_gpu_cache: bool,
    pub user_data_dir: Option<PathBuf>,
    pub cache_root: Option<PathBuf>,
    pub startup_timeout: Duration,
    pub allow_no_sandbox: bool,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        let force_swiftshader = std::env::var("WEBIZEN_FORCE_SWIFTSHADER").as_deref() == Ok("1");
        let cold_cache = std::env::var("WEBIZEN_COLD_GPU_CACHE").as_deref() == Ok("1")
            || std::env::var("SYNTH_AUDIT_COLD_GPU_CACHE").as_deref() == Ok("1");
        let allow_no_sandbox = std::env::var("SYNTH_AUDIT_NO_SANDBOX").as_deref() == Ok("1");
        Self {
            executable_path: None,
            channel: BrowserChannel::Auto,
            headless: true,
            gpu_profile: GpuProfile::WebGpu,
            force_swiftshader,
            adapter_luid: std::env::var("WEBIZEN_ADAPTER_LUID").ok().filter(|s| !s.is_empty()),
            extra_args: Vec::new(),
            env: BTreeMap::new(),
            persistent_gpu_cache: !cold_cache,
            user_data_dir: None,
            cache_root: None,
            startup_timeout: Duration::from_secs(20),
            allow_no_sandbox,
        }
    }
}

impl LaunchOptions {
    pub fn with_gpu_profile(mut self, profile: GpuProfile) -> Self {
        self.gpu_profile = profile;
        self
    }

    pub fn with_headless(mut self, headless: bool) -> Self {
        self.headless = headless;
        self
    }

    pub fn with_channel(mut self, channel: BrowserChannel) -> Self {
        self.channel = channel;
        self
    }

    pub fn with_executable(mut self, path: impl Into<PathBuf>) -> Self {
        self.executable_path = Some(path.into());
        self
    }

    pub fn with_user_data_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.user_data_dir = Some(dir.into());
        self
    }

    pub fn with_persistent_gpu_cache(mut self, enabled: bool) -> Self {
        self.persistent_gpu_cache = enabled;
        self
    }

    pub fn with_adapter_luid(mut self, luid: impl Into<String>) -> Self {
        self.adapter_luid = Some(luid.into());
        self
    }

    pub fn with_allow_no_sandbox(mut self, allow: bool) -> Self {
        self.allow_no_sandbox = allow;
        self
    }
}

/// Default persistent GPU shader cache directory (`~/.cache/synth-audit-gpu`).
pub fn default_gpu_cache_root() -> PathBuf {
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        PathBuf::from(home).join(".cache").join("synth-audit-gpu")
    } else {
        std::env::temp_dir().join("synth-audit-gpu")
    }
}

/// Remove the persistent GPU shader cache directory if present.
pub fn clear_gpu_cache(cache_root: Option<&Path>) -> Result<PathBuf> {
    let dir = cache_root
        .map(Path::to_path_buf)
        .unwrap_or_else(default_gpu_cache_root);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .with_context(|| format!("failed to remove GPU cache {}", dir.display()))?;
    }
    Ok(dir)
}

/// Check whether Linux hardware DRM render node exists.
pub fn has_linux_hw_gpu() -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    Path::new("/dev/dri/renderD128").exists()
}

/// Resolve a local Chrome, Edge, or Chromium executable without Playwright downloads.
pub fn resolve_chrome_executable(channel: BrowserChannel) -> Result<PathBuf> {
    for var in [
        "CHROME_EXECUTABLE_PATH",
        "PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH",
        "CHROME_BIN",
        "WEBIZEN_CHROME",
    ] {
        if let Ok(val) = std::env::var(var) {
            if !val.trim().is_empty() {
                let p = PathBuf::from(val);
                if !p.exists() {
                    bail!("configured {var} does not exist: {}", p.display());
                }
                return Ok(p);
            }
        }
    }

    let mut chrome_candidates: Vec<PathBuf> = Vec::new();
    let mut edge_candidates: Vec<PathBuf> = Vec::new();
    let mut chromium_candidates: Vec<PathBuf> = Vec::new();

    if cfg!(target_os = "windows") {
        for var in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
            if let Ok(base) = std::env::var(var) {
                if !base.is_empty() {
                    let b = PathBuf::from(base);
                    chrome_candidates.push(b.join("Google").join("Chrome").join("Application").join("chrome.exe"));
                    edge_candidates.push(b.join("Microsoft").join("Edge").join("Application").join("msedge.exe"));
                }
            }
        }
    } else if cfg!(target_os = "macos") {
        chrome_candidates.push(PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"));
        chromium_candidates.push(PathBuf::from("/Applications/Chromium.app/Contents/MacOS/Chromium"));
        edge_candidates.push(PathBuf::from("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"));
    } else {
        for p in ["/usr/bin/google-chrome", "/usr/bin/google-chrome-stable"] {
            chrome_candidates.push(PathBuf::from(p));
        }
        for p in ["/usr/bin/chromium", "/usr/bin/chromium-browser", "/snap/bin/chromium"] {
            chromium_candidates.push(PathBuf::from(p));
        }
        for p in ["/usr/bin/microsoft-edge", "/usr/bin/microsoft-edge-stable"] {
            edge_candidates.push(PathBuf::from(p));
        }
    }

    let ordered: Vec<PathBuf> = match channel {
        BrowserChannel::MsEdge => [edge_candidates, chrome_candidates, chromium_candidates].concat(),
        BrowserChannel::Chromium => [chromium_candidates, chrome_candidates, edge_candidates].concat(),
        BrowserChannel::Chrome | BrowserChannel::Auto => {
            [chrome_candidates, chromium_candidates, edge_candidates].concat()
        }
    };

    for cand in ordered {
        if cand.exists() {
            return Ok(cand);
        }
    }

    bail!("no Chromium/Chrome/Edge binary found; set CHROME_EXECUTABLE_PATH to a local browser binary")
}

/// Select Linux Vulkan ICD path, prioritizing hardware ICDs before software fallbacks.
/// When hardware GPU is present and no explicit hardware ICD path is matched, returns `None`
/// so the Vulkan loader auto-discovers the native driver instead of forcing Lavapipe/SwiftShader.
pub fn select_linux_vulkan_icd(
    has_hw_gpu: bool,
    force_swiftshader: bool,
    existing_paths: &[&str],
) -> Option<String> {
    let hw_icds = [
        "/usr/share/vulkan/icd.d/nvidia_icd.json",
        "/usr/share/vulkan/icd.d/radeon_icd.x86_64.json",
        "/usr/share/vulkan/icd.d/intel_icd.x86_64.json",
        "/usr/share/vulkan/icd.d/intel_hasvk_icd.x86_64.json",
        "/usr/share/vulkan/icd.d/nouveau_icd.x86_64.json",
    ];
    let sw_icds = [
        "/opt/google/chrome/vk_swiftshader_icd.json",
        "/usr/share/vulkan/icd.d/vk_swiftshader_icd.json",
        "/usr/share/vulkan/icd.d/lvp_icd.json",
        "/usr/share/vulkan/icd.d/lvp_icd.x86_64.json",
    ];
    if has_hw_gpu && !force_swiftshader {
        for icd in hw_icds {
            if existing_paths.contains(&icd) {
                return Some(icd.to_string());
            }
        }
        return None;
    }
    for icd in sw_icds {
        if existing_paths.contains(&icd) {
            return Some(icd.to_string());
        }
    }
    None
}

/// Select ANGLE backend flags for WebGL2 per target OS and hardware availability.
pub fn webgl2_angle_args(
    target_os: &str,
    has_hw_gpu: bool,
    force_swiftshader: bool,
) -> Vec<&'static str> {
    if force_swiftshader || (target_os == "linux" && !has_hw_gpu) {
        vec![
            "--disable-setuid-sandbox",
            "--disable-dev-shm-usage",
            "--use-angle=swiftshader",
            "--enable-unsafe-swiftshader",
        ]
    } else if target_os == "windows" {
        vec!["--use-angle=d3d11"]
    } else if target_os == "macos" {
        vec!["--use-angle=metal"]
    } else {
        vec!["--use-angle=vulkan"]
    }
}

/// Compute Chromium launch flags and extra env vars for the requested GPU profile.
pub fn launch_args_for_profile(opts: &LaunchOptions) -> (Vec<String>, BTreeMap<String, String>) {
    let mut args = Vec::new();
    let mut env = opts.env.clone();

    if opts.headless {
        args.push("--headless=new".to_string());
    }
    args.extend([
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--disable-sync".to_string(),
        "--disable-default-apps".to_string(),
    ]);
    if opts.allow_no_sandbox {
        args.push("--no-sandbox".to_string());
    }

    let use_linux_swiftshader = cfg!(target_os = "linux") && !has_linux_hw_gpu();

    match &opts.gpu_profile {
        GpuProfile::WebGpu => {
            args.extend([
                "--disable-background-timer-throttling".to_string(),
                "--disable-backgrounding-occluded-windows".to_string(),
                "--disable-renderer-backgrounding".to_string(),
                "--enable-unsafe-webgpu".to_string(),
                "--ignore-gpu-blocklist".to_string(),
            ]);
            if opts.force_swiftshader || use_linux_swiftshader {
                args.extend([
                    "--disable-setuid-sandbox".to_string(),
                    "--disable-dev-shm-usage".to_string(),
                    "--enable-features=Vulkan".to_string(),
                    "--use-vulkan=swiftshader".to_string(),
                    "--use-gl=angle".to_string(),
                    "--use-angle=swiftshader".to_string(),
                    "--enable-unsafe-swiftshader".to_string(),
                ]);
            } else if cfg!(target_os = "linux") {
                args.extend([
                    "--disable-setuid-sandbox".to_string(),
                    "--disable-dev-shm-usage".to_string(),
                    "--enable-features=Vulkan".to_string(),
                    "--use-vulkan=native".to_string(),
                ]);
            }
            if cfg!(target_os = "linux") && !env.contains_key("VK_ICD_FILENAMES") && std::env::var_os("VK_ICD_FILENAMES").is_none() {
                let known = [
                    "/usr/share/vulkan/icd.d/nvidia_icd.json",
                    "/usr/share/vulkan/icd.d/radeon_icd.x86_64.json",
                    "/usr/share/vulkan/icd.d/intel_icd.x86_64.json",
                    "/usr/share/vulkan/icd.d/intel_hasvk_icd.x86_64.json",
                    "/usr/share/vulkan/icd.d/nouveau_icd.x86_64.json",
                    "/opt/google/chrome/vk_swiftshader_icd.json",
                    "/usr/share/vulkan/icd.d/vk_swiftshader_icd.json",
                    "/usr/share/vulkan/icd.d/lvp_icd.json",
                    "/usr/share/vulkan/icd.d/lvp_icd.x86_64.json",
                ];
                let existing: Vec<&str> = known.iter().copied().filter(|p| Path::new(p).exists()).collect();
                if let Some(icd) = select_linux_vulkan_icd(has_linux_hw_gpu(), opts.force_swiftshader, &existing) {
                    env.insert("VK_ICD_FILENAMES".to_string(), icd);
                }
            }
        }
        GpuProfile::WebGl2 => {
            args.extend([
                "--disable-background-timer-throttling".to_string(),
                "--disable-backgrounding-occluded-windows".to_string(),
                "--disable-renderer-backgrounding".to_string(),
                "--use-gl=angle".to_string(),
                "--ignore-gpu-blocklist".to_string(),
                "--disable-features=WebGPU".to_string(),
            ]);
            for flag in webgl2_angle_args(std::env::consts::OS, has_linux_hw_gpu(), opts.force_swiftshader) {
                args.push(flag.to_string());
            }
        }
        GpuProfile::NoGpu => {
            args.extend([
                "--disable-setuid-sandbox".to_string(),
                "--disable-dev-shm-usage".to_string(),
                "--disable-webgl".to_string(),
                "--disable-webgl2".to_string(),
                "--disable-features=WebGPU".to_string(),
            ]);
        }
        GpuProfile::Custom(custom_args) => {
            args.extend(custom_args.iter().cloned());
        }
    }

    if let Some(luid) = &opts.adapter_luid {
        if !luid.trim().is_empty() {
            args.push(format!("--use-adapter-luid={luid}"));
        }
    }

    for extra in &opts.extra_args {
        args.push(extra.clone());
    }

    (args, env)
}

/// Remove HTTP, cookie, and storage state while leaving Chromium GPU shader caches intact.
pub fn wipe_web_state_keep_gpu_shaders(profile_dir: &Path) {
    for rel in WEB_STATE_TO_WIPE {
        let target = profile_dir.join(rel);
        if target.exists() {
            if target.is_dir() {
                let _ = std::fs::remove_dir_all(&target);
            } else {
                let _ = std::fs::remove_file(&target);
            }
        }
    }
}

/// Check whether a process ID is currently alive on the host OS.
pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(windows)]
    {
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const STILL_ACTIVE: u32 = 259;
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> *mut core::ffi::c_void;
            fn GetExitCodeProcess(process: *mut core::ffi::c_void, exit_code: *mut u32) -> i32;
            fn CloseHandle(object: *mut core::ffi::c_void) -> i32;
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return false;
            }
            let mut code: u32 = 0;
            let ok = GetExitCodeProcess(handle, &mut code);
            let _ = CloseHandle(handle);
            ok != 0 && code == STILL_ACTIVE
        }
    }
    #[cfg(target_os = "linux")]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

#[cfg(windows)]
struct KillOnCloseJob(*mut core::ffi::c_void);

#[cfg(windows)]
unsafe impl Send for KillOnCloseJob {}
#[cfg(windows)]
unsafe impl Sync for KillOnCloseJob {}

#[cfg(windows)]
impl KillOnCloseJob {
    fn attach(child: &Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: u32 = 9;
        const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;

        #[repr(C)]
        struct IoCounters {
            read_ops: u64,
            write_ops: u64,
            other_ops: u64,
            read_bytes: u64,
            write_bytes: u64,
            other_bytes: u64,
        }
        #[repr(C)]
        struct BasicLimitInfo {
            per_process_user_time_limit: i64,
            per_job_user_time_limit: i64,
            limit_flags: u32,
            minimum_working_set_size: usize,
            maximum_working_set_size: usize,
            active_process_limit: u32,
            affinity: usize,
            priority_class: u32,
            scheduling_class: u32,
        }
        #[repr(C)]
        struct ExtendedLimitInfo {
            basic: BasicLimitInfo,
            io: IoCounters,
            process_memory_limit: usize,
            job_memory_limit: usize,
            peak_process_memory_used: usize,
            peak_job_memory_used: usize,
        }

        #[link(name = "kernel32")]
        extern "system" {
            fn CreateJobObjectW(attrs: *mut core::ffi::c_void, name: *const u16) -> *mut core::ffi::c_void;
            fn SetInformationJobObject(job: *mut core::ffi::c_void, class: u32, info: *const core::ffi::c_void, len: u32) -> i32;
            fn AssignProcessToJobObject(job: *mut core::ffi::c_void, process: *mut core::ffi::c_void) -> i32;
            fn CloseHandle(object: *mut core::ffi::c_void) -> i32;
        }

        unsafe {
            let job = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let mut info: ExtendedLimitInfo = std::mem::zeroed();
            info.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set_ok = SetInformationJobObject(
                job,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                &info as *const _ as *const _,
                std::mem::size_of::<ExtendedLimitInfo>() as u32,
            );
            if set_ok == 0 {
                let _ = CloseHandle(job);
                return None;
            }
            let assign_ok = AssignProcessToJobObject(job, child.as_raw_handle() as *mut _);
            if assign_ok == 0 {
                let _ = CloseHandle(job);
                return None;
            }
            Some(Self(job))
        }
    }
}

#[cfg(windows)]
impl Drop for KillOnCloseJob {
    fn drop(&mut self) {
        if !self.0.is_null() {
            #[link(name = "kernel32")]
            extern "system" {
                fn CloseHandle(object: *mut core::ffi::c_void) -> i32;
            }
            unsafe {
                let _ = CloseHandle(self.0);
            }
            self.0 = std::ptr::null_mut();
        }
    }
}

fn try_acquire_lock_file(lock_file: &Path) -> bool {
    use std::io::Write;
    for attempt in 0..2 {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(lock_file)
        {
            Ok(mut f) => {
                let _ = writeln!(f, "{}", std::process::id());
                return true;
            }
            Err(_) if attempt == 0 => {
                let content = std::fs::read_to_string(lock_file).unwrap_or_default();
                let pid = content.trim().parse::<u32>().ok();
                let stale = match pid {
                    Some(p) => !is_pid_alive(p),
                    None => true,
                };
                if stale {
                    let _ = std::fs::remove_file(lock_file);
                    continue;
                }
                return false;
            }
            Err(_) => return false,
        }
    }
    false
}

fn acquire_profile_dir(opts: &LaunchOptions) -> Result<(PathBuf, bool, bool)> {
    // Returns (dir, is_temp, wipe_on_exit)
    if let Some(explicit) = &opts.user_data_dir {
        std::fs::create_dir_all(explicit)
            .with_context(|| format!("create user_data_dir {}", explicit.display()))?;
        return Ok((explicit.clone(), false, false));
    }

    if opts.persistent_gpu_cache && !matches!(opts.gpu_profile, GpuProfile::NoGpu) {
        let root = opts
            .cache_root
            .clone()
            .unwrap_or_else(default_gpu_cache_root);
        let bucket_dir = root.join(opts.gpu_profile.bucket_name());
        std::fs::create_dir_all(&bucket_dir)
            .with_context(|| format!("create gpu cache dir {}", bucket_dir.display()))?;

        let mut active = ACTIVE_PROFILE_DIRS.lock().unwrap_or_else(|e| e.into_inner());
        let lock_file = bucket_dir.join(".synth-audit.lock");
        if !active.contains(&bucket_dir) && try_acquire_lock_file(&lock_file) {
            active.insert(bucket_dir.clone());
            drop(active);
            wipe_web_state_keep_gpu_shaders(&bucket_dir);
            return Ok((bucket_dir, false, true));
        }
    }

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp = std::env::temp_dir().join(format!(
        "synth-audit-chrome-{}-{}",
        std::process::id(),
        nanos
    ));
    std::fs::create_dir_all(&temp)
        .with_context(|| format!("create temp profile dir {}", temp.display()))?;
    Ok((temp, true, false))
}

fn release_profile_dir(dir: &Path, is_temp: bool, wipe_on_exit: bool) {
    if is_temp {
        let _ = std::fs::remove_dir_all(dir);
        return;
    }
    if wipe_on_exit {
        wipe_web_state_keep_gpu_shaders(dir);
        let _ = std::fs::remove_file(dir.join(".synth-audit.lock"));
        if let Ok(mut active) = ACTIVE_PROFILE_DIRS.lock() {
            active.remove(dir);
        }
    }
}

pub struct SpawnedChrome {
    pub child: Child,
    pub ws_url: String,
    pub executable: PathBuf,
    pub profile_dir: PathBuf,
    is_temp_profile: bool,
    wipe_profile_on_exit: bool,
    cleaned_up: bool,
    #[cfg(windows)]
    job: Option<KillOnCloseJob>,
}

impl SpawnedChrome {
    pub fn terminate(&mut self) {
        if self.cleaned_up {
            return;
        }
        self.cleaned_up = true;
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut exited = false;
        while Instant::now() < deadline {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                exited = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if !exited {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        #[cfg(windows)]
        {
            self.job.take();
        }
        release_profile_dir(
            &self.profile_dir,
            self.is_temp_profile,
            self.wipe_profile_on_exit,
        );
    }
}

impl Drop for SpawnedChrome {
    fn drop(&mut self) {
        self.terminate();
    }
}

/// Spawn Chromium/Edge with `--remote-debugging-port=0` and wait for its CDP WebSocket URL.
pub fn spawn_chrome_with_cdp(opts: &LaunchOptions) -> Result<SpawnedChrome> {
    let executable = match &opts.executable_path {
        Some(p) => {
            if !p.exists() {
                bail!("configured browser executable does not exist: {}", p.display());
            }
            p.clone()
        }
        None => resolve_chrome_executable(opts.channel)?,
    };

    let (profile_dir, is_temp, wipe_on_exit) = acquire_profile_dir(opts)?;
    let (mut args, extra_env) = launch_args_for_profile(opts);
    args.retain(|a| {
        !a.starts_with("--user-data-dir=") && !a.starts_with("--remote-debugging-port=")
    });
    args.push(format!("--user-data-dir={}", profile_dir.display()));
    args.push("--remote-debugging-port=0".to_string());
    args.push("about:blank".to_string());

    let mut cmd = Command::new(&executable);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    for (k, v) in extra_env {
        cmd.env(k, v);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(err) => {
            release_profile_dir(&profile_dir, is_temp, wipe_on_exit);
            return Err(err).with_context(|| format!("failed to spawn {}", executable.display()));
        }
    };
    #[cfg(windows)]
    let job = KillOnCloseJob::attach(&child);

    let stderr = match child.stderr.take() {
        Some(s) => s,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            release_profile_dir(&profile_dir, is_temp, wipe_on_exit);
            bail!("failed to capture Chrome stderr");
        }
    };

    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    thread::Builder::new()
        .name("audit-chrome-stderr".into())
        .spawn(move || {
            let reader = BufReader::new(stderr);
            let mut sent = false;
            let mut tail = Vec::<String>::new();
            for line in reader.lines().map_while(Result::ok) {
                if !sent {
                    if let Some(pos) = line.find("DevTools listening on ") {
                        let url = line[pos + "DevTools listening on ".len()..].trim().to_string();
                        if url.starts_with("ws://") {
                            let _ = tx.send(Ok(url));
                            sent = true;
                            continue;
                        }
                    }
                    tail.push(line);
                    if tail.len() > 20 {
                        tail.remove(0);
                    }
                }
            }
            if !sent {
                let _ = tx.send(Err(tail.join("\n")));
            }
        })
        .ok();

    match rx.recv_timeout(opts.startup_timeout) {
        Ok(Ok(ws_url)) => Ok(SpawnedChrome {
            child,
            ws_url,
            executable,
            profile_dir,
            is_temp_profile: is_temp,
            wipe_profile_on_exit: wipe_on_exit,
            cleaned_up: false,
            #[cfg(windows)]
            job,
        }),
        Ok(Err(stderr_tail)) => {
            let status = child.try_wait().ok().flatten();
            let _ = child.kill();
            let _ = child.wait();
            release_profile_dir(&profile_dir, is_temp, wipe_on_exit);
            bail!(
                "Chrome exited early (status={status:?}) before emitting DevTools WS URL:\n{stderr_tail}"
            );
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            release_profile_dir(&profile_dir, is_temp, wipe_on_exit);
            bail!(
                "timed out after {}ms waiting for Chrome DevTools WebSocket URL",
                opts.startup_timeout.as_millis()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_profile_flags_match_expected_modes() {
        let mut opts = LaunchOptions::default();
        opts.gpu_profile = GpuProfile::WebGpu;
        opts.force_swiftshader = false;
        let (args, _) = launch_args_for_profile(&opts);
        assert!(args.iter().any(|a| a == "--enable-unsafe-webgpu"));
        assert!(args.iter().any(|a| a == "--ignore-gpu-blocklist"));
        assert!(args.iter().any(|a| a == "--headless=new"));

        opts.gpu_profile = GpuProfile::WebGl2;
        opts.adapter_luid = Some("0,12345".into());
        let (args2, _) = launch_args_for_profile(&opts);
        assert!(args2.iter().any(|a| a == "--disable-features=WebGPU"));
        assert!(args2.iter().any(|a| a == "--use-gl=angle"));
        assert!(args2.iter().any(|a| a == "--use-adapter-luid=0,12345"));

        opts.gpu_profile = GpuProfile::NoGpu;
        opts.adapter_luid = None;
        let (args3, _) = launch_args_for_profile(&opts);
        assert!(args3.iter().any(|a| a == "--disable-webgl"));
        assert!(args3.iter().any(|a| a == "--disable-webgl2"));
        assert!(args3.iter().any(|a| a == "--disable-features=WebGPU"));
    }

    #[test]
    fn wipe_preserves_gpu_shader_caches() {
        let root = std::env::temp_dir().join(format!("synth-audit-wipe-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("GrShaderCache")).unwrap();
        std::fs::write(root.join("GrShaderCache/shader.bin"), b"dxil").unwrap();
        std::fs::create_dir_all(root.join("GraphiteDawnCache")).unwrap();
        std::fs::write(root.join("GraphiteDawnCache/dawn.bin"), b"wgsl").unwrap();
        std::fs::create_dir_all(root.join("Default/GPUCache")).unwrap();
        std::fs::write(root.join("Default/GPUCache/index"), b"gpu").unwrap();
        std::fs::create_dir_all(root.join("Default/Cache")).unwrap();
        std::fs::write(root.join("Default/Cache/http"), b"cached").unwrap();
        std::fs::create_dir_all(root.join("Default/Local Storage")).unwrap();
        std::fs::write(root.join("Default/Cookies"), b"cookie").unwrap();

        wipe_web_state_keep_gpu_shaders(&root);

        assert!(root.join("GrShaderCache/shader.bin").exists());
        assert!(root.join("GraphiteDawnCache/dawn.bin").exists());
        assert!(root.join("Default/GPUCache/index").exists());
        assert!(!root.join("Default/Cache").exists());
        assert!(!root.join("Default/Local Storage").exists());
        assert!(!root.join("Default/Cookies").exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn icd_and_webgl2_angle_selection_prioritize_hardware() {
        let all = [
            "/usr/share/vulkan/icd.d/lvp_icd.json",
            "/usr/share/vulkan/icd.d/vk_swiftshader_icd.json",
            "/usr/share/vulkan/icd.d/radeon_icd.x86_64.json",
        ];
        assert_eq!(
            select_linux_vulkan_icd(true, false, &all).as_deref(),
            Some("/usr/share/vulkan/icd.d/radeon_icd.x86_64.json")
        );
        // If only software ICDs exist while HW GPU is present, let Vulkan auto-discover.
        assert_eq!(
            select_linux_vulkan_icd(true, false, &["/usr/share/vulkan/icd.d/lvp_icd.json"]),
            None
        );
        assert_eq!(
            select_linux_vulkan_icd(false, false, &all).as_deref(),
            Some("/usr/share/vulkan/icd.d/vk_swiftshader_icd.json")
        );

        assert_eq!(webgl2_angle_args("windows", true, false), vec!["--use-angle=d3d11"]);
        assert_eq!(webgl2_angle_args("macos", true, false), vec!["--use-angle=metal"]);
        assert_eq!(webgl2_angle_args("linux", true, false), vec!["--use-angle=vulkan"]);
        assert!(webgl2_angle_args("windows", true, true).contains(&"--use-angle=swiftshader"));
        assert!(webgl2_angle_args("linux", false, false).contains(&"--use-angle=swiftshader"));
    }

    #[test]
    fn stale_lock_file_is_reclaimed_and_pid_liveness_works() {
        assert!(is_pid_alive(std::process::id()));
        assert!(!is_pid_alive(99_999_999));

        let cache = std::env::temp_dir().join(format!("synth-audit-lock-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        let bucket = cache.join("webgpu");
        std::fs::create_dir_all(&bucket).unwrap();
        let lock = bucket.join(".synth-audit.lock");
        std::fs::write(&lock, "99999999\n").unwrap();

        let opts = LaunchOptions {
            cache_root: Some(cache.clone()),
            gpu_profile: GpuProfile::WebGpu,
            persistent_gpu_cache: true,
            ..Default::default()
        };
        let (dir, is_temp, wipe) = acquire_profile_dir(&opts).unwrap();
        assert_eq!(dir, bucket);
        assert!(!is_temp);
        assert!(wipe);
        release_profile_dir(&dir, is_temp, wipe);
        assert!(!lock.exists());
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn no_sandbox_flag_is_opt_in() {
        let mut opts = LaunchOptions::default();
        opts.allow_no_sandbox = false;
        let (args, _) = launch_args_for_profile(&opts);
        assert!(!args.iter().any(|a| a == "--no-sandbox"));
        opts.allow_no_sandbox = true;
        let (args2, _) = launch_args_for_profile(&opts);
        assert!(args2.iter().any(|a| a == "--no-sandbox"));
    }
}
