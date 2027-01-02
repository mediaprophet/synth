//! Application adapter. Production algorithms, ontological contracts, and operation
//! descriptors live in Hypermedia.
pub mod actuation;

pub use asset_production_vibe::{ontology, AssetWorkspace, OPERATIONS};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// Resolves any canonical categorical morphism ID (`hypermedia.<category>.<morphism>`),
/// historical `hypermedia.*`/`synth.*` alias, or `poiesis`/`eco-intent` actuation capability
/// alias to its canonical ID so saved `.hmc` source cells retain byte-exact replay.
pub fn canonical(id: &str) -> Cow<'_, str> {
    if let Some(canonical_id) = ontology::canonical_morphism_id(id) {
        return Cow::Borrowed(canonical_id);
    }
    if let Some(canonical_id) = actuation::resolve_actuation_alias(id) {
        return Cow::Borrowed(canonical_id);
    }
    Cow::Borrowed(id)
}
pub fn catalogue() -> serde_json::Value {
    let mut value = asset_production_vibe::catalogue();
    value["count"] = serde_json::json!(OPERATIONS.len());
    let mut seen = BTreeSet::new();
    let mut aliases = Vec::new();
    for m in ontology::MORPHISMS {
        for &alias in m.aliases {
            if seen.insert(alias) {
                aliases.push(serde_json::json!({"id": alias, "canonical": m.id}));
            }
        }
        for alias in actuation::aliases_for_canonical(m.id) {
            if seen.insert(alias) {
                aliases.push(serde_json::json!({"id": alias, "canonical": m.id}));
            }
        }
    }
    value["legacy_aliases"] = serde_json::Value::Array(aliases);
    value
}
pub(crate) fn arguments(id: &str) -> &'static str {
    asset_production_vibe::arguments(&canonical(id))
}
pub(crate) fn tool_limits(limits: &super::ProductionLimits) -> asset_production_vibe::ToolLimits {
    asset_production_vibe::ToolLimits {
        resources: limits.resources,
        resource_bytes: limits.resource_bytes,
        total_resource_bytes: limits.total_resource_bytes,
        asset_work_units: limits.asset_work_units,
    }
}
pub(crate) struct AssetHost<'a>(pub asset_production_vibe::AssetHost<'a>);
impl<'a> std::ops::Deref for AssetHost<'a> {
    type Target = asset_production_vibe::AssetHost<'a>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl std::ops::DerefMut for AssetHost<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
