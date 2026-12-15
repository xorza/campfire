use serde::{Deserialize, Serialize};
use wgpu::wgt::InternalCounter;
use wgpu::{Backend, InternalCounters};

/// The GPU memory and objects of the device Bevy renders with, as wgpu counts them
/// (02-engine-core.md, GPU memory from wgpu's counters): the bytes of its buffers and textures,
/// counted on Vulkan and DX12 alone, none on Metal and GL, whose backends count no memory; the counts of its buffers, textures, none on
/// Vulkan, whose backend counts a texture dropped but not one made, pipelines and shader modules;
/// and the pipelines it made since its match's first frame, none outside a match, each a model or
/// an effect drawn the first time mid-match.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuSection {
    pub buffer_bytes: Option<u64>,
    pub texture_bytes: Option<u64>,
    pub buffers: u64,
    pub textures: Option<u64>,
    pub pipelines: u64,
    pub shader_modules: u64,
    pub pipelines_in_match: Option<u64>,
}

impl GpuSection {
    /// The section of a device of `backend` whose counters are `counters`, of a match whose first
    /// frame's device held `match_pipelines`, when it plays one.
    pub(crate) fn of(
        counters: &InternalCounters,
        backend: Backend,
        match_pipelines: Option<u64>,
    ) -> Self {
        let hal = &counters.hal;
        let counts_memory = matches!(backend, Backend::Vulkan | Backend::Dx12);
        let memory = |counter: &InternalCounter| counts_memory.then(|| count(counter));
        let pipelines = Self::pipelines(counters);
        Self {
            buffer_bytes: memory(&hal.buffer_memory),
            texture_bytes: memory(&hal.texture_memory),
            buffers: count(&hal.buffers),
            textures: (backend != Backend::Vulkan).then(|| count(&hal.textures)),
            pipelines,
            shader_modules: count(&hal.shader_modules),
            // A pipeline dropped since the match's first frame hides one made: Bevy's pipeline
            // cache drops one only as a shader reloads, which no shipped client does.
            pipelines_in_match: match_pipelines.map(|start| pipelines.saturating_sub(start)),
        }
    }

    /// The render and compute pipelines `counters` count.
    pub(crate) fn pipelines(counters: &InternalCounters) -> u64 {
        count(&counters.hal.render_pipelines) + count(&counters.hal.compute_pipelines)
    }
}

/// A count of wgpu's, which only a bug of wgpu's takes below zero, read as zero then.
fn count(counter: &InternalCounter) -> u64 {
    u64::try_from(counter.read()).unwrap_or(0)
}

#[cfg(test)]
mod tests;
