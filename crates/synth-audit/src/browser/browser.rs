// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! High-level `Browser` and `BrowserContext` wrappers over pure native CDP.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::browser::cdp::CdpConnection;
use crate::browser::launcher::{spawn_chrome_with_cdp, LaunchOptions, SpawnedChrome};
use crate::browser::page::Page;
use crate::browser::route::{RouteAction, RouteHandler, RouteRequest, RouteTable};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self { width: 1280, height: 720 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextOptions {
    pub viewport: Option<Viewport>,
    pub device_scale_factor: f64,
    pub is_mobile: bool,
    pub has_touch: bool,
    pub user_agent: Option<String>,
    pub locale: Option<String>,
    pub reduced_motion: Option<String>,
    pub offline: bool,
    pub extra_http_headers: BTreeMap<String, String>,
    pub accept_downloads: bool,
    pub download_dir: Option<PathBuf>,
    pub default_timeout: Duration,
}

impl Default for ContextOptions {
    fn default() -> Self {
        Self {
            viewport: Some(Viewport::default()),
            device_scale_factor: 1.0,
            is_mobile: false,
            has_touch: false,
            user_agent: None,
            locale: None,
            reduced_motion: None,
            offline: false,
            extra_http_headers: BTreeMap::new(),
            accept_downloads: true,
            download_dir: None,
            default_timeout: Duration::from_secs(30),
        }
    }
}

pub struct DevicePreset;

impl DevicePreset {
    pub fn desktop_1440x900() -> ContextOptions {
        ContextOptions { viewport: Some(Viewport { width: 1440, height: 900 }), ..Default::default() }
    }

    pub fn desktop_1280x720() -> ContextOptions {
        ContextOptions::default()
    }

    pub fn mobile_pixel8() -> ContextOptions {
        ContextOptions {
            viewport: Some(Viewport { width: 390, height: 844 }),
            device_scale_factor: 2.0,
            is_mobile: true,
            has_touch: true,
            user_agent: Some(
                "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36".into(),
            ),
            ..Default::default()
        }
    }
}

struct BrowserInner {
    chrome: Mutex<Option<SpawnedChrome>>,
    cdp: Arc<CdpConnection>,
    closed: Mutex<bool>,
}

#[derive(Clone)]
pub struct Browser {
    inner: Arc<BrowserInner>,
}

impl Browser {
    pub fn launch(opts: LaunchOptions) -> Result<Self> {
        let mut chrome = spawn_chrome_with_cdp(&opts)?;
        let cdp = match CdpConnection::connect(&chrome.ws_url) {
            Ok(c) => c,
            Err(err) => {
                chrome.terminate();
                return Err(err).context("connect to Chrome DevTools WebSocket");
            }
        };
        Ok(Self {
            inner: Arc::new(BrowserInner {
                chrome: Mutex::new(Some(chrome)),
                cdp,
                closed: Mutex::new(false),
            }),
        })
    }

    pub fn cdp(&self) -> Arc<CdpConnection> {
        Arc::clone(&self.inner.cdp)
    }

    pub fn version(&self) -> Result<String> {
        let resp = self.inner.cdp.send(None, "Browser.getVersion", json!({}), Duration::from_secs(10))?;
        Ok(resp.get("product").and_then(Value::as_str).unwrap_or("unknown").to_string())
    }

    pub fn system_info(&self) -> Result<Value> {
        Ok(self.inner.cdp.send(None, "SystemInfo.getInfo", json!({}), Duration::from_secs(10))?)
    }

    pub fn new_context(&self, opts: ContextOptions) -> Result<BrowserContext> {
        let resp = self.inner.cdp.send(
            None,
            "Target.createBrowserContext",
            json!({ "disposeOnDetach": true }),
            Duration::from_secs(10),
        )?;
        let context_id = resp
            .get("browserContextId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .context("Target.createBrowserContext returned no browserContextId")?;

        let owns_download_dir = opts.download_dir.is_none();
        let download_dir = match &opts.download_dir {
            Some(d) => {
                std::fs::create_dir_all(d)?;
                d.clone()
            }
            None => {
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let dir = std::env::temp_dir().join(format!("synth-audit-dl-{}-{nanos}", std::process::id()));
                std::fs::create_dir_all(&dir)?;
                dir
            }
        };

        Ok(BrowserContext {
            browser: self.clone(),
            context_id: Some(context_id),
            opts: Arc::new(Mutex::new(opts)),
            routes: RouteTable::new(),
            download_dir,
            owns_download_dir,
        })
    }

    pub fn close(&self) -> Result<()> {
        let mut closed = self.inner.closed.lock().unwrap_or_else(|e| e.into_inner());
        if *closed {
            return Ok(());
        }
        *closed = true;
        drop(closed);
        let _ = self.inner.cdp.send_no_wait(None, "Browser.close", json!({}));
        let deadline = std::time::Instant::now() + Duration::from_millis(500);
        while !self.inner.cdp.is_closed() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.inner.cdp.shutdown();
        if let Ok(mut guard) = self.inner.chrome.lock() {
            if let Some(mut chrome) = guard.take() {
                chrome.terminate();
            }
        }
        Ok(())
    }
}

impl Drop for BrowserInner {
    fn drop(&mut self) {
        if let Ok(mut closed) = self.closed.lock() {
            if *closed {
                return;
            }
            *closed = true;
        }
        let _ = self.cdp.send_no_wait(None, "Browser.close", json!({}));
        let deadline = std::time::Instant::now() + Duration::from_millis(300);
        while !self.cdp.is_closed() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.cdp.shutdown();
        if let Ok(mut guard) = self.chrome.lock() {
            if let Some(mut chrome) = guard.take() {
                chrome.terminate();
            }
        }
    }
}

#[derive(Clone)]
pub struct BrowserContext {
    browser: Browser,
    context_id: Option<String>,
    opts: Arc<Mutex<ContextOptions>>,
    routes: RouteTable,
    download_dir: PathBuf,
    owns_download_dir: bool,
}

impl BrowserContext {
    pub fn route<F>(&self, pattern: &str, handler: F)
    where
        F: Fn(&RouteRequest) -> RouteAction + Send + Sync + 'static,
    {
        let h: RouteHandler = Arc::new(handler);
        self.routes.add(pattern, h, None);
    }

    pub fn new_page(&self) -> Result<Page> {
        let cdp = self.browser.cdp();
        let mut create_params = json!({ "url": "about:blank" });
        if let Some(cid) = &self.context_id {
            create_params["browserContextId"] = Value::String(cid.clone());
        }
        let created = cdp.send(None, "Target.createTarget", create_params, Duration::from_secs(15))?;
        let target_id = created
            .get("targetId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .context("Target.createTarget returned no targetId")?;
        let attached = cdp.send(
            None,
            "Target.attachToTarget",
            json!({ "targetId": target_id, "flatten": true }),
            Duration::from_secs(15),
        )?;
        let session_id = attached
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .context("Target.attachToTarget returned no sessionId")?;
        let opts = self.opts.lock().map(|g| g.clone()).unwrap_or_default();
        Page::init(
            self.browser.clone(),
            target_id,
            session_id,
            self.context_id.clone(),
            opts,
            self.routes.clone(),
            self.download_dir.clone(),
        )
    }

    pub fn close(&self) -> Result<()> {
        if let Some(cid) = &self.context_id {
            let res = self.browser.cdp().send(
                None,
                "Target.disposeBrowserContext",
                json!({ "browserContextId": cid }),
                Duration::from_secs(10),
            );
            if let Err(err) = res {
                let s = err.to_string();
                if !s.contains("closed") && !s.contains("Failed to find") {
                    bail!("disposeBrowserContext failed: {err}");
                }
            }
        }
        if self.owns_download_dir && self.download_dir.exists() {
            let _ = std::fs::remove_dir_all(&self.download_dir);
        }
        Ok(())
    }
}
