use super::*;

/// A device of 3 buffers of 4 KiB, 2 textures of 1 MiB, 5 render and 1 compute pipelines, of
/// which 4 were there at the match's first frame, and 7 shader modules: its memory reads on
/// Vulkan and DX12 and on no Metal or GL device, its textures on all but Vulkan, and the pipelines
/// made in the match are 6 − 4.
#[test]
fn a_device_reads_its_memory_where_its_backend_counts_it() {
    let counters = InternalCounters::default();
    let hal = &counters.hal;
    hal.buffers.set(3);
    hal.buffer_memory.set(3 * 4096);
    hal.textures.set(2);
    hal.texture_memory.set(2 << 20);
    hal.render_pipelines.set(5);
    hal.compute_pipelines.set(1);
    hal.shader_modules.set(7);
    let vulkan = GpuSection {
        buffer_bytes: Some(12_288),
        texture_bytes: Some(2_097_152),
        buffers: 3,
        textures: None,
        pipelines: 6,
        shader_modules: 7,
        pipelines_in_match: Some(2),
    };
    assert_eq!(GpuSection::of(&counters, Backend::Vulkan, Some(4)), vulkan);
    let metal = GpuSection {
        buffer_bytes: None,
        texture_bytes: None,
        textures: Some(2),
        pipelines_in_match: None,
        ..vulkan
    };
    assert_eq!(GpuSection::of(&counters, Backend::Metal, None), metal);
    assert_eq!(GpuSection::of(&counters, Backend::Gl, None), metal);
    let dx12 = GpuSection {
        textures: Some(2),
        ..vulkan
    };
    assert_eq!(GpuSection::of(&counters, Backend::Dx12, Some(4)), dx12);
    // A pipeline dropped since the start reads as none made, not fewer than none.
    let after = GpuSection::of(&counters, Backend::Vulkan, Some(9));
    assert_eq!(after.pipelines_in_match, Some(0));
}
