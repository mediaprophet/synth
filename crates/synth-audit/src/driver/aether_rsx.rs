// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Aether RSX AccessKit semantic-tree [`AuditDriver`] supporting role/id queries,
//! simulated focus/click/fill mutations, and accessible-name auditing.

use std::collections::BTreeSet;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::driver::{AuditDriver, DriverCapabilities, DriverKind};
use crate::telemetry_contract::WebizenAuditTelemetry;

/// Interactive roles that require a non-empty accessible name.
const INTERACTIVE_ROLES: &[&str] = &[
    "button",
    "link",
    "textbox",
    "searchbox",
    "combobox",
    "listbox",
    "checkbox",
    "radio",
    "switch",
    "slider",
    "spinbutton",
    "tab",
    "menuitem",
];

/// Capability matrix for [`AetherRsxDriver`].
pub fn capabilities() -> DriverCapabilities {
    DriverCapabilities {
        supports_navigation: true,
        supports_dom_selectors: true,
        supports_aria_snapshot: true,
        supports_screenshots: false,
        supports_telemetry: true,
        supports_wgsl_validation: false,
        supports_gpu_pass_timings: false,
        supports_aux_buffer_diff: false,
        supports_a11y_audit: true,
        zero_js_eval: true,
    }
}

/// Serializable node in an Aether RSX AccessKit semantic tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessKitNode {
    pub id: String,
    pub role: String,
    pub name: String,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub children: Vec<AccessKitNode>,
}

/// In-process AccessKit semantic-tree driver for Aether RSX interfaces.
#[derive(Debug, Clone)]
pub struct AetherRsxDriver {
    root: AccessKitNode,
    current_url: String,
    last_telemetry: Option<WebizenAuditTelemetry>,
    click_log: Vec<String>,
    closed: bool,
}

impl AetherRsxDriver {
    pub fn new(root: AccessKitNode) -> Self {
        Self {
            root,
            current_url: String::new(),
            last_telemetry: None,
            click_log: Vec::new(),
            closed: false,
        }
    }

    pub fn with_url(url: impl Into<String>, root: AccessKitNode) -> Self {
        Self {
            root,
            current_url: url.into(),
            last_telemetry: None,
            click_log: Vec::new(),
            closed: false,
        }
    }

    pub fn root(&self) -> &AccessKitNode {
        &self.root
    }

    pub fn current_url(&self) -> &str {
        &self.current_url
    }

    pub fn click_log(&self) -> &[String] {
        &self.click_log
    }

    pub fn set_telemetry(&mut self, telemetry: WebizenAuditTelemetry) {
        self.last_telemetry = Some(telemetry);
    }

    /// Return all nodes matching `role` (case-insensitive) in depth-first order.
    pub fn find_by_role(&self, role: &str) -> Vec<&AccessKitNode> {
        let mut out = Vec::new();
        collect_by_role(&self.root, role, &mut out);
        out
    }

    /// Find the first node matching exact `id` in depth-first order.
    pub fn find_by_id(&self, id: &str) -> Option<&AccessKitNode> {
        find_id_ref(&self.root, id)
    }

    /// Mutably find the first node matching exact `id` in depth-first order.
    pub fn find_by_id_mut(&mut self, id: &str) -> Option<&mut AccessKitNode> {
        find_id_mut(&mut self.root, id)
    }

    /// Move focus exclusively to the node identified by `id`.
    pub fn focus(&mut self, id: &str) -> Result<()> {
        let target = self
            .find_by_id(id)
            .with_context(|| format!("AccessKit node '{id}' not found"))?;
        if target.disabled {
            bail!("cannot focus disabled AccessKit node '{id}'");
        }
        clear_focus_recursive(&mut self.root);
        let node = self
            .find_by_id_mut(id)
            .with_context(|| format!("AccessKit node '{id}' not found"))?;
        node.focused = true;
        Ok(())
    }

    /// Simulate activating the node identified by `id`.
    pub fn click(&mut self, id: &str) -> Result<()> {
        let target = self
            .find_by_id(id)
            .with_context(|| format!("AccessKit node '{id}' not found"))?;
        if target.disabled {
            bail!("cannot click disabled AccessKit node '{id}'");
        }
        self.focus(id)?;
        self.click_log.push(id.to_string());
        Ok(())
    }

    /// Simulate replacing the value of the node identified by `id`.
    pub fn fill(&mut self, id: &str, value: &str) -> Result<()> {
        let target = self
            .find_by_id(id)
            .with_context(|| format!("AccessKit node '{id}' not found"))?;
        if target.disabled {
            bail!("cannot fill disabled AccessKit node '{id}'");
        }
        self.focus(id)?;
        let node = self
            .find_by_id_mut(id)
            .with_context(|| format!("AccessKit node '{id}' not found"))?;
        node.value = Some(value.to_string());
        Ok(())
    }

    /// Audit the semantic tree for missing accessible names on interactive
    /// controls and duplicate non-empty node IDs.
    pub fn audit_accessibility(&self) -> Vec<String> {
        let mut issues = Vec::new();
        let mut seen_ids = BTreeSet::new();
        audit_recursive(&self.root, &mut seen_ids, &mut issues);
        issues
    }

    fn resolve_selector_id(&self, selector: &str) -> Result<String> {
        let trimmed = selector.trim();
        if let Some(id) = trimmed.strip_prefix('#') {
            if self.find_by_id(id).is_some() {
                return Ok(id.to_string());
            }
            bail!("AccessKit selector '{selector}' matched no node");
        }
        if let Some(role) = trimmed.strip_prefix("role=") {
            let first = self
                .find_by_role(role)
                .into_iter()
                .next()
                .with_context(|| format!("AccessKit role selector '{selector}' matched no node"))?;
            return Ok(first.id.clone());
        }
        if self.find_by_id(trimmed).is_some() {
            return Ok(trimmed.to_string());
        }
        bail!("AccessKit selector '{selector}' matched no node")
    }
}

fn collect_by_role<'a>(node: &'a AccessKitNode, role: &str, out: &mut Vec<&'a AccessKitNode>) {
    if node.role.eq_ignore_ascii_case(role) {
        out.push(node);
    }
    for child in &node.children {
        collect_by_role(child, role, out);
    }
}

fn find_id_ref<'a>(node: &'a AccessKitNode, id: &str) -> Option<&'a AccessKitNode> {
    if node.id == id {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_id_ref(child, id) {
            return Some(found);
        }
    }
    None
}

fn find_id_mut<'a>(node: &'a mut AccessKitNode, id: &str) -> Option<&'a mut AccessKitNode> {
    if node.id == id {
        return Some(node);
    }
    for child in &mut node.children {
        if let Some(found) = find_id_mut(child, id) {
            return Some(found);
        }
    }
    None
}

fn clear_focus_recursive(node: &mut AccessKitNode) {
    node.focused = false;
    for child in &mut node.children {
        clear_focus_recursive(child);
    }
}

fn audit_recursive(
    node: &AccessKitNode,
    seen_ids: &mut BTreeSet<String>,
    issues: &mut Vec<String>,
) {
    if !node.id.is_empty() && !seen_ids.insert(node.id.clone()) {
        issues.push(format!("duplicate AccessKit node id '{}'", node.id));
    }
    let role_lower = node.role.to_ascii_lowercase();
    if INTERACTIVE_ROLES.contains(&role_lower.as_str()) && node.name.trim().is_empty() {
        issues.push(format!(
            "interactive {} node '{}' lacks an accessible name",
            node.role, node.id
        ));
    }
    for child in &node.children {
        audit_recursive(child, seen_ids, issues);
    }
}

impl AuditDriver for AetherRsxDriver {
    fn kind(&self) -> DriverKind {
        DriverKind::AetherRsx
    }

    fn capabilities(&self) -> DriverCapabilities {
        capabilities()
    }

    fn navigate(&mut self, url: &str) -> Result<()> {
        if self.closed {
            bail!("AetherRsxDriver is closed");
        }
        self.current_url = url.to_string();
        Ok(())
    }

    fn click_selector(&mut self, selector: &str) -> Result<()> {
        let id = self.resolve_selector_id(selector)?;
        self.click(&id)
    }

    fn fill_selector(&mut self, selector: &str, value: &str) -> Result<()> {
        let id = self.resolve_selector_id(selector)?;
        self.fill(&id, value)
    }

    fn text_of(&mut self, selector: &str) -> Result<String> {
        let id = self.resolve_selector_id(selector)?;
        let node = self
            .find_by_id(&id)
            .with_context(|| format!("AccessKit node '{id}' not found"))?;
        Ok(node
            .value
            .clone()
            .unwrap_or_else(|| node.name.clone()))
    }

    fn aria_snapshot(&mut self) -> Result<Value> {
        Ok(serde_json::to_value(&self.root)?)
    }

    fn screenshot_png(&mut self) -> Result<Vec<u8>> {
        bail!("AetherRsxDriver inspects the AccessKit semantic tree and does not capture PNG screenshots")
    }

    fn read_telemetry(&mut self) -> Result<Option<WebizenAuditTelemetry>> {
        Ok(self.last_telemetry.clone())
    }

    fn close(&mut self) -> Result<()> {
        self.closed = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tree() -> AccessKitNode {
        AccessKitNode {
            id: "root".to_string(),
            role: "window".to_string(),
            name: "Studio".to_string(),
            disabled: false,
            focused: false,
            value: None,
            children: vec![
                AccessKitNode {
                    id: "search".to_string(),
                    role: "textbox".to_string(),
                    name: "Filter assets".to_string(),
                    disabled: false,
                    focused: true,
                    value: Some(String::new()),
                    children: Vec::new(),
                },
                AccessKitNode {
                    id: "run_btn".to_string(),
                    role: "button".to_string(),
                    name: "Run audit".to_string(),
                    disabled: false,
                    focused: false,
                    value: None,
                    children: Vec::new(),
                },
                AccessKitNode {
                    id: "disabled_btn".to_string(),
                    role: "button".to_string(),
                    name: "Export".to_string(),
                    disabled: true,
                    focused: false,
                    value: None,
                    children: Vec::new(),
                },
            ],
        }
    }

    #[test]
    fn semantic_queries_and_mutations_work() {
        let mut driver = AetherRsxDriver::new(sample_tree());
        assert_eq!(driver.find_by_role("button").len(), 2);
        assert!(driver.find_by_id("search").unwrap().focused);

        driver.fill_selector("#search", "koala").unwrap();
        assert_eq!(driver.text_of("#search").unwrap(), "koala");

        driver.click_selector("role=button").unwrap();
        assert!(driver.find_by_id("run_btn").unwrap().focused);
        assert!(!driver.find_by_id("search").unwrap().focused);
        assert_eq!(driver.click_log(), &["run_btn".to_string()]);

        assert!(driver.click("#disabled_btn").is_err());
        assert!(driver.fill("#disabled_btn", "nope").is_err());
        assert!(driver.click("#missing").is_err());

        let snap = driver.aria_snapshot().unwrap();
        assert_eq!(snap["id"], "root");
        driver.navigate("qualia://studio/audit").unwrap();
        assert_eq!(driver.current_url(), "qualia://studio/audit");
        driver.close().unwrap();
    }

    #[test]
    fn accessibility_audit_flags_unnamed_controls_and_duplicate_ids() {
        let good = AetherRsxDriver::new(sample_tree());
        assert!(good.audit_accessibility().is_empty());

        let bad_tree = AccessKitNode {
            id: "root".to_string(),
            role: "window".to_string(),
            name: "Bad".to_string(),
            disabled: false,
            focused: false,
            value: None,
            children: vec![
                AccessKitNode {
                    id: "icon_btn".to_string(),
                    role: "button".to_string(),
                    name: "   ".to_string(),
                    disabled: false,
                    focused: false,
                    value: None,
                    children: Vec::new(),
                },
                AccessKitNode {
                    id: "dup".to_string(),
                    role: "textbox".to_string(),
                    name: "".to_string(),
                    disabled: false,
                    focused: false,
                    value: None,
                    children: Vec::new(),
                },
                AccessKitNode {
                    id: "dup".to_string(),
                    role: "button".to_string(),
                    name: "OK".to_string(),
                    disabled: false,
                    focused: false,
                    value: None,
                    children: Vec::new(),
                },
            ],
        };
        let bad = AetherRsxDriver::new(bad_tree);
        let issues = bad.audit_accessibility();
        assert_eq!(issues.len(), 3, "unexpected issues: {issues:?}");
    }
}
