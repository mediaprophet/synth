// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod burst;
mod burst_helpers;
mod previs;

#[cfg(test)]
mod tests;

pub use burst::dispatch_story_burst;
pub use previs::{compile_local_previs, PrevisShotGuideDescriptor};
