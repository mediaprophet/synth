// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-CDP DOM/Accessibility locators (ZERO JavaScript evaluation).

use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use serde_json::{json, Value};

use crate::browser::dom::{self, BoundingBox};
use crate::browser::input::MouseButton;
use crate::browser::page::{Page, ScreenshotOptions};

const STABILITY_DELAY: Duration = Duration::from_millis(25);
const STABILITY_TOLERANCE_PX: f64 = 1.0;

#[derive(Debug, Clone)]
pub enum LocatorQuery {
    Css(String),
    ByRole {
        role: String,
        name: Option<String>,
        exact: bool,
    },
    ByText {
        text: String,
        exact: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectOption {
    Value(String),
    Label(String),
    Index(usize),
}

#[derive(Debug, Clone)]
pub struct ClickOptions {
    pub button: MouseButton,
    pub position: Option<(f64, f64)>,
    pub timeout: Option<Duration>,
}

impl Default for ClickOptions {
    fn default() -> Self {
        Self {
            button: MouseButton::Left,
            position: None,
            timeout: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LocatorIndex {
    First,
    Last,
    Nth(usize),
}

#[derive(Debug, Clone)]
enum StageKind {
    Root(LocatorQuery),
    SubCss(String),
    FilterText(String),
}

#[derive(Debug, Clone)]
struct LocatorStage {
    kind: StageKind,
    selection: Option<LocatorIndex>,
}

#[derive(Clone)]
pub struct Locator {
    page: Page,
    stages: Vec<LocatorStage>,
    index: LocatorIndex,
    explicit_index: bool,
    strict: bool,
}

/// Returns true when two bounding boxes match within `tolerance_px` on all edges/dimensions.
pub fn boxes_stable(a: &BoundingBox, b: &BoundingBox, tolerance_px: f64) -> bool {
    (a.x - b.x).abs() <= tolerance_px
        && (a.y - b.y).abs() <= tolerance_px
        && (a.width - b.width).abs() <= tolerance_px
        && (a.height - b.height).abs() <= tolerance_px
}

fn select_all_modifier() -> i64 {
    if cfg!(target_os = "macos") {
        4 // Meta
    } else {
        2 // Control
    }
}

fn apply_index(nodes: Vec<i64>, index: LocatorIndex) -> Option<i64> {
    match index {
        LocatorIndex::First => nodes.into_iter().next(),
        LocatorIndex::Last => nodes.into_iter().last(),
        LocatorIndex::Nth(i) => nodes.into_iter().nth(i),
    }
}

fn extract_ax_value(resp: &Value) -> Option<String> {
    let first = resp.get("nodes")?.as_array()?.first()?;
    let val = first.get("value")?.get("value")?;
    if let Some(s) = val.as_str() {
        Some(s.to_string())
    } else if val.is_number() || val.is_boolean() {
        Some(val.to_string())
    } else {
        None
    }
}

fn match_select_option(options: &[(String, String, String)], target: &SelectOption) -> Option<usize> {
    match target {
        SelectOption::Index(idx) => {
            if *idx < options.len() {
                Some(*idx)
            } else {
                None
            }
        }
        SelectOption::Value(v) => options
            .iter()
            .position(|(val, label, txt)| val == v || label == v || txt == v),
        SelectOption::Label(l) => options
            .iter()
            .position(|(_val, label, txt)| label == l || txt == l),
    }
}

fn dedup_preserve_order(ids: Vec<i64>) -> Vec<i64> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if seen.insert(id) {
            out.push(id);
        }
    }
    out
}

impl Locator {
    pub(crate) fn new(page: Page, query: LocatorQuery) -> Self {
        Self {
            page,
            stages: vec![LocatorStage {
                kind: StageKind::Root(query),
                selection: None,
            }],
            index: LocatorIndex::First,
            explicit_index: false,
            strict: false,
        }
    }

    pub fn first(mut self) -> Self {
        self.index = LocatorIndex::First;
        self.explicit_index = true;
        self
    }

    pub fn last(mut self) -> Self {
        self.index = LocatorIndex::Last;
        self.explicit_index = true;
        self
    }

    pub fn nth(mut self, index: usize) -> Self {
        self.index = LocatorIndex::Nth(index);
        self.explicit_index = true;
        self
    }

    pub fn strict(mut self, enabled: bool) -> Self {
        self.strict = enabled;
        self
    }

    /// Scope this locator to descendants matching `sub_css`.
    pub fn locator(mut self, sub_css: &str) -> Self {
        if self.explicit_index {
            if let Some(last) = self.stages.last_mut() {
                last.selection = Some(self.index);
            }
        }
        self.stages.push(LocatorStage {
            kind: StageKind::SubCss(sub_css.to_string()),
            selection: None,
        });
        self.index = LocatorIndex::First;
        self.explicit_index = false;
        self
    }

    /// Filter matched elements to those whose visible text contains `substr`.
    pub fn filter_text(mut self, substr: &str) -> Self {
        if self.explicit_index {
            if let Some(last) = self.stages.last_mut() {
                last.selection = Some(self.index);
            }
        }
        self.stages.push(LocatorStage {
            kind: StageKind::FilterText(substr.to_string()),
            selection: None,
        });
        self.index = LocatorIndex::First;
        self.explicit_index = false;
        self
    }

    fn resolve_all(&self) -> Result<Vec<i64>> {
        let cdp = self.page.cdp();
        let sid = self.page.session_id();
        let t = self.page.default_timeout();

        let mut current: Vec<i64> = Vec::new();
        for stage in &self.stages {
            current = match &stage.kind {
                StageKind::Root(LocatorQuery::Css(sel)) => dom::query_selector_all(cdp, sid, sel, t)?,
                StageKind::Root(LocatorQuery::ByRole { role, name, exact }) => {
                    dom::query_by_role(cdp, sid, role, name.as_deref(), *exact, t)?
                }
                StageKind::Root(LocatorQuery::ByText { text, exact }) => {
                    dom::query_by_text(cdp, sid, text, *exact, t)?
                }
                StageKind::SubCss(sub_css) => {
                    let mut next = Vec::new();
                    for parent_id in current {
                        let children = dom::query_child_selector_all(cdp, sid, parent_id, sub_css, t)?;
                        next.extend(children);
                    }
                    dedup_preserve_order(next)
                }
                StageKind::FilterText(substr) => {
                    let mut next = Vec::new();
                    for nid in current {
                        if let Ok(txt) = dom::get_node_text(cdp, sid, nid, t) {
                            if txt.contains(substr.as_str()) {
                                next.push(nid);
                            }
                        }
                    }
                    next
                }
            };
            if let Some(sel) = stage.selection {
                current = apply_index(current, sel).into_iter().collect();
            }
        }
        Ok(current)
    }

    fn resolve_one(&self) -> Result<Option<i64>> {
        let all = self.resolve_all()?;
        if self.strict && !self.explicit_index && all.len() > 1 {
            bail!(
                "strict mode violation: locator {} resolved to {} elements",
                self.describe(),
                all.len()
            );
        }
        Ok(apply_index(all, self.index))
    }

    fn describe(&self) -> String {
        let mut parts = Vec::with_capacity(self.stages.len());
        for stage in &self.stages {
            let base = match &stage.kind {
                StageKind::Root(LocatorQuery::Css(s)) => format!("css({s})"),
                StageKind::Root(LocatorQuery::ByRole { role, name, .. }) => {
                    format!("role({role}, {name:?})")
                }
                StageKind::Root(LocatorQuery::ByText { text, .. }) => format!("text({text:?})"),
                StageKind::SubCss(s) => format!("locator({s})"),
                StageKind::FilterText(s) => format!("filter_text({s:?})"),
            };
            let with_sel = match stage.selection {
                Some(LocatorIndex::First) => format!("{base}.first()"),
                Some(LocatorIndex::Last) => format!("{base}.last()"),
                Some(LocatorIndex::Nth(i)) => format!("{base}[{i}]"),
                None => base,
            };
            parts.push(with_sel);
        }
        let suffix = match self.index {
            LocatorIndex::First => "[0]".to_string(),
            LocatorIndex::Last => "[last]".to_string(),
            LocatorIndex::Nth(i) => format!("[{i}]"),
        };
        format!("{}{suffix}", parts.join(" >> "))
    }

    pub fn count(&self) -> Result<usize> {
        Ok(self.resolve_all()?.len())
    }

    pub fn exists(&self) -> Result<bool> {
        Ok(self.resolve_one()?.is_some())
    }

    pub fn is_visible(&self) -> Result<bool> {
        let Some(nid) = self.resolve_one()? else {
            return Ok(false);
        };
        dom::is_node_visible(self.page.cdp(), self.page.session_id(), nid, self.page.default_timeout())
    }

    pub fn text_content(&self) -> Result<Option<String>> {
        let Some(nid) = self.resolve_one()? else {
            return Ok(None);
        };
        Ok(Some(dom::get_node_text(
            self.page.cdp(),
            self.page.session_id(),
            nid,
            self.page.default_timeout(),
        )?))
    }

    pub fn get_attribute(&self, name: &str) -> Result<Option<String>> {
        let Some(nid) = self.resolve_one()? else {
            return Ok(None);
        };
        let attrs = dom::get_attributes(
            self.page.cdp(),
            self.page.session_id(),
            nid,
            self.page.default_timeout(),
        )?;
        Ok(attrs.get(name).cloned())
    }

    pub fn bounding_box(&self) -> Result<Option<BoundingBox>> {
        let Some(nid) = self.resolve_one()? else {
            return Ok(None);
        };
        dom::get_box_model(self.page.cdp(), self.page.session_id(), nid, self.page.default_timeout())
    }

    pub fn focus(&self) -> Result<()> {
        let nid = self.wait_for_node(self.page.default_timeout())?.0;
        dom::focus_node(self.page.cdp(), self.page.session_id(), nid, self.page.default_timeout())
    }

    fn is_strict_violation(err: &anyhow::Error) -> bool {
        err.to_string().starts_with("strict mode violation:")
    }

    fn is_node_disabled(&self, nid: i64) -> Option<bool> {
        let attrs = dom::get_attributes(
            self.page.cdp(),
            self.page.session_id(),
            nid,
            self.page.default_timeout(),
        )
        .ok()?;
        Some(attrs.contains_key("disabled"))
    }

    fn wait_for_node(&self, timeout: Duration) -> Result<(i64, BoundingBox)> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(policy) = self.page.fail_fast_policy() {
                crate::browser::diagnostics::enforce_fail_fast(self.page.telemetry(), &policy)?;
            }
            match self.resolve_one() {
                Ok(Some(nid)) => {
                    dom::scroll_into_view(self.page.cdp(), self.page.session_id(), nid, self.page.default_timeout());
                    if dom::is_node_visible(self.page.cdp(), self.page.session_id(), nid, self.page.default_timeout())
                        .unwrap_or(false)
                    {
                        if let Ok(Some(rect)) = dom::get_box_model(
                            self.page.cdp(),
                            self.page.session_id(),
                            nid,
                            self.page.default_timeout(),
                        ) {
                            return Ok((nid, rect));
                        }
                    }
                }
                Ok(None) => {}
                Err(e) if Self::is_strict_violation(&e) => return Err(e),
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        bail!(
            "timed out after {}ms waiting for visible locator {}",
            timeout.as_millis(),
            self.describe()
        )
    }

    fn wait_for_stable_node(&self, timeout: Duration, check_disabled: bool) -> Result<(i64, BoundingBox)> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(policy) = self.page.fail_fast_policy() {
                crate::browser::diagnostics::enforce_fail_fast(self.page.telemetry(), &policy)?;
            }
            match self.resolve_one() {
                Ok(Some(nid)) => {
                    if check_disabled && self.is_node_disabled(nid) == Some(true) {
                        bail!("locator {} is disabled", self.describe());
                    }
                    dom::scroll_into_view(self.page.cdp(), self.page.session_id(), nid, self.page.default_timeout());
                    if dom::is_node_visible(self.page.cdp(), self.page.session_id(), nid, self.page.default_timeout())
                        .unwrap_or(false)
                    {
                        if let Ok(Some(rect1)) = dom::get_box_model(
                            self.page.cdp(),
                            self.page.session_id(),
                            nid,
                            self.page.default_timeout(),
                        ) {
                            std::thread::sleep(STABILITY_DELAY);
                            if let Ok(Some(rect2)) = dom::get_box_model(
                                self.page.cdp(),
                                self.page.session_id(),
                                nid,
                                self.page.default_timeout(),
                            ) {
                                if boxes_stable(&rect1, &rect2, STABILITY_TOLERANCE_PX) {
                                    if check_disabled && self.is_node_disabled(nid) == Some(true) {
                                        bail!("locator {} is disabled", self.describe());
                                    }
                                    return Ok((nid, rect2));
                                }
                            }
                        }
                    }
                }
                Ok(None) => {}
                Err(e) if Self::is_strict_violation(&e) => return Err(e),
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        bail!(
            "timed out after {}ms waiting for stable visible locator {}",
            timeout.as_millis(),
            self.describe()
        )
    }

    pub fn click(&self) -> Result<()> {
        self.click_with(ClickOptions::default())
    }

    pub fn click_with(&self, opts: ClickOptions) -> Result<()> {
        let timeout = opts.timeout.unwrap_or_else(|| self.page.default_timeout());
        let (_, rect) = self.wait_for_stable_node(timeout, true)?;
        let (x, y) = match opts.position {
            Some((ox, oy)) => (rect.x + ox, rect.y + oy),
            None => (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0),
        };
        self.page.mouse().click(x, y, opts.button)
    }

    pub fn dblclick(&self) -> Result<()> {
        let (_, rect) = self.wait_for_stable_node(self.page.default_timeout(), true)?;
        self.page.mouse().dblclick(
            rect.x + rect.width / 2.0,
            rect.y + rect.height / 2.0,
            MouseButton::Left,
        )
    }

    pub fn hover(&self) -> Result<()> {
        let (_, rect) = self.wait_for_stable_node(self.page.default_timeout(), false)?;
        self.page
            .mouse()
            .hover(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
    }

    pub fn drag_to(&self, target: &Locator) -> Result<()> {
        let timeout = self.page.default_timeout();
        let (_, src_rect) = self.wait_for_stable_node(timeout, true)?;
        let (_, dst_rect) = target.wait_for_stable_node(timeout, false)?;
        self.page.mouse().drag(
            src_rect.x + src_rect.width / 2.0,
            src_rect.y + src_rect.height / 2.0,
            dst_rect.x + dst_rect.width / 2.0,
            dst_rect.y + dst_rect.height / 2.0,
            10,
        )
    }

    fn read_best_effort_value(&self, nid: i64) -> Option<String> {
        let cdp = self.page.cdp();
        let sid = self.page.session_id();
        let t = self.page.default_timeout();
        if let Ok(attrs) = dom::get_attributes(cdp, sid, nid, t) {
            if attrs
                .get("type")
                .map(|v| v.eq_ignore_ascii_case("password"))
                .unwrap_or(false)
            {
                return None;
            }
            if let Ok(ax) = cdp.send(
                Some(sid),
                "Accessibility.getPartialAXTree",
                json!({ "nodeId": nid, "fetchRelatives": false }),
                t,
            ) {
                if let Some(val) = extract_ax_value(&ax) {
                    return Some(val);
                }
            }
            return attrs.get("value").cloned();
        }
        None
    }

    /// Pure-CDP text entry: scroll -> focus -> click -> select-all -> Backspace -> `Input.insertText`
    /// with cross-platform modifier (`Meta` on macOS, `Control` elsewhere) and best-effort value verification.
    pub fn fill(&self, value: &str) -> Result<()> {
        let (nid, rect) = self.wait_for_stable_node(self.page.default_timeout(), true)?;
        let modifier = select_all_modifier();
        dom::focus_node(self.page.cdp(), self.page.session_id(), nid, self.page.default_timeout())?;
        self.page.mouse().click(
            rect.x + rect.width / 2.0,
            rect.y + rect.height / 2.0,
            MouseButton::Left,
        )?;
        let kb = self.page.keyboard();
        kb.press_with_modifiers("a", modifier)?;
        kb.press("Backspace")?;
        kb.type_text(value)?;

        // Best-effort verification via Accessibility value or `value` attribute.
        // If empty when a non-empty value was requested, retry entry once.
        if !value.is_empty() {
            if let Some(actual) = self.read_best_effort_value(nid) {
                if actual.is_empty() {
                    kb.press_with_modifiers("a", modifier)?;
                    kb.press("Backspace")?;
                    kb.type_text(value)?;
                }
            }
        }
        Ok(())
    }

    /// Pure-CDP checkbox toggle using live Accessibility `checked` state.
    pub fn check(&self) -> Result<()> {
        self.set_checked(true)
    }

    pub fn uncheck(&self) -> Result<()> {
        self.set_checked(false)
    }

    fn set_checked(&self, wanted: bool) -> Result<()> {
        let (nid, rect) = self.wait_for_stable_node(self.page.default_timeout(), true)?;
        let current = dom::is_node_checked(
            self.page.cdp(),
            self.page.session_id(),
            nid,
            self.page.default_timeout(),
        )?;
        if current != wanted {
            self.page.mouse().click(
                rect.x + rect.width / 2.0,
                rect.y + rect.height / 2.0,
                MouseButton::Left,
            )?;
        }
        Ok(())
    }

    /// Pure-CDP `<select>` option selection by value or label/text.
    pub fn select_option(&self, value: &str) -> Result<()> {
        self.select_option_by(&SelectOption::Value(value.to_string()))
    }

    /// Pure-CDP `<select>` option selection by explicit `SelectOption` (value, label, or index).
    pub fn select_option_by(&self, option: &SelectOption) -> Result<()> {
        self.select_options(std::slice::from_ref(option))
    }

    /// Pure-CDP `<select>` selection supporting single- and multi-select (`multiple` attribute).
    pub fn select_options(&self, options: &[SelectOption]) -> Result<()> {
        if options.is_empty() {
            return Ok(());
        }
        let (nid, _) = self.wait_for_stable_node(self.page.default_timeout(), true)?;
        let cdp = self.page.cdp();
        let sid = self.page.session_id();
        let t = self.page.default_timeout();

        let select_attrs = dom::get_attributes(cdp, sid, nid, t)?;
        let is_multiple = select_attrs.contains_key("multiple");
        let opt_ids = dom::query_child_selector_all(cdp, sid, nid, "option", t)?;

        let mut opt_meta = Vec::with_capacity(opt_ids.len());
        for oid in &opt_ids {
            let attrs = dom::get_attributes(cdp, sid, *oid, t)?;
            let attr_val = attrs.get("value").cloned().unwrap_or_default();
            let attr_label = attrs.get("label").cloned().unwrap_or_default();
            let txt = dom::get_node_text(cdp, sid, *oid, t)?;
            opt_meta.push((attr_val, attr_label, txt));
        }

        let mut target_indices = Vec::with_capacity(options.len());
        for opt in options {
            let Some(idx) = match_select_option(&opt_meta, opt) else {
                bail!("option {opt:?} not found in {}", self.describe());
            };
            target_indices.push(idx);
        }
        target_indices.sort_unstable();
        target_indices.dedup();

        dom::focus_node(cdp, sid, nid, t)?;
        let kb = self.page.keyboard();
        if !is_multiple && target_indices.len() == 1 {
            kb.press("Home")?;
            for _ in 0..target_indices[0] {
                kb.press("ArrowDown")?;
            }
            return Ok(());
        }

        // Multi-select navigation using platform modifier + ArrowDown/Space.
        let modifier = select_all_modifier();
        kb.press("Home")?;
        if !target_indices.contains(&0) {
            kb.press_with_modifiers("Space", modifier)?;
        }
        for idx in 1..opt_ids.len() {
            kb.press_with_modifiers("ArrowDown", modifier)?;
            if target_indices.contains(&idx) {
                kb.press_with_modifiers("Space", modifier)?;
            }
        }
        Ok(())
    }

    /// Auto-retrying assertion that the element's text contains `expected`.
    pub fn expect_text(&self, expected: &str, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        let mut last: Option<String> = None;
        while Instant::now() < deadline {
            if let Some(policy) = self.page.fail_fast_policy() {
                crate::browser::diagnostics::enforce_fail_fast(self.page.telemetry(), &policy)?;
            }
            if let Ok(Some(txt)) = self.text_content() {
                if txt.contains(expected) {
                    return Ok(());
                }
                last = Some(txt);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        bail!(
            "expect_text timed out after {}ms for {} (expected substring {:?}, last observed {:?})",
            timeout.as_millis(),
            self.describe(),
            expected,
            last
        )
    }

    /// Auto-retrying assertion that attribute `name` equals `expected`.
    pub fn expect_attribute(&self, name: &str, expected: &str, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        let mut last: Option<String> = None;
        while Instant::now() < deadline {
            if let Some(policy) = self.page.fail_fast_policy() {
                crate::browser::diagnostics::enforce_fail_fast(self.page.telemetry(), &policy)?;
            }
            if let Ok(val) = self.get_attribute(name) {
                if val.as_deref() == Some(expected) {
                    return Ok(());
                }
                last = val;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        bail!(
            "expect_attribute timed out after {}ms for {} (attribute {:?}, expected {:?}, last observed {:?})",
            timeout.as_millis(),
            self.describe(),
            name,
            expected,
            last
        )
    }

    /// Auto-retrying assertion that the locator matches exactly `expected` elements.
    pub fn expect_count(&self, expected: usize, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        let mut last: Option<usize> = None;
        while Instant::now() < deadline {
            if let Some(policy) = self.page.fail_fast_policy() {
                crate::browser::diagnostics::enforce_fail_fast(self.page.telemetry(), &policy)?;
            }
            if let Ok(n) = self.count() {
                if n == expected {
                    return Ok(());
                }
                last = Some(n);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        bail!(
            "expect_count timed out after {}ms for {} (expected {}, last observed {:?})",
            timeout.as_millis(),
            self.describe(),
            expected,
            last
        )
    }

    /// Auto-retrying assertion that the locator becomes visible.
    pub fn expect_visible(&self, timeout: Duration) -> Result<()> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(policy) = self.page.fail_fast_policy() {
                crate::browser::diagnostics::enforce_fail_fast(self.page.telemetry(), &policy)?;
            }
            if matches!(self.is_visible(), Ok(true)) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        bail!(
            "expect_visible timed out after {}ms for {}",
            timeout.as_millis(),
            self.describe()
        )
    }

    pub fn screenshot(&self, path: Option<&Path>) -> Result<Vec<u8>> {
        let (_, rect) = self.wait_for_node(self.page.default_timeout())?;
        self.page.screenshot(ScreenshotOptions {
            path: path.map(Path::to_path_buf),
            full_page: false,
            clip: Some(rect),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_stable_checks_tolerance() {
        let a = BoundingBox { x: 10.0, y: 20.0, width: 100.0, height: 40.0 };
        let b = BoundingBox { x: 10.8, y: 19.3, width: 100.5, height: 39.2 };
        let c = BoundingBox { x: 12.0, y: 20.0, width: 100.0, height: 40.0 };
        assert!(boxes_stable(&a, &b, 1.0));
        assert!(!boxes_stable(&a, &c, 1.0));
    }

    #[test]
    fn apply_index_handles_first_last_and_nth() {
        let nodes = vec![10, 20, 30];
        assert_eq!(apply_index(nodes.clone(), LocatorIndex::First), Some(10));
        assert_eq!(apply_index(nodes.clone(), LocatorIndex::Last), Some(30));
        assert_eq!(apply_index(nodes.clone(), LocatorIndex::Nth(1)), Some(20));
        assert_eq!(apply_index(nodes, LocatorIndex::Nth(5)), None);
        assert_eq!(apply_index(Vec::new(), LocatorIndex::Last), None);
    }

    #[test]
    fn match_select_option_supports_value_label_and_index() {
        let opts = vec![
            ("us".into(), "United States".into(), "USA".into()),
            ("au".into(), "".into(), "Australia".into()),
            ("nz".into(), "Aotearoa".into(), "New Zealand".into()),
        ];
        assert_eq!(match_select_option(&opts, &SelectOption::Value("au".into())), Some(1));
        assert_eq!(match_select_option(&opts, &SelectOption::Label("United States".into())), Some(0));
        assert_eq!(match_select_option(&opts, &SelectOption::Label("New Zealand".into())), Some(2));
        assert_eq!(match_select_option(&opts, &SelectOption::Index(2)), Some(2));
        assert_eq!(match_select_option(&opts, &SelectOption::Index(9)), None);
        assert_eq!(match_select_option(&opts, &SelectOption::Value("uk".into())), None);
    }

    #[test]
    fn extract_ax_value_reads_string_and_scalar_values() {
        assert_eq!(
            extract_ax_value(&json!({ "nodes": [{ "value": { "value": "hello" } }] })),
            Some("hello".into())
        );
        assert_eq!(
            extract_ax_value(&json!({ "nodes": [{ "value": { "value": 42 } }] })),
            Some("42".into())
        );
        assert_eq!(extract_ax_value(&json!({ "nodes": [{}] })), None);
    }

    #[test]
    fn dedup_preserve_order_keeps_first_occurrence() {
        assert_eq!(dedup_preserve_order(vec![3, 1, 3, 2, 1, 4]), vec![3, 1, 2, 4]);
    }
}
