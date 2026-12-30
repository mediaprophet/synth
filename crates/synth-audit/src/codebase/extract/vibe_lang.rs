// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Lightweight symbol extractors for VibeScript (`.vibe` via `vibe::load_program` AST),
//! RDF/N3/ShEx/SHACL (`.ttl`, `.n3`, `.shex`), YAML-LD (`.yaml`, `.yml`),
//! TypeScript/JavaScript (`.ts`, `.tsx`, `.js`, `.mjs`), and GLSL (`.glsl`, `.vert`, `.frag`).

use serde::{Deserialize, Serialize};
use vibe::{Arg, ArmBody, Block, Expr, ExprKind, Item, Literal, Stmt};

/// Unified extracted symbol record across non-tree-sitter DSL/asset languages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedSymbol {
    pub kind: String,
    pub name: String,
    pub line: usize,
    pub detail: String,
}

fn byte_offset_to_line(src: &str, byte_offset: usize) -> usize {
    let clamped = byte_offset.min(src.len());
    src[..clamped].bytes().filter(|&b| b == b'\n').count() + 1
}

fn clean_module_name(debug_name: &str) -> String {
    if let Some(inner) = debug_name
        .strip_prefix("Ident(\"")
        .or_else(|| debug_name.strip_prefix("Iri(\""))
        .and_then(|s| s.strip_suffix("\")"))
    {
        return inner.to_string();
    }
    debug_name.to_string()
}

/// Extract modules, `requires` capabilities, functions, hooks, laws, cells, and
/// `capability.invoke(...)` calls from a VibeScript program using `vibe::load_program`.
pub fn extract_vibe(source: &str) -> Vec<ExtractedSymbol> {
    let program = match vibe::load_program(source) {
        Ok(p) => p,
        Err(e) => {
            return vec![ExtractedSymbol {
                kind: "parse_error".to_string(),
                name: "parse_error".to_string(),
                line: byte_offset_to_line(source, e.span.start as usize),
                detail: format!("{e:?}"),
            }];
        }
    };
    let mut out = Vec::new();

    if let Some(m) = &program.module {
        out.push(ExtractedSymbol {
            kind: "module".to_string(),
            name: clean_module_name(&format!("{:?}", m.name)),
            line: byte_offset_to_line(source, m.span.start as usize),
            detail: "module declaration".to_string(),
        });
    }

    for cap in &program.requires {
        out.push(ExtractedSymbol {
            kind: "requires".to_string(),
            name: cap.id.clone(),
            line: byte_offset_to_line(source, cap.span.start as usize),
            detail: format!("requires ({} args)", cap.args.len()),
        });
    }

    for item in &program.items {
        match item {
            Item::Function(f) => {
                out.push(ExtractedSymbol {
                    kind: "function".to_string(),
                    name: f.name.clone(),
                    line: byte_offset_to_line(source, f.span.start as usize),
                    detail: format!("arity={}", f.params.len()),
                });
                walk_block(&f.body, source, &mut out);
            }
            Item::Hook(h) => {
                out.push(ExtractedSymbol {
                    kind: "hook".to_string(),
                    name: h.path.join(":"),
                    line: byte_offset_to_line(source, h.span.start as usize),
                    detail: format!("arity={}", h.params.len()),
                });
                walk_block(&h.body, source, &mut out);
            }
            Item::Const(c) => {
                out.push(ExtractedSymbol {
                    kind: "const".to_string(),
                    name: c.name.clone(),
                    line: byte_offset_to_line(source, c.span.start as usize),
                    detail: "const declaration".to_string(),
                });
                walk_expr(&c.value, source, &mut out);
            }
            Item::Cell(c) => {
                out.push(ExtractedSymbol {
                    kind: "cell".to_string(),
                    name: c.name.clone(),
                    line: byte_offset_to_line(source, c.span.start as usize),
                    detail: format!("arity={}", c.params.len()),
                });
                walk_expr(&c.expr, source, &mut out);
                if let Some(w) = &c.when {
                    walk_expr(w, source, &mut out);
                }
            }
            Item::Law(l) => {
                out.push(ExtractedSymbol {
                    kind: "law".to_string(),
                    name: l.name.clone(),
                    line: byte_offset_to_line(source, l.span.start as usize),
                    detail: "law declaration".to_string(),
                });
                walk_expr(&l.condition, source, &mut out);
                walk_expr(&l.consequence, source, &mut out);
            }
            Item::Present(p) => {
                out.push(ExtractedSymbol {
                    kind: "present".to_string(),
                    name: p.name.clone(),
                    line: byte_offset_to_line(source, p.span.start as usize),
                    detail: format!("props={}", p.properties.len()),
                });
                for prop in &p.properties {
                    walk_expr(&prop.value, source, &mut out);
                }
            }
            Item::Bind(b) => {
                walk_expr(&b.left, source, &mut out);
                walk_expr(&b.right, source, &mut out);
            }
            Item::Enum(e) => {
                out.push(ExtractedSymbol {
                    kind: "enum".to_string(),
                    name: e.name.clone(),
                    line: byte_offset_to_line(source, e.span.start as usize),
                    detail: format!("variants={}", e.variants.len()),
                });
            }
            Item::Field(f) => {
                out.push(ExtractedSymbol {
                    kind: "field".to_string(),
                    name: f.name.clone(),
                    line: byte_offset_to_line(source, f.span.start as usize),
                    detail: "field declaration".to_string(),
                });
            }
            Item::Material(m) => {
                out.push(ExtractedSymbol {
                    kind: "material".to_string(),
                    name: m.name.clone(),
                    line: byte_offset_to_line(source, m.span.start as usize),
                    detail: format!("props={}", m.properties.len()),
                });
                for prop in &m.properties {
                    walk_expr(&prop.value, source, &mut out);
                }
            }
            Item::Direction(d) => {
                for prop in &d.properties {
                    walk_expr(&prop.value, source, &mut out);
                }
            }
            Item::Cohort(c) => {
                for prop in &c.properties {
                    walk_expr(&prop.value, source, &mut out);
                }
            }
            Item::WindField(w) => {
                for prop in &w.properties {
                    walk_expr(&prop.value, source, &mut out);
                }
            }
            Item::Statement(stmt) => walk_stmt(stmt, source, &mut out),
        }
    }

    out
}

fn walk_block(block: &Block, source: &str, out: &mut Vec<ExtractedSymbol>) {
    for stmt in &block.stmts {
        walk_stmt(stmt, source, out);
    }
}

fn walk_stmt(stmt: &Stmt, source: &str, out: &mut Vec<ExtractedSymbol>) {
    match stmt {
        Stmt::Let { value, .. } => {
            if let Some(e) = value {
                walk_expr(e, source, out);
            }
        }
        Stmt::LetPat { value, .. } => walk_expr(value, source, out),
        Stmt::Assign { target, value, .. } => {
            walk_expr(target, source, out);
            walk_expr(value, source, out);
        }
        Stmt::If {
            cond,
            then_block,
            else_block,
            ..
        } => {
            walk_expr(cond, source, out);
            walk_block(then_block, source, out);
            if let Some(eb) = else_block {
                walk_stmt(eb, source, out);
            }
        }
        Stmt::For { iter, body, .. } => {
            walk_expr(iter, source, out);
            walk_block(body, source, out);
        }
        Stmt::While { cond, body, .. } => {
            walk_expr(cond, source, out);
            walk_block(body, source, out);
        }
        Stmt::Match { scrutinee, arms, .. } => {
            walk_expr(scrutinee, source, out);
            for arm in arms {
                match &arm.body {
                    ArmBody::Block(b) => walk_block(b, source, out),
                    ArmBody::Expr(e) => walk_expr(e, source, out),
                }
            }
        }
        Stmt::Return { value, .. } | Stmt::Yield { value, .. } => {
            if let Some(e) = value {
                walk_expr(e, source, out);
            }
        }
        Stmt::Transaction { args, body, .. } => {
            for a in args {
                walk_expr(&a.value, source, out);
            }
            walk_block(body, source, out);
        }
        Stmt::Effect { expr, .. } | Stmt::Expr { expr, .. } => walk_expr(expr, source, out),
        Stmt::Block(b) => walk_block(b, source, out),
    }
}

fn walk_expr(expr: &Expr, source: &str, out: &mut Vec<ExtractedSymbol>) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Member { recv, name } = &callee.kind {
                if matches!(&recv.kind, ExprKind::Ident(id) if id == "capability")
                    && name == "invoke"
                {
                    if let Some(Arg::Pos(first)) = args.first() {
                        if let ExprKind::Literal(Literal::String(cap_id)) = &first.kind {
                            out.push(ExtractedSymbol {
                                kind: "capability_invoke".to_string(),
                                name: cap_id.clone(),
                                line: byte_offset_to_line(source, expr.span.start as usize),
                                detail: format!("args={}", args.len()),
                            });
                        }
                    }
                }
            }
            walk_expr(callee, source, out);
            for arg in args {
                match arg {
                    Arg::Pos(e) => walk_expr(e, source, out),
                    Arg::Named(na) => walk_expr(&na.value, source, out),
                }
            }
        }
        ExprKind::Binary { left, right, .. } | ExprKind::Pipe { left, right } => {
            walk_expr(left, source, out);
            walk_expr(right, source, out);
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Await(inner)
        | ExprKind::Try(inner) => walk_expr(inner, source, out),
        ExprKind::Member { recv, .. } => walk_expr(recv, source, out),
        ExprKind::Index { recv, index } => {
            walk_expr(recv, source, out);
            walk_expr(index, source, out);
        }
        ExprKind::List(items) | ExprKind::Interpolate(items) => {
            for item in items {
                walk_expr(item, source, out);
            }
        }
        ExprKind::Record(fields) => {
            for f in fields {
                walk_expr(&f.value, source, out);
            }
        }
        ExprKind::Triple {
            subject,
            predicate,
            object,
        } => {
            walk_expr(subject, source, out);
            walk_expr(predicate, source, out);
            walk_expr(object, source, out);
        }
        ExprKind::Reified {
            subject,
            predicate,
            object,
            reifier,
        } => {
            walk_expr(subject, source, out);
            walk_expr(predicate, source, out);
            walk_expr(object, source, out);
            walk_expr(reifier, source, out);
        }
        ExprKind::ModalLogic { args, body, .. } => {
            for a in args {
                walk_expr(a, source, out);
            }
            if let Some(b) = body {
                walk_expr(b, source, out);
            }
        }
        ExprKind::Lambda { body, .. } => walk_expr(body, source, out),
        ExprKind::Tween {
            from,
            to,
            over,
            spring,
            ..
        } => {
            walk_expr(from, source, out);
            walk_expr(to, source, out);
            walk_expr(over, source, out);
            if let Some(props) = spring {
                for p in props {
                    walk_expr(&p.value, source, out);
                }
            }
        }
        ExprKind::IfElse {
            cond,
            then_value,
            else_value,
        } => {
            walk_expr(cond, source, out);
            walk_expr(then_value, source, out);
            walk_expr(else_value, source, out);
        }
        ExprKind::Literal(_)
        | ExprKind::Ident(_)
        | ExprKind::QueryVar(_)
        | ExprKind::Iri(_)
        | ExprKind::Prefixed(_, _)
        | ExprKind::Blank(_)
        | ExprKind::GraphQuery { .. } => {}
    }
}

/// Extract prefixes, ShEx `<Shape>` definitions, named SHACL shapes, and N3 rules.
pub fn extract_rdf_n3_shex(source: &str) -> Vec<ExtractedSymbol> {
    let mut out = Vec::new();
    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // @prefix or PREFIX
        if let Some(rest) = line
            .strip_prefix("@prefix ")
            .or_else(|| line.strip_prefix("PREFIX "))
            .or_else(|| line.strip_prefix("prefix "))
        {
            if let Some((pfx, iri_part)) = rest.split_once(':') {
                let pfx = pfx.trim();
                let iri = iri_part.trim().trim_end_matches('.').trim();
                out.push(ExtractedSymbol {
                    kind: "prefix".to_string(),
                    name: pfx.to_string(),
                    line: line_no,
                    detail: iri.to_string(),
                });
            }
            continue;
        }
        // Named SHACL shapes: `foo:BarShape a sh:NodeShape` / `sh:PropertyShape`
        if (line.contains("sh:NodeShape") || line.contains("sh:PropertyShape"))
            && !line.starts_with("sh:")
        {
            if let Some(subj) = line.split_whitespace().next() {
                let shape_kind = if line.contains("sh:NodeShape") {
                    "shacl_node_shape"
                } else {
                    "shacl_property_shape"
                };
                out.push(ExtractedSymbol {
                    kind: shape_kind.to_string(),
                    name: subj.to_string(),
                    line: line_no,
                    detail: line.to_string(),
                });
                continue;
            }
        }
        // ShEx shapes: `<ShapeName> { ... }` or `<ShapeName> CLOSED { ... }`
        if line.starts_with('<') {
            if let Some(end) = line.find('>') {
                let after = line[end + 1..].trim();
                if after.starts_with('{') || after.starts_with("CLOSED") || after.starts_with("EXTRA") {
                    let name = line[1..end].to_string();
                    out.push(ExtractedSymbol {
                        kind: "shex_shape".to_string(),
                        name,
                        line: line_no,
                        detail: after.to_string(),
                    });
                    continue;
                }
            }
        }
        // N3 rule implication `=>`
        if line == "=>" || line.starts_with("=>") {
            out.push(ExtractedSymbol {
                kind: "n3_rule".to_string(),
                name: format!("rule_L{line_no}"),
                line: line_no,
                detail: "N3 implication (=>)".to_string(),
            });
        }
    }
    out
}

/// Extract top-level keys, `@id`, `@type`, `multiscale_layers`, and `schema` from YAML-LD.
pub fn extract_yaml_ld(source: &str) -> Vec<ExtractedSymbol> {
    let mut out = Vec::new();
    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("---")
            || trimmed.starts_with("%YAML")
        {
            continue;
        }
        let is_top_level = !raw_line.starts_with(' ') && !raw_line.starts_with('\t');
        if let Some((raw_key, raw_val)) = trimmed.split_once(':') {
            let key = raw_key.trim().trim_matches(|c| c == '"' || c == '\'');
            if key.is_empty() || key.starts_with('-') {
                continue;
            }
            let val = raw_val.trim().trim_matches(|c| c == '"' || c == '\'');
            match key {
                "@id" | "@type" | "schema" | "multiscale_layers" => {
                    out.push(ExtractedSymbol {
                        kind: key.trim_start_matches('@').to_string(),
                        name: if val.is_empty() { key.to_string() } else { val.to_string() },
                        line: line_no,
                        detail: format!("{key}: {val}"),
                    });
                }
                _ if is_top_level => {
                    out.push(ExtractedSymbol {
                        kind: "yaml_key".to_string(),
                        name: key.to_string(),
                        line: line_no,
                        detail: val.to_string(),
                    });
                }
                _ => {}
            }
        }
    }
    out
}

fn take_ident(s: &str) -> Option<&str> {
    let mut chars = s.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_' || first == '$') {
        return None;
    }
    let len = s
        .char_indices()
        .take_while(|(i, c)| *i == 0 || c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
        .last()
        .map(|(i, c)| i + c.len_utf8())?;
    Some(&s[..len])
}

/// Extract exported/named `function`, `class`, and arrow-function `const name = (...) =>` declarations.
pub fn extract_ts_js(source: &str) -> Vec<ExtractedSymbol> {
    let mut out = Vec::new();
    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with("/*") || line.starts_with('*') {
            continue;
        }
        let exported = line.starts_with("export ");
        let body = line
            .strip_prefix("export default ")
            .or_else(|| line.strip_prefix("export "))
            .unwrap_or(line);
        let body = body.strip_prefix("async ").unwrap_or(body);

        if let Some(rest) = body.strip_prefix("function ") {
            let rest = rest.trim_start_matches('*').trim_start();
            if let Some(name) = take_ident(rest) {
                out.push(ExtractedSymbol {
                    kind: "function".to_string(),
                    name: name.to_string(),
                    line: line_no,
                    detail: if exported { "export function".to_string() } else { "function".to_string() },
                });
                continue;
            }
        }
        if let Some(rest) = body.strip_prefix("class ") {
            if let Some(name) = take_ident(rest) {
                out.push(ExtractedSymbol {
                    kind: "class".to_string(),
                    name: name.to_string(),
                    line: line_no,
                    detail: if exported { "export class".to_string() } else { "class".to_string() },
                });
                continue;
            }
        }
        if let Some(rest) = body.strip_prefix("const ") {
            if let Some(name) = take_ident(rest) {
                let after_name = rest[name.len()..].trim_start();
                if let Some(rhs) = after_name.strip_prefix('=') {
                    let rhs = rhs.trim_start();
                    if rhs.contains("=>") {
                        out.push(ExtractedSymbol {
                            kind: "arrow_fn".to_string(),
                            name: name.to_string(),
                            line: line_no,
                            detail: if exported { "export const =>".to_string() } else { "const =>".to_string() },
                        });
                    }
                }
            }
        }
    }
    out
}

/// Extract GLSL `uniform`, `varying` (and `in`/`out` qualifiers), and function definitions.
pub fn extract_glsl(source: &str) -> Vec<ExtractedSymbol> {
    let mut out = Vec::new();
    const GLSL_TYPES: &[&str] = &[
        "void", "float", "int", "uint", "bool", "vec2", "vec3", "vec4", "ivec2", "ivec3", "ivec4",
        "uvec2", "uvec3", "uvec4", "bvec2", "bvec3", "bvec4", "mat2", "mat3", "mat4",
    ];
    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with('#') || line.starts_with("/*") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("uniform ") {
            let parts: Vec<&str> = rest.trim_end_matches(';').split_whitespace().collect();
            if parts.len() >= 2 {
                let name = parts[1].split('[').next().unwrap_or(parts[1]);
                out.push(ExtractedSymbol {
                    kind: "uniform".to_string(),
                    name: name.to_string(),
                    line: line_no,
                    detail: parts[0].to_string(),
                });
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("varying ") {
            let parts: Vec<&str> = rest.trim_end_matches(';').split_whitespace().collect();
            if parts.len() >= 2 {
                let name = parts[1].split('[').next().unwrap_or(parts[1]);
                out.push(ExtractedSymbol {
                    kind: "varying".to_string(),
                    name: name.to_string(),
                    line: line_no,
                    detail: parts[0].to_string(),
                });
            }
            continue;
        }
        // Function definition: `<type> <ident>(...)`
        let mut iter = line.split_whitespace();
        if let (Some(ret_ty), Some(rest)) = (iter.next(), iter.next()) {
            if GLSL_TYPES.contains(&ret_ty) {
                if let Some(paren_idx) = rest.find('(') {
                    let fn_name = &rest[..paren_idx];
                    if take_ident(fn_name) == Some(fn_name) {
                        out.push(ExtractedSymbol {
                            kind: "function".to_string(),
                            name: fn_name.to_string(),
                            line: line_no,
                            detail: format!("returns {ret_ty}"),
                        });
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_vibe_finds_module_requires_fn_and_capability_invoke() {
        let src = r#"module demo_suite;
requires [capability("capability.invoke")];

effect fn run_check() {
    let r = capability.invoke("audit.assert.true", { label: "ok", value: true });
    return r;
}
"#;
        let syms = extract_vibe(src);
        assert!(
            syms.iter().any(|s| s.kind == "module" && s.name == "demo_suite"),
            "actual syms: {syms:#?}"
        );
        assert!(syms.iter().any(|s| s.kind == "requires" && s.name == "capability.invoke"));
        assert!(syms.iter().any(|s| s.kind == "function" && s.name == "run_check"));
        assert!(syms.iter().any(|s| s.kind == "capability_invoke" && s.name == "audit.assert.true"));
    }

    #[test]
    fn extract_rdf_n3_shex_finds_prefixes_shapes_and_rules() {
        let src = r#"@prefix spec: <https://audit.dev/spec#> .
@prefix sh: <http://www.w3.org/ns/shacl#> .

spec:NodeShape a sh:NodeShape ;
    sh:targetClass spec:Node .

<LoadedHmcPayload> {
    audit:crc32cValid xsd:boolean ;
}

{
    ?x a spec:Node .
}
=>
{
    ?x audit:checked true .
} .
"#;
        let syms = extract_rdf_n3_shex(src);
        assert!(syms.iter().any(|s| s.kind == "prefix" && s.name == "spec"));
        assert!(syms.iter().any(|s| s.kind == "shacl_node_shape" && s.name == "spec:NodeShape"));
        assert!(syms.iter().any(|s| s.kind == "shex_shape" && s.name == "LoadedHmcPayload"));
        assert!(syms.iter().any(|s| s.kind == "n3_rule"));
    }

    #[test]
    fn extract_yaml_ld_finds_context_fields() {
        let src = r#"%YAML 1.2
---
"@id": urn:synth:asset:cotter
"@type": HmcPackage
schema: yaml-ld-q42/v2
multiscale_layers:
  - L0Continuum
title: Cotter Bend
"#;
        let syms = extract_yaml_ld(src);
        assert!(syms.iter().any(|s| s.kind == "id" && s.name == "urn:synth:asset:cotter"));
        assert!(syms.iter().any(|s| s.kind == "type" && s.name == "HmcPackage"));
        assert!(syms.iter().any(|s| s.kind == "schema" && s.name == "yaml-ld-q42/v2"));
        assert!(syms.iter().any(|s| s.kind == "multiscale_layers"));
        assert!(syms.iter().any(|s| s.kind == "yaml_key" && s.name == "title"));
    }

    #[test]
    fn extract_ts_js_finds_functions_classes_and_arrows() {
        let src = r#"export async function fetchTile(url: string) { return url; }
function helper(a: number) { return a; }
export class WorldViewer {}
export const renderFrame = (dt: number) => dt * 2;
"#;
        let syms = extract_ts_js(src);
        assert!(syms.iter().any(|s| s.kind == "function" && s.name == "fetchTile"));
        assert!(syms.iter().any(|s| s.kind == "function" && s.name == "helper"));
        assert!(syms.iter().any(|s| s.kind == "class" && s.name == "WorldViewer"));
        assert!(syms.iter().any(|s| s.kind == "arrow_fn" && s.name == "renderFrame"));
    }

    #[test]
    fn extract_glsl_finds_uniforms_varyings_and_functions() {
        let src = r#"uniform mat4 uViewProj;
varying vec3 vNormal;

float sdfSphere(vec3 p, float r) {
    return length(p) - r;
}

void main() {
    gl_Position = vec4(vNormal, 1.0);
}
"#;
        let syms = extract_glsl(src);
        assert!(syms.iter().any(|s| s.kind == "uniform" && s.name == "uViewProj"));
        assert!(syms.iter().any(|s| s.kind == "varying" && s.name == "vNormal"));
        assert!(syms.iter().any(|s| s.kind == "function" && s.name == "sdfSphere"));
        assert!(syms.iter().any(|s| s.kind == "function" && s.name == "main"));
    }
}
