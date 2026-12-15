use std::fmt::{self, Write as _};

use bevy::app::{App, Plugin, Startup, Update};
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::text::TextColor;
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, Node, PositionType, UiRect, Val};
use campfire_host::VitalsSampler;
use campfire_vitals::HistogramSummary;

use crate::client_vitals::ClientVitals;
use crate::input_map::{Act, InputMap};
use crate::ui_style::{BACK, TEXT, font, set_text};

/// The panel of the client's vitals, which its chord shows and hides: the last second's frames,
/// its GPU's memory and its passes' times when the window times them, its link, its lead and the
/// process's memory, from the newest sample of the ring, as Source's `net_graph` and Unreal's
/// `stat unit` show theirs (02-engine-core.md, One overlay, on Ctrl+F10).
#[derive(Debug)]
pub(crate) struct VitalsOverlayPlugin;

/// The panel's root and its text, and the scratch its text is written into.
#[derive(Resource, Debug)]
struct VitalsOverlay {
    root: Entity,
    text: Entity,
    line: String,
}

/// How far the panel stands in from the window's top left corner, in pixels.
const INSET: f32 = 12.0;

impl Plugin for VitalsOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, VitalsOverlay::spawn);
        app.add_systems(
            Update,
            (
                VitalsOverlay::toggle.run_if(InputMap::on(&[Act::Vitals])),
                VitalsOverlay::show,
            )
                .chain(),
        );
    }
}

impl VitalsOverlay {
    /// Spawns the panel, hidden, at the window's top left.
    fn spawn(mut commands: Commands<'_, '_>) {
        let root = Node {
            position_type: PositionType::Absolute,
            top: Val::Px(INSET),
            left: Val::Px(INSET),
            padding: UiRect::all(Val::Px(8.0)),
            ..Node::default()
        };
        let root = commands
            .spawn((root, BackgroundColor(BACK), Visibility::Hidden))
            .id();
        let text = commands
            .spawn((Text::default(), font(), TextColor(TEXT)))
            .id();
        commands.entity(root).add_child(text);
        commands.insert_resource(Self {
            root,
            text,
            line: String::new(),
        });
    }

    /// Shows the panel when hidden, and hides it when shown.
    fn toggle(overlay: Res<'_, Self>, mut shown: Query<'_, '_, &mut Visibility>) {
        if let Ok(mut visibility) = shown.get_mut(overlay.root) {
            *visibility = match *visibility {
                Visibility::Hidden => Visibility::Inherited,
                Visibility::Inherited | Visibility::Visible => Visibility::Hidden,
            };
        }
    }

    /// Writes the newest sample into the panel while it is shown.
    fn show(
        mut overlay: ResMut<'_, Self>,
        sampler: Res<'_, VitalsSampler<ClientVitals>>,
        shown: Query<'_, '_, &Visibility>,
        mut texts: Query<'_, '_, &mut Text>,
    ) {
        if shown.get(overlay.root) != Ok(&Visibility::Inherited) {
            return;
        }
        let Some(sample) = sampler.ring().latest() else {
            return;
        };
        let overlay = &mut *overlay;
        overlay.line.clear();
        Self::write(sample, &mut overlay.line).expect("text writes into a string");
        set_text(&mut texts, overlay.text, &overlay.line);
    }

    /// The panel's lines of `sample`, each figure absent as `none`.
    fn write(sample: &ClientVitals, out: &mut String) -> fmt::Result {
        let ms = |nanos| Shown(nanos, Unit::Millis);
        let mib = |bytes| Shown(bytes, Unit::Mebibytes);
        let kib = |bytes| Shown(bytes, Unit::Kibibytes);
        let window = sample.window.as_ref();
        let frame = sample.frame.work_ns;
        let render = window.and_then(|window| window.render_ns);
        writeln!(
            out,
            "frame: median {}, worst {}; render worst {}",
            ms(frame.map(|frame| frame.median)),
            ms(frame.map(|frame| frame.max)),
            ms(render.map(|render| render.max)),
        )?;
        match window.and_then(|window| window.gpu) {
            Some(gpu) => writeln!(
                out,
                "gpu: textures {}, buffers {}; {} pipelines, {} in the match",
                mib(gpu.texture_bytes),
                mib(gpu.buffer_bytes),
                gpu.pipelines,
                Shown(gpu.pipelines_in_match, Unit::Count),
            )?,
            None => writeln!(out, "gpu: none")?,
        }
        let worst = |summary: Option<HistogramSummary>| ms(summary.map(|time| time.max));
        for pass in window
            .and_then(|window| window.passes.as_ref())
            .into_iter()
            .flatten()
        {
            writeln!(
                out,
                "pass {}: gpu worst {}, cpu worst {}",
                pass.path,
                worst(pass.gpu_ns),
                worst(pass.cpu_ns),
            )?;
        }
        match sample.net.links.first() {
            Some(link) => {
                let session = &link.session;
                let channels = link.channels.as_ref();
                writeln!(
                    out,
                    "link: round trip {}, lost {} of {}; sent {}, received {}",
                    ms(session.rtt.map(|rtt| rtt.smoothed_ns)),
                    session.lost,
                    session.sent,
                    kib(channels.map(|channels| channels.sent_bytes)),
                    kib(channels.map(|channels| channels.received_bytes)),
                )?;
            }
            None => writeln!(out, "link: none")?,
        }
        let lead = sample.timeline.lead_ns;
        writeln!(out, "lead: median {}", ms(lead.map(|lead| lead.median)))?;
        let process = sample.process.as_ref();
        write!(
            out,
            "memory: heap {}, resident {}",
            mib(process.map(|process| process.heap_live_bytes)),
            mib(process.map(|process| process.resident_bytes)),
        )
    }
}

/// A figure of the panel in its unit, `none` when absent.
#[derive(Debug, Clone, Copy)]
struct Shown(Option<u64>, Unit);

/// How a figure shows: nanoseconds as milliseconds, bytes as mebibytes or kibibytes, each to a
/// tenth, one under a twentieth of its unit but past zero as under a tenth, so no `0.0` hides it;
/// or a count.
#[derive(Debug, Clone, Copy)]
enum Unit {
    Millis,
    Mebibytes,
    Kibibytes,
    Count,
}

impl fmt::Display for Shown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(figure, unit) = *self;
        let Some(figure) = figure else {
            return formatter.write_str("none");
        };
        let (size, name) = match unit {
            Unit::Millis => (1e6, "ms"),
            Unit::Mebibytes => (1_048_576.0, "MiB"),
            Unit::Kibibytes => (1024.0, "KiB"),
            Unit::Count => return write!(formatter, "{figure}"),
        };
        let shown = figure as f64 / size;
        if figure > 0 && shown < 0.05 {
            return write!(formatter, "< 0.1 {name}");
        }
        write!(formatter, "{shown:.1} {name}")
    }
}

#[cfg(test)]
mod tests;
