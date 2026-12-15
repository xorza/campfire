use std::sync::Arc;

use bevy::app::{App, Last, Plugin};
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Res, ResMut, SystemParam};
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use bevy::render::{ExtractSchedule, Render, RenderApp, RenderSystems};
use campfire_host::{JoinState, VitalsSystems};
use campfire_package_format::PackageReader;
use campfire_vitals::{Histogram, HistogramSummary, SampleWindow};
use serde::{Deserialize, Serialize};

use crate::view::package_source::package_loads::PackageLoads;
use crate::window_vitals::asset_counts::{AssetCounts, LiveAssets};
use crate::window_vitals::gpu_section::GpuSection;
use crate::window_vitals::load_vitals::{LoadSection, LoadVitals};
use crate::window_vitals::pass_clocks::{PassClocks, PassSection, PassTimes};
use crate::window_vitals::render_clock::RenderClock;

pub(crate) mod asset_counts;
pub(crate) mod gpu_section;
pub(crate) mod load_vitals;
pub(crate) mod pass_clocks;
mod render_clock;

/// A window's own vitals, in its main world: the render's time, which the render app hands over,
/// the loads of its assets and the reads of its packages, and the pipelines its device held at its
/// match's first frame (02-engine-core.md, A section for each layer, composed by the app).
#[derive(Resource, Debug)]
pub(crate) struct WindowVitals {
    render_ns: Histogram,
    loads: LoadVitals,
    /// The render and compute pipelines at the first frame of the match the window plays; none
    /// outside a match.
    match_pipelines: Option<u64>,
}

/// A window's vitals in a window of time: its render's time, its GPU's memory and objects, none
/// with no device yet, its passes' times, none unless the window times them, its loads, and its
/// assets alive.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSection {
    pub render_ns: Option<HistogramSummary>,
    pub gpu: Option<GpuSection>,
    pub passes: Option<Vec<PassSection>>,
    pub loads: LoadSection,
    pub assets: AssetCounts,
}

/// The window's vitals and what it reads as it takes them, in `Last`.
#[derive(SystemParam)]
pub(crate) struct WindowSample<'w> {
    vitals: Option<ResMut<'w, WindowVitals>>,
    device: Option<Res<'w, RenderDevice>>,
    adapter: Option<Res<'w, RenderAdapterInfo>>,
    passes: Option<ResMut<'w, PassClocks>>,
    assets: LiveAssets<'w>,
}

/// What the window's vitals start from: its package source's loads and its mode's packages'
/// readers, and whether it times its passes.
#[derive(Debug)]
pub(crate) struct WindowVitalsPlugin {
    pub(crate) loads: Arc<PackageLoads>,
    pub(crate) readers: Vec<Arc<PackageReader>>,
    pub(crate) passes: PassTimes,
}

/// Field by field, so the ring's slot a sample is cloned into keeps its buffers.
impl Clone for WindowSection {
    fn clone(&self) -> Self {
        Self {
            render_ns: self.render_ns,
            gpu: self.gpu,
            passes: self.passes.clone(),
            loads: self.loads,
            assets: self.assets,
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.render_ns = source.render_ns;
        self.gpu = source.gpu;
        self.passes.clone_from(&source.passes);
        self.loads = source.loads;
        self.assets = source.assets;
    }
}

/// Adds, after Bevy's render, the window's vitals, the render's clock in its app, and with the
/// passes timed, Bevy's render diagnostics and their clocks.
impl Plugin for WindowVitalsPlugin {
    fn build(&self, app: &mut App) {
        let readers = self.readers.iter().map(Arc::clone).collect();
        app.insert_resource(WindowVitals {
            render_ns: Histogram::default(),
            loads: LoadVitals::new(Arc::clone(&self.loads), readers),
            match_pipelines: None,
        });
        app.add_systems(Last, WindowVitals::note_match.before(VitalsSystems));
        if self.passes == PassTimes::Timed {
            app.add_plugins(RenderDiagnosticsPlugin);
            app.init_resource::<PassClocks>();
            app.add_systems(Last, PassClocks::record.before(VitalsSystems));
        }
        let render = app.sub_app_mut(RenderApp);
        render.init_resource::<RenderClock>();
        render.add_systems(ExtractSchedule, RenderClock::hand_over);
        render.add_systems(
            Render,
            (
                RenderClock::begin.before(RenderSystems::ExtractCommands),
                RenderClock::end.after(RenderSystems::PostCleanup),
            ),
        );
    }
}

impl WindowVitals {
    /// Keeps the device's pipelines at the first frame of a match, and forgets them outside one,
    /// so the pipelines made mid-match count apart.
    fn note_match(
        mut vitals: ResMut<'_, Self>,
        join: Option<Res<'_, JoinState>>,
        device: Option<Res<'_, RenderDevice>>,
    ) {
        let Some(device) = device else {
            return;
        };
        let in_match = join.is_some_and(|join| join.session().is_some());
        match (in_match, vitals.match_pipelines) {
            (true, None) => {
                let counters = device.wgpu_device().get_internal_counters();
                vitals.match_pipelines = Some(GpuSection::pipelines(&counters));
            }
            (false, Some(_)) => vitals.match_pipelines = None,
            (true, Some(_)) | (false, None) => {}
        }
    }
}

impl WindowSample<'_> {
    /// Sets `section` to the window's vitals in `window`, keeping its buffers; none for an app
    /// with no window.
    pub(crate) fn take(&mut self, window: SampleWindow, section: &mut Option<WindowSection>) {
        let Some(vitals) = self.vitals.as_mut() else {
            *section = None;
            return;
        };
        let vitals = vitals.bypass_change_detection();
        let section = section.get_or_insert_with(WindowSection::default);
        section.render_ns = vitals.render_ns.take(window);
        section.gpu = match (&self.device, &self.adapter) {
            (Some(device), Some(adapter)) => {
                let counters = device.wgpu_device().get_internal_counters();
                Some(GpuSection::of(
                    &counters,
                    adapter.backend,
                    vitals.match_pipelines,
                ))
            }
            _ => None,
        };
        match self.passes.as_mut() {
            Some(clocks) => {
                let sections = section.passes.get_or_insert_with(Vec::new);
                clocks.bypass_change_detection().take(window, sections);
            }
            None => section.passes = None,
        }
        section.loads = vitals.loads.take(window);
        section.assets = self.assets.counts();
    }
}
