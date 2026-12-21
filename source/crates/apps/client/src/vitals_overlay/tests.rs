use std::num::NonZeroU64;

use campfire_net_channels::ChannelsSection;
use campfire_net_packets::{PacketSessionSection, RttSection};
use campfire_session::{LinkSection, NetSection};
use campfire_vitals::ProcessSection;

use super::*;
use crate::window_vitals::WindowSection;
use crate::window_vitals::gpu_section::GpuSection;
use crate::window_vitals::pass_clocks::PassSection;

/// A summary of `count` values of median `median` and maximum `max`, in nanoseconds.
fn summary(count: u64, median: u64, max: u64) -> HistogramSummary {
    HistogramSummary {
        count: NonZeroU64::new(count).unwrap(),
        median,
        p99: max,
        max,
    }
}

#[test]
fn the_panel_shows_each_figure_in_its_unit_and_each_absent_as_none() {
    let mut sample = ClientVitals::default();
    // A bot's sample with no frame, no window, no link and no process: every figure is none.
    let mut text = String::new();
    VitalsOverlay::write(&sample, &mut text).unwrap();
    assert_eq!(
        text,
        "frame: median none, worst none; render worst none\n\
         gpu: none\n\
         link: none\n\
         lead: median none\n\
         memory: heap none, resident none"
    );
    // 60 frames of median 8.26 ms and worst 16.74 ms, a render of worst 4.04 ms; 3 MiB of
    // textures and Metal's buffers, uncounted; a pass whose CPU's worst 0.049999 ms would round to
    // 0.0; a link of a round trip of 23.44 ms and 2
    // packets lost of 300, 12 KiB sent and 40.5 received; a lead of 50 ms; a heap of 812 MiB and
    // 1 GiB resident. Each shows to its nearest tenth.
    sample.frame.work_ns = Some(summary(60, 8_260_000, 16_740_000));
    sample.window = Some(WindowSection {
        render_ns: Some(summary(60, 2_000_000, 4_040_000)),
        gpu: Some(GpuSection {
            buffer_bytes: None,
            texture_bytes: Some(3 << 20),
            buffers: 9,
            textures: Some(4),
            pipelines: 120,
            shader_modules: 30,
            pipelines_in_match: Some(3),
        }),
        passes: Some(vec![PassSection {
            path: "main_opaque_pass_3d".to_owned(),
            gpu_ns: Some(summary(60, 1_000_000, 1_240_000)),
            cpu_ns: Some(summary(60, 20_000, 49_999)),
        }]),
        ..WindowSection::default()
    });
    let session = PacketSessionSection {
        rtt: Some(RttSection {
            latest_ns: 25_000_000,
            smoothed_ns: 23_440_000,
            min_ns: 20_000_000,
        }),
        sent: 300,
        lost: 2,
        ..PacketSessionSection::default()
    };
    let channels = ChannelsSection {
        sent_bytes: 12 * 1024,
        received_bytes: 40 * 1024 + 512,
        ..ChannelsSection::default()
    };
    sample.net = NetSection {
        links: vec![LinkSection {
            session,
            channels: Some(channels),
        }],
        ..NetSection::default()
    };
    sample.timeline.lead_ns = Some(summary(30, 50_000_000, 60_000_000));
    sample.process = Some(ProcessSection {
        heap_live_bytes: 812 << 20,
        allocations: 0,
        frees: 0,
        bytes_allocated: 0,
        warnings: 0,
        errors: 0,
        log_lines_lost: 0,
        resident_bytes: 1 << 30,
        user_time_ns: 0,
        system_time_ns: 0,
        minor_faults: None,
        major_faults: None,
        voluntary_switches: None,
        involuntary_switches: None,
        storage_read_bytes: None,
        storage_written_bytes: None,
    });
    text.clear();
    VitalsOverlay::write(&sample, &mut text).unwrap();
    assert_eq!(
        text,
        "frame: median 8.3 ms, worst 16.7 ms; render worst 4.0 ms\n\
         gpu: textures 3.0 MiB, buffers none; 120 pipelines, 3 in the match\n\
         pass main_opaque_pass_3d: gpu worst 1.2 ms, cpu worst < 0.1 ms\n\
         link: round trip 23.4 ms, lost 2 of 300; sent 12.0 KiB, received 40.5 KiB\n\
         lead: median 50.0 ms\n\
         memory: heap 812.0 MiB, resident 1024.0 MiB"
    );
}
