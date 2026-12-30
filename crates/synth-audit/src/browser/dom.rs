// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-CDP DOM, CSS, and Accessibility query engine (ZERO JavaScript evaluation).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::browser::cdp::CdpConnection;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundingBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Fetch the root document `nodeId` (shallow depth 0).
pub fn get_document_root(
    cdp: &CdpConnection,
    sid: &str,
    timeout: Duration,
) -> Result<i64> {
    let resp = cdp.send(Some(sid), "DOM.getDocument", json!({ "depth": 0 }), timeout)?;
    Ok(resp
        .get("root")
        .and_then(|r| r.get("nodeId"))
        .and_then(Value::as_i64)
        .unwrap_or(0))
}

/// Query all matching DOM `nodeId`s for a CSS selector via `DOM.querySelectorAll`.
pub fn query_selector_all(
    cdp: &CdpConnection,
    sid: &str,
    selector: &str,
    timeout: Duration,
) -> Result<Vec<i64>> {
    let root_id = get_document_root(cdp, sid, timeout)?;
    if root_id == 0 {
        return Ok(Vec::new());
    }
    let resp = cdp.send(
        Some(sid),
        "DOM.querySelectorAll",
        json!({ "nodeId": root_id, "selector": selector }),
        timeout,
    )?;
    Ok(resp
        .get("nodeIds")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default())
}

/// Query matching `<option>` descendant `nodeId`s inside a `<select>` element.
pub fn query_child_selector_all(
    cdp: &CdpConnection,
    sid: &str,
    parent_node_id: i64,
    selector: &str,
    timeout: Duration,
) -> Result<Vec<i64>> {
    let resp = cdp.send(
        Some(sid),
        "DOM.querySelectorAll",
        json!({ "nodeId": parent_node_id, "selector": selector }),
        timeout,
    )?;
    Ok(resp
        .get("nodeIds")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default())
}

/// Query DOM `nodeId`s by ARIA role and accessible name via `Accessibility.queryAXTree`.
pub fn query_by_role(
    cdp: &CdpConnection,
    sid: &str,
    role: &str,
    name: Option<&str>,
    exact: bool,
    timeout: Duration,
) -> Result<Vec<i64>> {
    let root_id = get_document_root(cdp, sid, timeout)?;
    if root_id == 0 {
        return Ok(Vec::new());
    }
    let mut params = json!({
        "nodeId": root_id,
        "role": role,
    });
    if let Some(n) = name {
        if exact {
            params["accessibleName"] = json!(n);
        }
    }
    let resp = cdp.send(Some(sid), "Accessibility.queryAXTree", params, timeout)?;
    let mut backend_ids = Vec::new();
    if let Some(nodes) = resp.get("nodes").and_then(Value::as_array) {
        for n in nodes {
            if n.get("ignored").and_then(Value::as_bool).unwrap_or(false) {
                continue;
            }
            if let (Some(wanted), false) = (name, exact) {
                let ax_name = n
                    .get("name")
                    .and_then(|v| v.get("value"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if !ax_name.to_ascii_lowercase().contains(&wanted.to_ascii_lowercase()) {
                    continue;
                }
            }
            if let Some(bid) = n.get("backendDOMNodeId").and_then(Value::as_i64) {
                backend_ids.push(bid);
            }
        }
    }
    if backend_ids.is_empty() {
        return Ok(Vec::new());
    }
    let pushed = cdp.send(
        Some(sid),
        "DOM.pushNodesByBackendIdsToFrontend",
        json!({ "backendNodeIds": backend_ids }),
        timeout,
    )?;
    Ok(pushed
        .get("nodeIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_i64)
                .filter(|&id| id > 0)
                .collect()
        })
        .unwrap_or_default())
}

fn extract_node_text_recursive(node: &Value, out: &mut String) {
    let node_type = node.get("nodeType").and_then(Value::as_i64).unwrap_or(0);
    if node_type == 3 {
        if let Some(val) = node.get("nodeValue").and_then(Value::as_str) {
            out.push_str(val);
        }
        return;
    }
    let name = node
        .get("nodeName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_uppercase();
    if matches!(name.as_str(), "SCRIPT" | "STYLE" | "NOSCRIPT") {
        return;
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for ch in children {
            extract_node_text_recursive(ch, out);
        }
    }
    if let Some(shadow_roots) = node.get("shadowRoots").and_then(Value::as_array) {
        for sr in shadow_roots {
            extract_node_text_recursive(sr, out);
        }
    }
    if let Some(content_doc) = node.get("contentDocument") {
        extract_node_text_recursive(content_doc, out);
    }
}

fn find_deepest_text_matches(node: &Value, needle: &str, exact: bool, out: &mut Vec<i64>) -> bool {
    let node_type = node.get("nodeType").and_then(Value::as_i64).unwrap_or(0);
    if !matches!(node_type, 1 | 9 | 11) {
        return false;
    }
    let name = node
        .get("nodeName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_uppercase();
    if node_type == 1 && matches!(name.as_str(), "SCRIPT" | "STYLE" | "NOSCRIPT" | "HEAD") {
        return false;
    }
    let mut child_matched = false;
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for ch in children {
            if find_deepest_text_matches(ch, needle, exact, out) {
                child_matched = true;
            }
        }
    }
    if let Some(shadow_roots) = node.get("shadowRoots").and_then(Value::as_array) {
        for sr in shadow_roots {
            if find_deepest_text_matches(sr, needle, exact, out) {
                child_matched = true;
            }
        }
    }
    if let Some(content_doc) = node.get("contentDocument") {
        if find_deepest_text_matches(content_doc, needle, exact, out) {
            child_matched = true;
        }
    }
    if child_matched || node_type != 1 || matches!(name.as_str(), "HTML" | "BODY") {
        return child_matched;
    }
    let mut txt = String::new();
    extract_node_text_recursive(node, &mut txt);
    let trimmed = txt.trim();
    if trimmed.is_empty() {
        return false;
    }
    let matched = if exact {
        trimmed == needle
    } else {
        trimmed.to_ascii_lowercase().contains(&needle.to_ascii_lowercase())
    };
    if matched {
        if let Some(id) = node.get("nodeId").and_then(Value::as_i64) {
            out.push(id);
            return true;
        }
    }
    false
}

/// Find deepest element `nodeId`s matching visible text via pure `DOM.getDocument`,
/// piercing Shadow DOM (`shadowRoots`) and iframes (`contentDocument`).
pub fn query_by_text(
    cdp: &CdpConnection,
    sid: &str,
    text: &str,
    exact: bool,
    timeout: Duration,
) -> Result<Vec<i64>> {
    let resp = cdp.send(
        Some(sid),
        "DOM.getDocument",
        json!({ "depth": -1, "pierce": true }),
        timeout,
    )?;
    let mut matches = Vec::new();
    if let Some(root) = resp.get("root") {
        let _ = find_deepest_text_matches(root, text, exact, &mut matches);
    }
    Ok(matches)
}

/// Return attributes map for a DOM `nodeId` via `DOM.getAttributes`.
pub fn get_attributes(
    cdp: &CdpConnection,
    sid: &str,
    node_id: i64,
    timeout: Duration,
) -> Result<BTreeMap<String, String>> {
    let resp = cdp.send(
        Some(sid),
        "DOM.getAttributes",
        json!({ "nodeId": node_id }),
        timeout,
    )?;
    let mut map = BTreeMap::new();
    if let Some(arr) = resp.get("attributes").and_then(Value::as_array) {
        let mut iter = arr.iter();
        while let (Some(k), Some(v)) = (iter.next(), iter.next()) {
            if let (Some(ks), Some(vs)) = (k.as_str(), v.as_str()) {
                map.insert(ks.to_string(), vs.to_string());
            }
        }
    }
    Ok(map)
}

pub fn get_outer_html(
    cdp: &CdpConnection,
    sid: &str,
    node_id: i64,
    timeout: Duration,
) -> Result<String> {
    let resp = cdp.send(
        Some(sid),
        "DOM.getOuterHTML",
        json!({ "nodeId": node_id }),
        timeout,
    )?;
    Ok(resp
        .get("outerHTML")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string())
}

fn decode_html_entity(entity: &str) -> Option<String> {
    match entity {
        "amp" => Some("&".to_string()),
        "lt" => Some("<".to_string()),
        "gt" => Some(">".to_string()),
        "quot" => Some("\"".to_string()),
        "apos" => Some("'".to_string()),
        "nbsp" => Some(" ".to_string()),
        _ => {
            if let Some(hex) = entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X")) {
                let code = u32::from_str_radix(hex, 16).ok()?;
                char::from_u32(code).map(|c| c.to_string())
            } else if let Some(dec) = entity.strip_prefix('#') {
                let code = dec.parse::<u32>().ok()?;
                char::from_u32(code).map(|c| c.to_string())
            } else {
                None
            }
        }
    }
}

fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi_rel) = input[i + 1..].find(';') {
                // Guard against absurdly long non-entity spans.
                if semi_rel > 0 && semi_rel <= 16 {
                    let entity = &input[i + 1..i + 1 + semi_rel];
                    if let Some(decoded) = decode_html_entity(entity) {
                        out.push_str(&decoded);
                        i += semi_rel + 2;
                        continue;
                    }
                }
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn parse_tag_name(raw_tag: &str) -> (bool, String) {
    let trimmed = raw_tag.trim_start();
    let (is_close, rest) = if let Some(r) = trimmed.strip_prefix('/') {
        (true, r.trim_start())
    } else {
        (false, trimmed)
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ':' || *c == '_')
        .collect::<String>()
        .to_ascii_lowercase();
    (is_close, name)
}

fn is_raw_text_skip_tag(name: &str) -> bool {
    matches!(name, "script" | "style" | "noscript")
}

/// Pure-Rust HTML-to-plain-text tokenizer.
/// Skips `<script>`, `<style>`, `<noscript>`, HTML comments (`<!-- ... -->`),
/// and handles quoted `<`/`>` inside tag attributes. Decodes numeric
/// (`&#...;`, `&#x...;`) and common named HTML entities in a single pass.
pub fn strip_html_to_text(html: &str) -> String {
    let mut raw_text = String::with_capacity(html.len());
    let bytes = html.as_bytes();
    let mut i = 0;
    let mut skip_tag: Option<&'static str> = None;

    while i < bytes.len() {
        // Inside raw-text skip tags (<script>/<style>/<noscript>), scan directly
        // for the matching closing tag so JS/CSS comparisons like `1 < 2` or quotes
        // never desync the tokenizer.
        if let Some(active_skip) = skip_tag {
            if bytes[i] == b'<' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                let rest = &html[i + 2..];
                if rest.len() >= active_skip.len()
                    && rest.as_bytes()[..active_skip.len()]
                        .eq_ignore_ascii_case(active_skip.as_bytes())
                {
                    let after_name = &rest[active_skip.len()..];
                    let next = after_name.as_bytes().first().copied();
                    if matches!(next, Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') | Some(b'/')) {
                        if let Some(gt) = after_name.find('>') {
                            i += 2 + active_skip.len() + gt + 1;
                            skip_tag = None;
                            continue;
                        }
                    }
                }
            }
            i += 1;
            continue;
        }

        if bytes[i] == b'<' {
            // HTML comment: <!-- ... -->
            if html[i..].starts_with("<!--") {
                if let Some(end_rel) = html[i + 4..].find("-->") {
                    i += 4 + end_rel + 3;
                } else {
                    break;
                }
                continue;
            }

            // Scan tag respecting single/double quoted attributes.
            let mut j = i + 1;
            let mut quote: Option<u8> = None;
            while j < bytes.len() {
                let b = bytes[j];
                if let Some(q) = quote {
                    if b == q {
                        quote = None;
                    }
                } else if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'>' {
                    break;
                }
                j += 1;
            }
            if j >= bytes.len() {
                // Unterminated tag at EOF.
                break;
            }
            let tag_inner = &html[i + 1..j];
            let (is_close, tag_name) = parse_tag_name(tag_inner);
            let self_closing = !is_close && tag_inner.trim_end().ends_with('/');

            if let Some(active_skip) = skip_tag {
                if is_close && tag_name == active_skip {
                    skip_tag = None;
                }
            } else if !is_close && !self_closing && is_raw_text_skip_tag(&tag_name) {
                skip_tag = match tag_name.as_str() {
                    "script" => Some("script"),
                    "style" => Some("style"),
                    "noscript" => Some("noscript"),
                    _ => None,
                };
            }

            i = j + 1;
            continue;
        }

        if skip_tag.is_some() {
            i += 1;
            continue;
        }

        if let Some(ch) = html[i..].chars().next() {
            raw_text.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    decode_html_entities(&raw_text).trim().to_string()
}

pub fn get_node_text(
    cdp: &CdpConnection,
    sid: &str,
    node_id: i64,
    timeout: Duration,
) -> Result<String> {
    let html = get_outer_html(cdp, sid, node_id, timeout)?;
    Ok(strip_html_to_text(&html))
}

/// Read the `border` box quad of a DOM node via `DOM.getBoxModel`.
pub fn get_box_model(
    cdp: &CdpConnection,
    sid: &str,
    node_id: i64,
    timeout: Duration,
) -> Result<Option<BoundingBox>> {
    let resp = match cdp.send(
        Some(sid),
        "DOM.getBoxModel",
        json!({ "nodeId": node_id }),
        timeout,
    ) {
        Ok(r) => r,
        Err(_) => return Ok(None),
    };
    let Some(quad) = resp
        .get("model")
        .and_then(|m| m.get("border"))
        .and_then(Value::as_array)
    else {
        return Ok(None);
    };
    if quad.len() < 8 {
        return Ok(None);
    }
    let xs = [
        quad[0].as_f64().unwrap_or(0.0),
        quad[2].as_f64().unwrap_or(0.0),
        quad[4].as_f64().unwrap_or(0.0),
        quad[6].as_f64().unwrap_or(0.0),
    ];
    let ys = [
        quad[1].as_f64().unwrap_or(0.0),
        quad[3].as_f64().unwrap_or(0.0),
        quad[5].as_f64().unwrap_or(0.0),
        quad[7].as_f64().unwrap_or(0.0),
    ];
    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let w = (max_x - min_x).max(0.0);
    let h = (max_y - min_y).max(0.0);
    if w == 0.0 && h == 0.0 {
        return Ok(None);
    }
    Ok(Some(BoundingBox {
        x: min_x,
        y: min_y,
        width: w,
        height: h,
    }))
}

fn styles_indicate_hidden(styles: &[Value]) -> bool {
    for entry in styles {
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let val = entry
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if (name == "display" && val == "none")
            || (name == "visibility" && (val == "hidden" || val == "collapse"))
            || (name == "opacity" && val.parse::<f64>().map(|v| v <= 0.0).unwrap_or(false))
            || (name == "pointer-events" && val == "none")
        {
            return true;
        }
    }
    false
}

fn attrs_indicate_hidden(attrs: &BTreeMap<String, String>) -> bool {
    if attrs
        .get("aria-hidden")
        .map(|v| v.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        return true;
    }
    attrs.contains_key("inert") || attrs.contains_key("disabled")
}

fn is_single_node_hidden(
    cdp: &CdpConnection,
    sid: &str,
    node_id: i64,
    timeout: Duration,
) -> bool {
    if let Ok(resp) = cdp.send(
        Some(sid),
        "CSS.getComputedStyleForNode",
        json!({ "nodeId": node_id }),
        timeout,
    ) {
        if let Some(styles) = resp.get("computedStyle").and_then(Value::as_array) {
            if styles_indicate_hidden(styles) {
                return true;
            }
        }
    }
    if let Ok(attrs) = get_attributes(cdp, sid, node_id, timeout) {
        if attrs_indicate_hidden(&attrs) {
            return true;
        }
    }
    false
}

#[cfg(test)]
fn find_ancestor_chain(node: &Value, target_node_id: i64, stack: &mut Vec<i64>) -> bool {
    let node_type = node.get("nodeType").and_then(Value::as_i64).unwrap_or(0);
    let node_id = node.get("nodeId").and_then(Value::as_i64).unwrap_or(0);
    if node_id == target_node_id {
        return true;
    }
    let pushed = node_type == 1 && node_id > 0;
    if pushed {
        stack.push(node_id);
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for ch in children {
            if find_ancestor_chain(ch, target_node_id, stack) {
                return true;
            }
        }
    }
    if let Some(shadow_roots) = node.get("shadowRoots").and_then(Value::as_array) {
        for sr in shadow_roots {
            if find_ancestor_chain(sr, target_node_id, stack) {
                return true;
            }
        }
    }
    if let Some(content_doc) = node.get("contentDocument") {
        if find_ancestor_chain(content_doc, target_node_id, stack) {
            return true;
        }
    }
    if pushed {
        stack.pop();
    }
    false
}

fn collect_ancestor_ids(
    cdp: &CdpConnection,
    sid: &str,
    node_id: i64,
    timeout: Duration,
) -> Vec<i64> {
    // Walk `parentId` via `DOM.describeNode` ONLY — never call `DOM.getDocument`
    // here because Chrome invalidates live frontend `nodeId`s when `getDocument` runs.
    let mut ancestors = Vec::new();
    let mut visited = HashSet::new();
    let mut current = node_id;
    visited.insert(current);
    for _ in 0..64 {
        let Ok(resp) = cdp.send(
            Some(sid),
            "DOM.describeNode",
            json!({ "nodeId": current, "depth": 0 }),
            timeout,
        ) else {
            break;
        };
        let Some(parent_id) = resp
            .get("node")
            .and_then(|n| n.get("parentId"))
            .and_then(Value::as_i64)
            .filter(|&id| id > 0)
        else {
            break;
        };
        if !visited.insert(parent_id) {
            break;
        }
        let parent_type = resp
            .get("node")
            .and_then(|n| n.get("nodeType"))
            .and_then(Value::as_i64)
            .unwrap_or(1);
        if parent_type != 9 && parent_type != 11 {
            ancestors.push(parent_id);
        }
        current = parent_id;
    }
    ancestors
}

pub fn is_node_visible(
    cdp: &CdpConnection,
    sid: &str,
    node_id: i64,
    timeout: Duration,
) -> Result<bool> {
    if is_single_node_hidden(cdp, sid, node_id, timeout) {
        return Ok(false);
    }
    let has_box = get_box_model(cdp, sid, node_id, timeout)?
        .map(|b| b.width > 0.0 && b.height > 0.0)
        .unwrap_or(false);
    if !has_box {
        return Ok(false);
    }
    for ancestor_id in collect_ancestor_ids(cdp, sid, node_id, timeout) {
        if is_single_node_hidden(cdp, sid, ancestor_id, timeout) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Returns `true` if the viewport point `(x, y)` hits a node other than
/// `target_node_id` (or its descendants), checked via `DOM.getNodeForLocation`.
pub fn is_point_occluded(
    cdp: &CdpConnection,
    sid: &str,
    target_node_id: i64,
    x: f64,
    y: f64,
    timeout: Duration,
) -> Result<bool> {
    let resp = cdp.send(
        Some(sid),
        "DOM.getNodeForLocation",
        json!({
            "x": x.round() as i64,
            "y": y.round() as i64,
            "includeUserAgentShadowDOM": false,
            "ignorePointerEventsNone": false,
        }),
        timeout,
    )?;
    let mut hit_node_id = resp.get("nodeId").and_then(Value::as_i64).unwrap_or(0);
    if hit_node_id == 0 {
        if let Some(backend_id) = resp.get("backendNodeId").and_then(Value::as_i64) {
            if let Ok(pushed) = cdp.send(
                Some(sid),
                "DOM.pushNodesByBackendIdsToFrontend",
                json!({ "backendNodeIds": [backend_id] }),
                timeout,
            ) {
                hit_node_id = pushed
                    .get("nodeIds")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.first())
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
            }
        }
    }
    if hit_node_id == 0 {
        return Ok(true);
    }
    if hit_node_id == target_node_id {
        return Ok(false);
    }
    let ancestors = collect_ancestor_ids(cdp, sid, hit_node_id, timeout);
    Ok(!ancestors.contains(&target_node_id))
}

fn ax_value_string(field: Option<&Value>) -> Option<String> {
    let val = field?.get("value")?;
    if let Some(s) = val.as_str() {
        Some(s.to_string())
    } else if val.is_boolean() || val.is_number() {
        Some(val.to_string())
    } else {
        None
    }
}

fn format_ax_node(
    node_id: &str,
    by_id: &HashMap<&str, &Value>,
    visited: &mut HashSet<String>,
    depth: usize,
    out: &mut Vec<String>,
) {
    if !visited.insert(node_id.to_string()) {
        return;
    }
    let Some(node) = by_id.get(node_id).copied() else {
        return;
    };
    let ignored = node.get("ignored").and_then(Value::as_bool).unwrap_or(false);
    let role = ax_value_string(node.get("role")).unwrap_or_else(|| "unknown".to_string());
    let next_depth = if ignored || role == "none" {
        depth
    } else {
        let indent = "  ".repeat(depth);
        let mut line = format!("{indent}- {role}");
        if let Some(name) = ax_value_string(node.get("name")).filter(|s| !s.is_empty()) {
            let escaped = serde_json::to_string(&name).unwrap_or_else(|_| format!("\"{name}\""));
            line.push(' ');
            line.push_str(&escaped);
        }
        let mut prop_tags = BTreeMap::new();
        if let Some(props) = node.get("properties").and_then(Value::as_array) {
            for p in props {
                let pname = p.get("name").and_then(Value::as_str).unwrap_or("");
                if pname.is_empty() {
                    continue;
                }
                if let Some(pval) = p.get("value").and_then(|v| v.get("value")) {
                    match pval {
                        Value::Bool(true) => {
                            prop_tags.insert(pname.to_string(), pname.to_string());
                        }
                        Value::Bool(false) => {}
                        Value::String(s) if !s.is_empty() && s != "false" => {
                            prop_tags.insert(pname.to_string(), format!("{pname}={s}"));
                        }
                        Value::Number(n) => {
                            prop_tags.insert(pname.to_string(), format!("{pname}={n}"));
                        }
                        _ => {}
                    }
                }
            }
        }
        for tag in prop_tags.into_values() {
            line.push_str(&format!(" [{tag}]"));
        }
        if let Some(val) = ax_value_string(node.get("value")).filter(|s| !s.is_empty()) {
            let escaped = serde_json::to_string(&val).unwrap_or_else(|_| format!("\"{val}\""));
            line.push_str(": ");
            line.push_str(&escaped);
        }
        out.push(line);
        depth + 1
    };

    if let Some(child_ids) = node.get("childIds").and_then(Value::as_array) {
        for cid in child_ids.iter().filter_map(Value::as_str) {
            format_ax_node(cid, by_id, visited, next_depth, out);
        }
    }
}

/// Format raw CDP `Accessibility.getFullAXTree` nodes into a deterministic YAML-like snapshot.
pub fn format_ax_tree_snapshot(nodes: &[Value]) -> String {
    let mut by_id: HashMap<&str, &Value> = HashMap::new();
    let mut referenced_as_child: HashSet<&str> = HashSet::new();
    let mut order: Vec<&str> = Vec::new();

    for node in nodes {
        let Some(id) = node.get("nodeId").and_then(Value::as_str) else {
            continue;
        };
        if by_id.insert(id, node).is_none() {
            order.push(id);
        }
        if let Some(child_ids) = node.get("childIds").and_then(Value::as_array) {
            for cid in child_ids.iter().filter_map(Value::as_str) {
                referenced_as_child.insert(cid);
            }
        }
    }

    let mut roots: Vec<&str> = order
        .iter()
        .copied()
        .filter(|id| !referenced_as_child.contains(id))
        .collect();
    if roots.is_empty() && !order.is_empty() {
        roots.push(order[0]);
    }

    let mut visited = HashSet::new();
    let mut lines = Vec::new();
    for root_id in roots {
        format_ax_node(root_id, &by_id, &mut visited, 0, &mut lines);
    }
    lines.join("\n")
}

/// Capture a deterministic YAML-like accessibility snapshot via `Accessibility.getFullAXTree`.
pub fn aria_snapshot(
    cdp: &CdpConnection,
    sid: &str,
    timeout: Duration,
) -> Result<String> {
    let resp = cdp.send(
        Some(sid),
        "Accessibility.getFullAXTree",
        json!({}),
        timeout,
    )?;
    let nodes = resp
        .get("nodes")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    Ok(format_ax_tree_snapshot(nodes))
}

/// Compute a deterministic line-based diff between two ARIA snapshots.
/// Returns an empty string if both snapshots are identical.
pub fn diff_aria_snapshots(before: &str, after: &str) -> String {
    if before == after {
        return String::new();
    }
    let a: Vec<&str> = if before.is_empty() {
        Vec::new()
    } else {
        before.lines().collect()
    };
    let b: Vec<&str> = if after.is_empty() {
        Vec::new()
    } else {
        after.lines().collect()
    };

    // Trim common prefix and suffix to keep the LCS table compact.
    let mut prefix = 0;
    while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < (a.len() - prefix)
        && suffix < (b.len() - prefix)
        && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let mid_a = &a[prefix..a.len() - suffix];
    let mid_b = &b[prefix..b.len() - suffix];
    let mut out = Vec::new();

    for line in &a[..prefix] {
        out.push(format!("  {line}"));
    }

    let m = mid_a.len();
    let n = mid_b.len();
    if m.saturating_mul(n) <= 250_000 {
        let cols = n + 1;
        let mut dp = vec![0u32; (m + 1) * cols];
        for i in (0..m).rev() {
            for j in (0..n).rev() {
                dp[i * cols + j] = if mid_a[i] == mid_b[j] {
                    dp[(i + 1) * cols + (j + 1)] + 1
                } else {
                    dp[(i + 1) * cols + j].max(dp[i * cols + (j + 1)])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < m && j < n {
            if mid_a[i] == mid_b[j] {
                out.push(format!("  {}", mid_a[i]));
                i += 1;
                j += 1;
            } else if dp[(i + 1) * cols + j] >= dp[i * cols + (j + 1)] {
                out.push(format!("- {}", mid_a[i]));
                i += 1;
            } else {
                out.push(format!("+ {}", mid_b[j]));
                j += 1;
            }
        }
        while i < m {
            out.push(format!("- {}", mid_a[i]));
            i += 1;
        }
        while j < n {
            out.push(format!("+ {}", mid_b[j]));
            j += 1;
        }
    } else {
        for line in mid_a {
            out.push(format!("- {line}"));
        }
        for line in mid_b {
            out.push(format!("+ {line}"));
        }
    }

    for line in &a[a.len() - suffix..] {
        out.push(format!("  {line}"));
    }

    out.join("\n")
}

/// Read live checked state from Chromium's Accessibility tree (falls back to `checked` attribute).
pub fn is_node_checked(
    cdp: &CdpConnection,
    sid: &str,
    node_id: i64,
    timeout: Duration,
) -> Result<bool> {
    if let Ok(resp) = cdp.send(
        Some(sid),
        "Accessibility.getPartialAXTree",
        json!({ "nodeId": node_id, "fetchRelatives": false }),
        timeout,
    ) {
        if let Some(nodes) = resp.get("nodes").and_then(Value::as_array) {
            if let Some(first) = nodes.first() {
                if let Some(props) = first.get("properties").and_then(Value::as_array) {
                    for p in props {
                        if p.get("name").and_then(Value::as_str) == Some("checked") {
                            let v = p.get("value").and_then(|o| o.get("value"));
                            if let Some(s) = v.and_then(Value::as_str) {
                                return Ok(s == "true");
                            }
                            if let Some(b) = v.and_then(Value::as_bool) {
                                return Ok(b);
                            }
                        }
                    }
                }
            }
        }
    }
    let attrs = get_attributes(cdp, sid, node_id, timeout)?;
    Ok(attrs.contains_key("checked"))
}

pub fn scroll_into_view(cdp: &CdpConnection, sid: &str, node_id: i64, timeout: Duration) {
    let _ = cdp.send(
        Some(sid),
        "DOM.scrollIntoViewIfNeeded",
        json!({ "nodeId": node_id }),
        timeout,
    );
}

pub fn focus_node(cdp: &CdpConnection, sid: &str, node_id: i64, timeout: Duration) -> Result<()> {
    cdp.send(Some(sid), "DOM.focus", json!({ "nodeId": node_id }), timeout)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_html_decodes_entities_and_tags() {
        assert_eq!(strip_html_to_text("<span>Hello &amp; <b>world</b></span>"), "Hello & world");
        assert_eq!(strip_html_to_text("<div>  a &lt; b &gt; c  </div>"), "a < b > c");
    }

    #[test]
    fn strip_html_skips_scripts_styles_noscript_comments_and_quoted_angles() {
        let html = r#"
            <div title="a > b < c" data-x='1 > 2'>Start</div>
            <!-- hidden <tag> comment -->
            <script type="text/javascript">if (1 < 2) { alert("no"); }</script>
            <STYLE>.x { color: red; }</STYLE>
            <noscript>Enable JS</noscript>
            <p>&quot;Hi&quot; &apos;ok&apos;&nbsp;&#65;&#x42;&amp;lt;</p>
        "#;
        let text = strip_html_to_text(html);
        assert!(text.contains("Start"));
        assert!(
            text.contains("\"Hi\" 'ok' AB&lt;"),
            "actual stripped text: {text:?}"
        );
        assert!(!text.contains("alert"));
        assert!(!text.contains("color: red"));
        assert!(!text.contains("Enable JS"));
        assert!(!text.contains("hidden"));
        assert!(!text.contains("b < c"));
    }

    #[test]
    fn text_queries_pierce_shadow_roots_and_iframes() {
        let doc = json!({
            "nodeId": 1,
            "nodeType": 9,
            "children": [{
                "nodeId": 2,
                "nodeType": 1,
                "nodeName": "HTML",
                "children": [{
                    "nodeId": 3,
                    "nodeType": 1,
                    "nodeName": "BODY",
                    "children": [
                        {
                            "nodeId": 10,
                            "nodeType": 1,
                            "nodeName": "CUSTOM-EL",
                            "shadowRoots": [{
                                "nodeId": 11,
                                "nodeType": 11,
                                "children": [{
                                    "nodeId": 12,
                                    "nodeType": 1,
                                    "nodeName": "BUTTON",
                                    "children": [{
                                        "nodeId": 13,
                                        "nodeType": 3,
                                        "nodeValue": "Shadow Action"
                                    }]
                                }]
                            }]
                        },
                        {
                            "nodeId": 20,
                            "nodeType": 1,
                            "nodeName": "IFRAME",
                            "contentDocument": {
                                "nodeId": 21,
                                "nodeType": 9,
                                "children": [{
                                    "nodeId": 22,
                                    "nodeType": 1,
                                    "nodeName": "SPAN",
                                    "children": [{
                                        "nodeId": 23,
                                        "nodeType": 3,
                                        "nodeValue": "Frame Label"
                                    }]
                                }]
                            }
                        }
                    ]
                }]
            }]
        });

        let mut all_text = String::new();
        extract_node_text_recursive(&doc, &mut all_text);
        assert!(all_text.contains("Shadow Action"));
        assert!(all_text.contains("Frame Label"));

        let mut shadow_matches = Vec::new();
        assert!(find_deepest_text_matches(&doc, "Shadow Action", true, &mut shadow_matches));
        assert_eq!(shadow_matches, vec![12]);

        let mut frame_matches = Vec::new();
        assert!(find_deepest_text_matches(&doc, "Frame Label", false, &mut frame_matches));
        assert_eq!(frame_matches, vec![22]);

        let mut chain = Vec::new();
        assert!(find_ancestor_chain(&doc, 12, &mut chain));
        assert_eq!(chain, vec![2, 3, 10]);
    }

    #[test]
    fn visibility_helpers_detect_hidden_styles_and_attrs() {
        assert!(styles_indicate_hidden(&[json!({"name": "display", "value": "none"})]));
        assert!(styles_indicate_hidden(&[json!({"name": "visibility", "value": "hidden"})]));
        assert!(styles_indicate_hidden(&[json!({"name": "opacity", "value": "0"})]));
        assert!(styles_indicate_hidden(&[json!({"name": "pointer-events", "value": "none"})]));
        assert!(!styles_indicate_hidden(&[
            json!({"name": "display", "value": "block"}),
            json!({"name": "opacity", "value": "0.5"})
        ]));

        let mut attrs = BTreeMap::new();
        assert!(!attrs_indicate_hidden(&attrs));
        attrs.insert("aria-hidden".into(), "true".into());
        assert!(attrs_indicate_hidden(&attrs));
        attrs.clear();
        attrs.insert("inert".into(), "".into());
        assert!(attrs_indicate_hidden(&attrs));
        attrs.clear();
        attrs.insert("disabled".into(), "".into());
        assert!(attrs_indicate_hidden(&attrs));
    }

    #[test]
    fn format_and_diff_ax_tree_snapshot_are_deterministic() {
        let before_nodes = vec![
            json!({
                "nodeId": "1",
                "role": { "value": "RootWebArea" },
                "name": { "value": "Demo" },
                "childIds": ["2", "3"]
            }),
            json!({
                "nodeId": "2",
                "ignored": true,
                "role": { "value": "none" },
                "childIds": ["4"]
            }),
            json!({
                "nodeId": "4",
                "role": { "value": "button" },
                "name": { "value": "Save" },
                "properties": [
                    { "name": "disabled", "value": { "value": true } }
                ]
            }),
            json!({
                "nodeId": "3",
                "role": { "value": "textbox" },
                "name": { "value": "Name" },
                "value": { "value": "Ada" }
            }),
        ];
        let before = format_ax_tree_snapshot(&before_nodes);
        assert_eq!(
            before,
            "- RootWebArea \"Demo\"\n  - button \"Save\" [disabled]\n  - textbox \"Name\": \"Ada\""
        );

        let after_nodes = vec![
            json!({
                "nodeId": "1",
                "role": { "value": "RootWebArea" },
                "name": { "value": "Demo" },
                "childIds": ["4", "3"]
            }),
            json!({
                "nodeId": "4",
                "role": { "value": "button" },
                "name": { "value": "Save" },
                "properties": []
            }),
            json!({
                "nodeId": "3",
                "role": { "value": "textbox" },
                "name": { "value": "Name" },
                "value": { "value": "Grace" }
            }),
        ];
        let after = format_ax_tree_snapshot(&after_nodes);
        assert_eq!(diff_aria_snapshots(&before, &before), "");
        let diff = diff_aria_snapshots(&before, &after);
        assert!(diff.contains("-   - button \"Save\" [disabled]"));
        assert!(diff.contains("+   - button \"Save\""));
        assert!(diff.contains("-   - textbox \"Name\": \"Ada\""));
        assert!(diff.contains("+   - textbox \"Name\": \"Grace\""));
    }
}
