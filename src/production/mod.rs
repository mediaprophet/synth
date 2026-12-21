//! Asset-neutral production. Producers own domain validation and generation;
//! this module owns bounded source history, resources and replayable HMCs.
//!
//! Producers are trusted Rust implementations, not a sandbox. They must be
//! deterministic and side-effect free, respect the supplied limits/cancellation,
//! and validate their own formats. Resource `kind` is a label, not certification.
pub mod assets;
mod atlas;
mod files;
pub mod ontological_verify;
mod package;
pub mod qprod_pipeline;
mod source;
pub mod svt_cook;

pub use files::FilesProducer;
pub use ontological_verify::{
    verify_hmc_ontological_index_file, verify_hmc_ontological_index_file_if_present,
    verify_hmc_ontological_index_range, HmcOntologicalIndexReport,
    DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES, MAX_HMC_FULL_READ_BYTES,
};
pub use package::{verify_hmc_bundle_integrity, HmcSvtIntegrityReport};
pub use source::ProductionSession;
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
pub use vibe::Value as AssetValue;

pub use asset_production_vibe::Resource;

#[derive(Clone, Debug)]
pub struct ProductionLimits {
    pub source: vibe::session::SessionLimits,
    pub evaluation: vibe::Budget,
    pub resources: usize,
    pub resource_bytes: usize,
    pub total_resource_bytes: usize,
    pub package_bytes: usize,
    pub asset_work_units: u64,
}
impl Default for ProductionLimits {
    fn default() -> Self {
        // Caller ceilings are optional; admission derives bounded effective limits.
        let mut source = vibe::session::SessionLimits::default();
        source.submission_bytes = usize::MAX;
        source.retained_source_bytes = usize::MAX;
        let mut evaluation = vibe::Budget::default();
        // u64::MAX means an automatic per-revision evaluator allowance.
        evaluation.steps_left = u64::MAX;
        Self {
            source,
            evaluation,
            resources: 512,
            resource_bytes: 16 * 1024 * 1024,
            total_resource_bytes: 64 * 1024 * 1024,
            package_bytes: 80 * 1024 * 1024,
            asset_work_units: 50_000_000,
        }
    }
}

impl ProductionLimits {
    /// Conservative logical reservation for owned syntax trees, their clones,
    /// source history and packaging. The streaming lexer, owned AST nodes,
    /// definition copies and retained strings can amplify dense numeric source;
    /// 128x is a policy estimate, not a measured allocator or RSS hard limit.
    /// Per-revision logical component allowance is resource total + evaluation
    /// workspace; this does not bound overlapping candidates, clones or RSS.
    pub const SOURCE_RESERVATION_PER_BYTE: usize = 128;

    pub fn for_retained_inputs(&self, inputs: &[Resource]) -> Result<Self, String> {
        let used = inputs.iter().try_fold(0usize, |n, r| n.checked_add(r.bytes.len()))
            .ok_or("Retained input byte count overflow")?;
        let workspace = usize::try_from(self.evaluation.workspace_left).map_err(|_| "Evaluation workspace exceeds addressable memory")?;
        let combined = self.total_resource_bytes.checked_add(workspace).ok_or("Combined live budget overflow")?;
        let available = combined.saturating_sub(workspace).saturating_sub(used);
        let work_bytes = usize::try_from(self.asset_work_units / 4).unwrap_or(usize::MAX);
        let capacity = (available / Self::SOURCE_RESERVATION_PER_BYTE)
            .min(work_bytes).min(self.package_bytes / 6).min(u32::MAX as usize);
        let mut result = self.clone();
        result.source.submission_bytes = self.source.submission_bytes.min(capacity);
        result.source.retained_source_bytes = self.source.retained_source_bytes.min(capacity);
        Ok(result)
    }

    /// Derive per-revision host and evaluator allowances from admitted history.
    pub fn for_source_usage(&self, total: usize) -> Result<Self, String> {
        let reserved = total.checked_mul(Self::SOURCE_RESERVATION_PER_BYTE).ok_or("Source reservation overflow")?;
        let mut effective = self.clone();
        effective.total_resource_bytes = effective.total_resource_bytes.checked_sub(reserved).ok_or("Source reservation exceeds asset budget")?;
        let source_work = u64::try_from(total).unwrap_or(u64::MAX).saturating_mul(4);
        effective.asset_work_units = effective.asset_work_units.checked_sub(source_work).ok_or("Source work exceeds asset budget")?;
        if effective.evaluation.steps_left == u64::MAX {
            effective.evaluation.steps_left = vibe::Budget::default().steps_left.max(source_work).min(self.asset_work_units);
        }
        Ok(effective)
    }

    /// Explicit bounded native profiles shared by CLI and MCP admission.
    ///
    /// `production16` / `authoring` is the CAD envelope: 2 GiB aggregate so
    /// boolean/workspace can breathe, with a 128 MiB packed `.10d` ring.
    /// `exhibit` extends the graphics-container envelope to a 512 MiB `.10d`
    /// ring, 4 GiB aggregate, 4,608 MiB package, and 8B work units for lossless
    /// multi-section `.10d` v2 / `.hmc` / Open Master archives.
    /// Those rings are graphics-container exceptions; the 42 MiB Q42 Prolog
    /// Sentinel remains strictly enforced on `.q42` reasoning hot-paths
    /// (`FixedArena` zero-heap evaluation). p64/LLM work is a separate
    /// exceptional profile: mmap of the whole model under the process VRAM
    /// ledger (6 GiB default). `preview` stays the conservative 16/64/80 MiB
    /// leftover. Runtime tessellation cost is `hypermedia.manifold.simplify`
    /// `mode=optimize`, which must not replace or open the source solid.
    pub fn for_quality_profile(profile: &str) -> Result<Self, String> {
        let mut limits = Self::default();
        match profile {
            "preview" => {},
            "production16" | "authoring" => {
                limits.resource_bytes = 128 * 1024 * 1024;
                limits.total_resource_bytes = 2usize * 1024 * 1024 * 1024;
                limits.package_bytes = 2usize * 1024 * 1024 * 1024 + 256 * 1024 * 1024;
                limits.asset_work_units = 2_000_000_000;
            },
            "exhibit" | "Exhibit" => {
                let agg = usize::try_from(4u64 * 1024 * 1024 * 1024)
                    .map_err(|_| "exhibit quality profile requires 64-bit address space")?;
                let pkg = usize::try_from(4u64 * 1024 * 1024 * 1024 + 512 * 1024 * 1024)
                    .map_err(|_| "exhibit quality profile requires 64-bit address space")?;
                limits.resource_bytes = 512 * 1024 * 1024;
                limits.total_resource_bytes = agg;
                limits.package_bytes = pkg;
                limits.asset_work_units = 8_000_000_000;
            },
            _ => return Err("quality profile must be preview, production16, authoring, or exhibit".into()),
        }
        Ok(limits)
    }
}

/// HMC bag read limits derived from production budgets.
pub fn bundle_read_limits(
    limits: &ProductionLimits,
) -> Result<qualia_core_db::bundle::BundleReadLimits, String> {
    package::read_limits(limits)
}

pub struct ProductionContext<'a> {
    pub inputs: &'a [Resource],
    pub limits: &'a ProductionLimits,
    pub cancel: &'a AtomicBool,
    pub(crate) assets: &'a assets::AssetWorkspace,
}
impl ProductionContext<'_> {
    /// Resolve an encoded resource returned by a production capability.
    pub fn generated_resource(&self, handle: &AssetValue) -> Result<&Resource, String> {
        self.assets.encoded(handle)
    }
    pub fn check_cancelled(&self) -> Result<(), String> {
        if self.cancel.load(Ordering::Acquire) {
            Err("Production cancelled".into())
        } else {
            Ok(())
        }
    }
}

/// Register versioned domain producers without changing Synth's source/session/container code.
/// `produce` validates the evaluated `asset` binding and returns native output files.
/// It may be called again during strict reopen; external effects are forbidden.
pub trait AssetProducer: Send + Sync {
    fn id(&self) -> &str;
    /// Change this whenever output semantics change; persisted packages require an exact match.
    fn version(&self) -> &str;
    fn produce(
        &self,
        asset: &AssetValue,
        context: &ProductionContext<'_>,
    ) -> Result<Vec<Resource>, String>;
}

#[derive(Default)]
pub struct ProducerRegistry {
    producers: BTreeMap<String, Arc<dyn AssetProducer>>,
}
impl ProducerRegistry {
    pub fn with_builtins() -> Self {
        let mut registry = Self::default();
        registry
            .register(FilesProducer)
            .expect("built-in producer identity");
        registry
    }
    pub fn register(&mut self, producer: impl AssetProducer + 'static) -> Result<(), String> {
        valid_label(producer.id())?;
        valid_label(producer.version())?;
        if self.producers.contains_key(producer.id()) {
            return Err("Producer already registered".into());
        }
        self.producers
            .insert(producer.id().to_owned(), Arc::new(producer));
        Ok(())
    }
    pub fn profiles(&self) -> impl Iterator<Item = (&str, &str)> {
        self.producers.values().map(|p| (p.id(), p.version()))
    }
    pub fn session(
        &self,
        profile: &str,
        inputs: Vec<Resource>,
        limits: ProductionLimits,
    ) -> Result<ProductionSession, String> {
        let producer = self
            .producers
            .get(profile)
            .ok_or_else(|| format!("Unknown producer: {profile}"))?;
        validate_resources(&inputs, &limits)?;
        let limits = limits.for_retained_inputs(&inputs)?;
        Ok(ProductionSession::new(producer.clone(), inputs, limits))
    }
    /// Verify container digests, exact producer version and source replay before returning a session.
    pub fn reopen(
        &self,
        bytes: &[u8],
        limits: ProductionLimits,
        cancel: &AtomicBool,
    ) -> Result<ProductionSession, String> {
        package::reopen(self, bytes, limits, cancel)
    }
}

/// Immutable admitted revision. Construction is private so callers cannot bypass production validation.
pub struct Candidate {
    pub(crate) bundle: Vec<u8>,
    pub(crate) outputs: Vec<Resource>,
    pub(crate) revision: u64,
}
impl Candidate {
    pub fn bundle(&self) -> &[u8] {
        &self.bundle
    }
    pub fn outputs(&self) -> &[Resource] {
        &self.outputs
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn sha256(&self) -> String {
        digest(&self.bundle)
    }
}
fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}
fn valid_label(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err(
            "Labels require 1..64 ASCII letters, digits, hyphens, underscores or dots".into(),
        );
    }
    Ok(())
}
fn valid_key(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 1024
        || value.split('/').any(|p| {
            let stem = p.split('.').next().unwrap_or("").to_ascii_uppercase();
            p.is_empty()
                || p == "."
                || p == ".."
                || p.ends_with(['.', ' '])
                || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                || (stem.len() == 4
                    && (stem.starts_with("COM") || stem.starts_with("LPT"))
                    && matches!(stem.as_bytes()[3], b'1'..=b'9'))
        })
        || value
            .chars()
            .any(|c| c.is_control() || "\\:<>\"|?*".contains(c))
    {
        return Err(format!("Invalid portable resource key: {value}"));
    }
    Ok(())
}
pub(crate) fn is_canonical_svt_or_dag_key(key: &str) -> bool {
    key.starts_with("textures/svt/")
        || key.starts_with("textures/exr/")
        || key.starts_with("materials/dag/")
}

fn is_lower_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub(crate) fn validate_svt_or_dag_entry(key: &str, kind: &str, bytes: &[u8]) -> Result<bool, String> {
    if let Some(rest) = key.strip_prefix("textures/svt/") {
        let Some(expected) = rest.strip_suffix(".ktx2") else {
            return Err(format!("SVT entry '{key}' must end with '.ktx2'"));
        };
        if !is_lower_sha256_hex(expected) {
            return Err(format!("SVT entry '{key}' must be content-addressed by lowercase 64-hex SHA-256"));
        }
        if !matches!(kind, "ktx2" | "image/ktx2") {
            return Err(format!("SVT entry '{key}' has invalid kind '{kind}'"));
        }
        if digest(bytes) != expected {
            return Err(format!("SVT KTX2 SHA-256 mismatch for '{key}'"));
        }
        asset_production_vibe::svt_ktx2::decode_and_validate_svt_ktx2(bytes)
            .map_err(|e| format!("Invalid SVT KTX2 '{key}': {e}"))?;
        return Ok(true);
    }
    if let Some(rest) = key.strip_prefix("textures/exr/") {
        let Some(expected) = rest.strip_suffix(".exr") else {
            return Err(format!("OpenEXR entry '{key}' must end with '.exr'"));
        };
        if !is_lower_sha256_hex(expected) {
            return Err(format!("OpenEXR entry '{key}' must be content-addressed by lowercase 64-hex SHA-256"));
        }
        if !matches!(kind, "exr" | "image/x-exr") {
            return Err(format!("OpenEXR entry '{key}' has invalid kind '{kind}'"));
        }
        if digest(bytes) != expected {
            return Err(format!("OpenEXR SHA-256 mismatch for '{key}'"));
        }
        asset_production_vibe::svt_exr::decode_openexr2_rgba16f(bytes)
            .map_err(|e| format!("Invalid OpenEXR 2.0 '{key}': {e}"))?;
        return Ok(true);
    }
    if let Some(rest) = key.strip_prefix("materials/dag/") {
        let Some(expected) = rest.strip_suffix(".json") else {
            return Err(format!("Material DAG entry '{key}' must end with '.json'"));
        };
        if !is_lower_sha256_hex(expected) {
            return Err(format!("Material DAG entry '{key}' must be content-addressed by lowercase 64-hex SHA-256"));
        }
        if !matches!(kind, "json" | "application/json") {
            return Err(format!("Material DAG entry '{key}' has invalid kind '{kind}'"));
        }
        if digest(bytes) != expected {
            return Err(format!("Material DAG SHA-256 mismatch for '{key}'"));
        }
        asset_production_vibe::svt_dag_recipe::MaterialDagRecipe::from_canonical_json_bytes(bytes)
            .map_err(|e| format!("Invalid Material DAG recipe '{key}': {e}"))?;
        return Ok(true);
    }
    Ok(false)
}

fn validate_resources(resources: &[Resource], limits: &ProductionLimits) -> Result<(), String> {
    if resources.len() > limits.resources {
        return Err("Resource count exceeds limit".into());
    }
    let mut keys = std::collections::BTreeSet::new();
    let mut total = 0usize;
    for resource in resources {
        valid_key(&resource.key)?;
        if let Some(expected) = resource.key.strip_prefix("textures/sha256/").filter(|_| resource.kind.starts_with("image/")) {
            if !is_lower_sha256_hex(expected)
                || !matches!(resource.kind.as_str(), "image/png" | "image/jpeg" | "image/ktx2" | "image/webp")
                || digest(&resource.bytes) != expected {
                return Err("Invalid content-addressed texture resource".into());
            }
        } else if validate_svt_or_dag_entry(&resource.key, &resource.kind, &resource.bytes)? {
            // Validated fail-closed above.
        } else {
            valid_label(&resource.kind)?;
        }
        if !keys.insert(resource.key.to_lowercase()) {
            return Err("Duplicate resource key (case-insensitive)".into());
        }
        total = total
            .checked_add(resource.bytes.len())
            .ok_or("Resource size overflow")?;
        if resource.bytes.len() > limits.resource_bytes || total > limits.total_resource_bytes {
            return Err("Resource bytes exceed limit".into());
        }
    }
    for key in &keys {
        let mut prefix = String::new();
        for component in key.split('/').take(key.split('/').count() - 1) {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(component);
            if keys.contains(&prefix) {
                return Err("Resource file conflicts with a directory path".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
