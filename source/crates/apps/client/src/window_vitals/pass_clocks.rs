use bevy::diagnostic::DiagnosticsStore;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Res, ResMut};
use bevy::platform::time::Instant;
use campfire_vitals::{Histogram, HistogramSummary, SampleWindow};
use serde::{Deserialize, Serialize};

/// Whether a window times its render passes, as `--gpu-times` asks (02-engine-core.md, The GPU's
/// pass times on request).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PassTimes {
    Untimed,
    Timed,
}

/// Each render pass's times, as Bevy's render diagnostics record them into its store under
/// `render/`, each span's path then `elapsed_gpu` or `elapsed_cpu`, an outside format's strings:
/// a row of each span, in the order the store first gave it, which a row keeps (02-engine-core.md, The GPU's pass times on
/// request). Bevy times a pass on the GPU on Vulkan and DX12, and on the CPU alone on Metal.
#[derive(Resource, Debug, Default)]
pub(crate) struct PassClocks {
    rows: Vec<PassClock>,
}

#[derive(Debug)]
struct PassClock {
    /// Its span's path, past `render/`.
    path: String,
    gpu_ns: Histogram,
    cpu_ns: Histogram,
    /// The time of each field's last measurement recorded, so each records once.
    gpu_seen: Option<Instant>,
    cpu_seen: Option<Instant>,
}

/// One pass's times in a window.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassSection {
    pub path: String,
    pub gpu_ns: Option<HistogramSummary>,
    pub cpu_ns: Option<HistogramSummary>,
}

/// Field by field, so the ring's slot keeps its path's buffer.
impl Clone for PassSection {
    fn clone(&self) -> Self {
        Self {
            path: self.path.clone(),
            gpu_ns: self.gpu_ns,
            cpu_ns: self.cpu_ns,
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.path.clone_from(&source.path);
        self.gpu_ns = source.gpu_ns;
        self.cpu_ns = source.cpu_ns;
    }
}

/// Which of a span's times a path's last component names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Elapsed {
    Gpu,
    Cpu,
}

impl PassTimes {
    pub(crate) const fn of(timed: bool) -> Self {
        if timed { Self::Timed } else { Self::Untimed }
    }
}

impl PassClocks {
    /// Records each pass's measurements that Bevy's store took since the last frame, in `Last`.
    pub(crate) fn record(mut clocks: ResMut<'_, Self>, store: Res<'_, DiagnosticsStore>) {
        for diagnostic in store.iter() {
            let Some(rest) = diagnostic.path().as_str().strip_prefix("render/") else {
                continue;
            };
            let Some((path, elapsed)) = Self::span(rest) else {
                continue;
            };
            let Some(measurement) = diagnostic.measurement() else {
                continue;
            };
            let clock = clocks.clock(path);
            let (histogram, seen) = match elapsed {
                Elapsed::Gpu => (&mut clock.gpu_ns, &mut clock.gpu_seen),
                Elapsed::Cpu => (&mut clock.cpu_ns, &mut clock.cpu_seen),
            };
            if *seen == Some(measurement.time) {
                continue;
            }
            *seen = Some(measurement.time);
            histogram.record(Self::nanos(measurement.value));
        }
    }

    /// Fills `sections` with each pass's times in `window`, keeping its buffers.
    pub(crate) fn take(&mut self, window: SampleWindow, sections: &mut Vec<PassSection>) {
        sections.truncate(self.rows.len());
        for (place, clock) in self.rows.iter_mut().enumerate() {
            if place == sections.len() {
                sections.push(PassSection::default());
            }
            let section = &mut sections[place];
            section.path.clone_from(&clock.path);
            section.gpu_ns = clock.gpu_ns.take(window);
            section.cpu_ns = clock.cpu_ns.take(window);
        }
    }

    /// A path past `render/` as its span's path and the time its last component names.
    fn span(rest: &str) -> Option<(&str, Elapsed)> {
        let (path, field) = rest.rsplit_once('/')?;
        let elapsed = match field {
            "elapsed_gpu" => Elapsed::Gpu,
            "elapsed_cpu" => Elapsed::Cpu,
            _ => return None,
        };
        Some((path, elapsed))
    }

    /// The clock of the span at `path`, a new row the first time.
    fn clock(&mut self, path: &str) -> &mut PassClock {
        let found = self.rows.iter().position(|clock| clock.path == path);
        let place = found.unwrap_or_else(|| {
            self.rows.push(PassClock {
                path: path.to_owned(),
                gpu_ns: Histogram::default(),
                cpu_ns: Histogram::default(),
                gpu_seen: None,
                cpu_seen: None,
            });
            self.rows.len() - 1
        });
        &mut self.rows[place]
    }

    /// Bevy's milliseconds as whole nanoseconds, a negative or a NaN as none and past `u64` as
    /// its most, as a float's cast saturates.
    #[expect(
        clippy::cast_sign_loss,
        reason = "a negative time reads as none, as the cast saturates"
    )]
    fn nanos(milliseconds: f64) -> u64 {
        (milliseconds * 1e6) as u64
    }
}

#[cfg(test)]
mod tests {
    use bevy::app::{App, Last};
    use bevy::diagnostic::{Diagnostic, DiagnosticMeasurement, DiagnosticPath};

    use super::*;

    /// A time's count and maximum.
    type Read = Option<(u64, u64)>;

    /// A pass's path, and the count and maximum of each of its times.
    fn times(section: &PassSection) -> (&str, Read, Read) {
        let read = |summary: Option<HistogramSummary>| {
            summary.map(|summary| (summary.count.get(), summary.max))
        };
        let path = section.path.as_str();
        (path, read(section.gpu_ns), read(section.cpu_ns))
    }

    /// The main pass's GPU time of 2.5 ms and CPU time of 0.25 ms, then the shadows' GPU time of
    /// 1 ms, each recorded once however many frames see it; a path of another field or outside
    /// `render/` is no pass.
    #[test]
    fn each_pass_records_each_measurement_once_in_the_order_bevy_timed_it() {
        let mut app = App::new();
        app.init_resource::<DiagnosticsStore>();
        app.init_resource::<PassClocks>();
        app.add_systems(Last, PassClocks::record);
        let measure = |app: &mut App, path: &'static str, value: f64| {
            let path = DiagnosticPath::const_new(path);
            let mut store = app.world_mut().resource_mut::<DiagnosticsStore>();
            if store.get(&path).is_none() {
                store.add(Diagnostic::new(path.clone()));
            }
            let time = Instant::now();
            let measurement = DiagnosticMeasurement { time, value };
            store.get_mut(&path).unwrap().add_measurement(measurement);
        };
        measure(&mut app, "render/main_pass/elapsed_gpu", 2.5);
        measure(&mut app, "render/main_pass/elapsed_cpu", 0.25);
        measure(&mut app, "render/main_pass/vertex_shader_invocations", 9.0);
        measure(&mut app, "fps", 60.0);
        app.update();
        app.update();
        measure(&mut app, "render/shadows/elapsed_gpu", 1.0);
        app.update();
        let mut sections = Vec::new();
        let mut clocks = app.world_mut().resource_mut::<PassClocks>();
        clocks.take(SampleWindow::Second, &mut sections);
        let read: Vec<_> = sections.iter().map(times).collect();
        // Each window's maximum is exact: 2.5 ms is 2,500,000 ns.
        assert_eq!(
            read,
            [
                ("main_pass", Some((1, 2_500_000)), Some((1, 250_000))),
                ("shadows", Some((1, 1_000_000)), None),
            ]
        );
        // The next window holds the rows, and no time.
        clocks.take(SampleWindow::Second, &mut sections);
        assert_eq!(sections.len(), 2);
        assert!(sections.iter().all(|section| section.gpu_ns.is_none()));
    }
}
