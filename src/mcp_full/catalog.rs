//! Paged MCP views of the admitted morphism catalogue.
use super::*;
use qualia_mcp::authoring::ToolError;
use serde::Deserialize;
use serde_json::{json, Value};

pub(super) const DEFAULT_PAGE: usize = 40;
pub(super) const MAX_PAGE: usize = 2048;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct CatalogArg {
    pub category: Option<String>,
    pub id: Option<String>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
    pub detail: Option<String>,
    pub q: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Detail {
    Ids,
    Summary,
    Full,
}

impl Detail {
    fn parse(raw: Option<&str>) -> Result<Self, ToolError> {
        match raw.unwrap_or("summary") {
            "ids" => Ok(Self::Ids),
            "summary" => Ok(Self::Summary),
            "full" => Ok(Self::Full),
            _ => Err(ToolError::new(
                "invalid_arguments",
                "detail must be ids, summary, or full",
            )),
        }
    }
}

fn page_bounds(
    total: usize,
    offset: Option<u64>,
    limit: Option<u64>,
) -> Result<(usize, usize, Option<usize>, usize), ToolError> {
    let offset = usize::try_from(offset.unwrap_or(0)).unwrap_or(usize::MAX);
    let requested_limit = limit.unwrap_or(DEFAULT_PAGE as u64);
    if requested_limit == 0 || requested_limit > MAX_PAGE as u64 {
        return Err(ToolError::new(
            "invalid_arguments",
            format!("limit must be 1..={MAX_PAGE}"),
        ));
    }
    let limit = requested_limit as usize;
    let start = offset.min(total);
    let end = (start + limit).min(total);
    let next = if end < total { Some(end) } else { None };
    Ok((start, end, next, limit))
}

fn envelope(
    schema: &str,
    total: usize,
    start: usize,
    end: usize,
    next: Option<usize>,
    limit: usize,
    detail: Detail,
    category: Option<&str>,
    items_key: &str,
    items: Value,
) -> Value {
    json!({
        "schema": schema,
        "count": total,
        "returned": end.saturating_sub(start),
        "offset": start,
        "limit": limit,
        "next_offset": next,
        "detail": match detail {
            Detail::Ids => "ids",
            Detail::Summary => "summary",
            Detail::Full => "full",
        },
        "filter_category": category,
        "hint": "Pass q=xpbd (or nla, ik, navmesh, gis, n3) to search. Pass detail=full and a category or id for one morphism contract. Default page is 40 summaries so the RPC stays inside Grok's result budget. synth_find is the agent entry point.",
        items_key: items,
    })
}

fn query_tokens(parsed: &CatalogArg) -> Vec<String> {
    parsed
        .q
        .as_deref()
        .map(crate::agent_index::parse_tokens)
        .unwrap_or_default()
}

fn requested_catalogue_id(parsed: &CatalogArg) -> Option<&str> {
    parsed.id.as_deref().map(|id| {
        crate::production::assets::ontology::canonical_morphism_id(id).map_or(id, |canonical| canonical)
    })
}

pub(super) fn operations(args: Value) -> Result<Value, ToolError> {
    let parsed: CatalogArg = serde_json::from_value(args)
        .map_err(|_| ToolError::new("invalid_arguments", "Invalid operations filter"))?;
    let detail = Detail::parse(parsed.detail.as_deref())?;
    let tokens = query_tokens(&parsed);
    let requested_id = requested_catalogue_id(&parsed);
    let ontology = crate::production::assets::ontology::MORPHISMS;
    let mut morphisms = Vec::new();
    for (index, &(id, _, _)) in crate::production::assets::OPERATIONS.iter().enumerate() {
        let m = ontology
            .get(index)
            .filter(|morphism| morphism.id == id)
            .or_else(|| ontology.iter().find(|morphism| morphism.id == id))
            .ok_or_else(|| {
                ToolError::new("catalogue_drift", format!("Missing ontology descriptor for {id}"))
            })?;
        if parsed
            .category
            .as_deref()
            .is_none_or(|cat| m.category == cat)
            && requested_id.is_none_or(|id| m.id == id)
            && crate::agent_index::morphism_matches(m, &tokens)
        {
            morphisms.push(m);
        }
    }
    let (start, end, next, limit) = page_bounds(morphisms.len(), parsed.offset, parsed.limit)?;
    let page = &morphisms[start..end];
    let items = match detail {
        Detail::Ids => json!(page.iter().map(|m| m.id).collect::<Vec<_>>()),
        Detail::Summary => json!(page
            .iter()
            .map(|m| json!({
                "id": m.id,
                "category": m.category,
                "arguments": m.arguments,
                "summary": m.summary,
            }))
            .collect::<Vec<_>>()),
        Detail::Full => json!(page
            .iter()
            .map(|m| crate::production::assets::ontology::morphism_to_json(m))
            .collect::<Vec<_>>()),
    };
    Ok(envelope(
        "synth.operations/v2",
        morphisms.len(),
        start,
        end,
        next,
        limit,
        detail,
        parsed.category.as_deref(),
        "operations",
        items,
    ))
}

pub(super) fn morphisms(args: Value) -> Result<Value, ToolError> {
    let parsed: CatalogArg = serde_json::from_value(args)
        .map_err(|_| ToolError::new("invalid_arguments", "Invalid category filter"))?;
    let detail = Detail::parse(parsed.detail.as_deref())?;
    let tokens = query_tokens(&parsed);
    let requested_id = requested_catalogue_id(&parsed);
    let morphisms: Vec<_> = crate::production::assets::ontology::MORPHISMS
        .iter()
        .filter(|m| {
            parsed
                .category
                .as_deref()
                .is_none_or(|cat| m.category == cat)
                && requested_id.is_none_or(|id| m.id == id)
                && crate::agent_index::morphism_matches(m, &tokens)
        })
        .collect();
    let (start, end, next, limit) = page_bounds(morphisms.len(), parsed.offset, parsed.limit)?;
    let page = &morphisms[start..end];
    let items = match detail {
        Detail::Ids => json!(page.iter().map(|m| m.id).collect::<Vec<_>>()),
        Detail::Full => json!(page
            .iter()
            .map(|m| crate::production::assets::ontology::morphism_to_json(m))
            .collect::<Vec<_>>()),
        Detail::Summary => json!(page
            .iter()
            .map(|m| json!({
                "id": m.id,
                "category": m.category,
                "domain": m.domain,
                "codomain": m.codomain,
                "arguments": m.arguments,
                "teleology": m.teleology,
            }))
            .collect::<Vec<_>>()),
    };
    Ok(envelope(
        "hypermedia.categorical-morphisms/v2",
        morphisms.len(),
        start,
        end,
        next,
        limit,
        detail,
        parsed.category.as_deref(),
        "morphisms",
        items,
    ))
}

fn cached_morphism_index() -> &'static std::collections::HashMap<
    &'static str,
    &'static crate::production::assets::ontology::AgenticMorphismSpec,
> {
    static INDEX: std::sync::OnceLock<
        std::collections::HashMap<
            &'static str,
            &'static crate::production::assets::ontology::AgenticMorphismSpec,
        >,
    > = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        crate::production::assets::ontology::MORPHISMS
            .iter()
            .map(|m| (m.id, m))
            .collect()
    })
}

fn cached_contracts_catalogue() -> &'static Value {
    static CATALOG: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    CATALOG.get_or_init(contracts::catalogue)
}

pub(super) fn contracts(args: Value) -> Result<Value, ToolError> {
    let parsed: CatalogArg = serde_json::from_value(args)
        .map_err(|_| ToolError::new("invalid_arguments", "Invalid contracts filter"))?;
    let detail = Detail::parse(parsed.detail.as_deref())?;
    let requested_id = requested_catalogue_id(&parsed);
    let tokens = query_tokens(&parsed);
    let full = cached_contracts_catalogue();
    let index = cached_morphism_index();
    let empty: [Value; 0] = [];
    let ops = full["operations"].as_array().map(Vec::as_slice).unwrap_or(&empty);
    let filtered: Vec<&Value> = ops
        .iter()
        .filter(|op| {
            let id = op["id"].as_str().unwrap_or("");
            if requested_id.is_some_and(|want| id != want) {
                return false;
            }
            let Some(m) = index.get(id) else {
                return false;
            };
            parsed.category.as_deref().is_none_or(|cat| m.category == cat)
                && crate::agent_index::morphism_matches(m, &tokens)
        })
        .collect();
    let (start, end, next, limit) = page_bounds(filtered.len(), parsed.offset, parsed.limit)?;
    let page = &filtered[start..end];
    let items = match detail {
        Detail::Ids => json!(page
            .iter()
            .filter_map(|op| op["id"].as_str())
            .collect::<Vec<_>>()),
        Detail::Summary => json!(page
            .iter()
            .map(|op| json!({
                "id": op["id"],
                "execution_host": op["execution_host"],
                "output": op["output"]["type"],
            }))
            .collect::<Vec<_>>()),
        Detail::Full => json!(page),
    };
    let mut body = envelope(
        "synth.operation-contracts/v2",
        filtered.len(),
        start,
        end,
        next,
        limit,
        detail,
        parsed.category.as_deref(),
        "operations",
        items,
    );
    if detail == Detail::Full && parsed.id.is_none() && parsed.offset.unwrap_or(0) == 0 {
        body["output_recipes"] = full["output_recipes"].clone();
        body["production_profiles"] = full["production_profiles"].clone();
        body["fallback"] = full["fallback"].clone();
    }
    Ok(body)
}

pub(super) fn filter_schema() -> Value {
    json!({
        "category": {"type": "string", "maxLength": 64},
        "id": {"type": "string", "maxLength": 128},
        "q": {"type": "string", "maxLength": 128, "description": "Keyword search (xpbd, nla, ik, navmesh, gis, n3). Prefer synth_find."},
        "offset": {"type": "integer", "minimum": 0},
        "limit": {"type": "integer", "minimum": 1, "maximum": MAX_PAGE},
        "detail": {"type": "string", "enum": ["ids", "summary", "full"], "description": "Default summary, 40 rows. Use detail=full with a category, id, or query to keep response sizes bounded."}
    })
}
