use std::num::NonZeroU8;

use bevy::color::{ColorToComponents, LinearRgba, Srgba};
use bevy::math::Vec3;
use campfire_client_files::{Blend, ParticleFacing, ParticleShape};

use crate::view::effects::effect_book::{DrawGroup, EffectBook, GroupId, ParticleForm};
use crate::view::effects::particle_run::{Particle, ParticleRun};

/// The quads the particles alive draw as, one list for each of a book's draw groups
/// (02-engine-core.md, Particles run on the CPU and draw as billboards of the one material): each
/// particle a square of its size about its place, turned by its angle, facing the camera or lying
/// on the ground, its texture whole across it, tinted by its color and its alpha, in its layers;
/// a streak's particles one strip (02-engine-core.md, Streaks and volumes are particles drawn
/// otherwise); a smudge a square facing the camera, turned by its angle, its jitter at each of its
/// vertices (02-engine-core.md, A smudge bends what lies behind it). Its lists are the scratch of
/// each frame in turn.
#[derive(Debug, Default)]
pub(crate) struct ParticleQuads {
    groups: Vec<GroupQuads>,
    streak: Vec<StreakPoint>,
}

/// A draw group's quads: four vertices each, of their points, their texture coordinates and
/// their colors, linear, a smudge's of its jitter too, none for the quads of a texture, and two
/// triangles each, counter-clockwise seen from their front.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct GroupQuads {
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) uvs: Vec<[f32; 2]>,
    pub(crate) colors: Vec<[f32; 4]>,
    pub(crate) jitters: Vec<[f32; 2]>,
    pub(crate) indices: Vec<u32>,
}

/// A strip's crossing at one of its points: the point, the way the strip runs there, half its
/// width, its texture's `v` there and its color, linear.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StripCross {
    pub(crate) point: Vec3,
    pub(crate) along: Vec3,
    pub(crate) half: f32,
    pub(crate) v: f32,
    pub(crate) color: [f32; 4],
}

/// The directions of the view: its right and its up, which a quad facing the camera spans.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ViewAxes {
    pub(crate) right: Vec3,
    pub(crate) up: Vec3,
}

/// What the particles are drawn for: the view's directions, where the camera stands, and the
/// share of their last step they are drawn at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ParticleView {
    pub(crate) axes: ViewAxes,
    pub(crate) eye: Vec3,
    pub(crate) fraction: f32,
}

/// A point of a streak: its place, half its width, its texture's `v` and its color.
#[derive(Debug, Clone, Copy)]
struct StreakPoint {
    place: Vec3,
    size: f32,
    v: f32,
    color: [f32; 4],
}

/// A quad's corners in its own plane, from its top left counter-clockwise, and their texture
/// coordinates (`PointGroupClass`'s quad).
const CORNERS: [[f32; 2]; 4] = [[-0.5, 0.5], [-0.5, -0.5], [0.5, -0.5], [0.5, 0.5]];
const UVS: [[f32; 2]; 4] = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
/// The game's ground plane, its `x` and its `y`, on the engine's axes.
const GROUND: ViewAxes = ViewAxes {
    right: Vec3::X,
    up: Vec3::NEG_Z,
};
/// The share of its size a layer of a square moves toward the camera, times its count of layers,
/// over the one before (`RenderVolumeParticle`'s `recipDepth`).
const LAYER_SHIFT: f32 = 0.1;

impl ParticleQuads {
    /// Fills its lists with the quads of `run`'s particles, of `book`'s groups, seen along
    /// `view`, each at the share `view.fraction` of the way from its place before its last step
    /// to its place (02-engine-core.md, Particles, wreck pieces and falls are drawn between their
    /// last two steps). A particle of an alpha test draws its texture alone, as the game's
    /// shader of one draws no tint.
    pub(crate) fn build(&mut self, book: &EffectBook, run: &ParticleRun, view: ParticleView) {
        self.groups
            .resize_with(book.groups().len(), GroupQuads::default);
        for group in &mut self.groups {
            group.clear();
        }
        for particle in run.particles() {
            match particle.form {
                ParticleForm::Painted(ParticleShape::Square { facing, layers }) => {
                    self.square(book, particle, view, facing, layers);
                }
                ParticleForm::Painted(ParticleShape::Streak { .. }) => {}
                ParticleForm::Smudge => self.smudge(book, particle, view),
            }
        }
        for streak in run.streaks(book) {
            self.streak(book, streak, view);
        }
    }

    /// Writes `particle`'s square of `layers`, facing `facing`, as `build` draws one.
    fn square(
        &mut self,
        book: &EffectBook,
        particle: &Particle,
        view: ParticleView,
        facing: ParticleFacing,
        layers: NonZeroU8,
    ) {
        let axes = match facing {
            ParticleFacing::Camera => view.axes,
            ParticleFacing::Ground => GROUND,
        };
        let color = Self::color(book, particle);
        let place = particle.before.lerp(particle.position, view.fraction);
        // Each layer of a square facing the camera moves toward it; one lying on the ground stays,
        // as `RenderVolumeParticle` moves billboards alone.
        let toward = match (facing, layers.get()) {
            (ParticleFacing::Camera, 2..) => (view.eye - place).normalize_or_zero(),
            _ => Vec3::ZERO,
        };
        let shift = particle.size * LAYER_SHIFT / f32::from(layers.get());
        let span = Self::span(axes, particle);
        let quads = &mut self.groups[particle.group.index()];
        for layer in 0..layers.get() {
            quads.square(place + toward * (shift * f32::from(layer)), span, color);
        }
    }

    /// Writes `particle`'s smudge: a square facing the camera, as `build` draws one, each of its
    /// vertices of its jitter.
    fn smudge(&mut self, book: &EffectBook, particle: &Particle, view: ParticleView) {
        let color = Self::color(book, particle);
        let place = particle.before.lerp(particle.position, view.fraction);
        let span = Self::span(view.axes, particle);
        let quads = &mut self.groups[particle.group.index()];
        quads.square(place, span, color);
        quads
            .jitters
            .extend([particle.jitter.to_array(); CORNERS.len()]);
    }

    /// The axes `axes` turned by `particle`'s angle, each as long as its side.
    fn span(axes: ViewAxes, particle: &Particle) -> ViewAxes {
        let [sin, cos] = [particle.angle.sin(), particle.angle.cos()];
        ViewAxes {
            right: (axes.right * cos + axes.up * sin) * particle.size,
            up: (axes.up * cos - axes.right * sin) * particle.size,
        }
    }

    /// Writes the strip of `streak`, a streak system's particles, the oldest first, as
    /// `StreakLineClass` draws them: through their places, facing the eye, each segment as wide
    /// as twice the size of the particle it ends at and the first point as its segment, each
    /// point of its particle's color, its texture's `u` 0 and 1 across and its `v` the parity of
    /// the next particle's ordinal, 0 at either end; a lone particle draws as a square of its
    /// streak's facing.
    fn streak<'run>(
        &mut self,
        book: &EffectBook,
        streak: impl Iterator<Item = &'run Particle>,
        view: ParticleView,
    ) {
        let mut points = std::mem::take(&mut self.streak);
        points.clear();
        let mut newest = None;
        for particle in streak {
            if let [_, .., inner] = points.as_mut_slice() {
                inner.v = f32::from(u8::from(particle.ordinal % 2 == 1));
            }
            points.push(StreakPoint {
                place: particle.before.lerp(particle.position, view.fraction),
                size: particle.size,
                v: 0.0,
                color: Self::color(book, particle),
            });
            newest = Some(particle);
        }
        match (points.len(), newest) {
            (1, Some(particle)) => {
                if let ParticleForm::Painted(ParticleShape::Streak { facing }) = particle.form {
                    self.square(book, particle, view, facing, NonZeroU8::MIN);
                }
            }
            (count @ 2.., Some(particle)) => {
                let quads = &mut self.groups[particle.group.index()];
                let first = u32::try_from(quads.positions.len()).expect("a frame's quads fit u32");
                let last = count - 1;
                for (at, point) in points.iter().enumerate() {
                    let along = points[at.min(last - 1) + 1].place - points[at.max(1) - 1].place;
                    let cross = StripCross {
                        point: point.place,
                        along,
                        half: points[at.max(1)].size,
                        v: point.v,
                        color: point.color,
                    };
                    quads.cross(cross, view.eye);
                }
                let count = u32::try_from(count).expect("a frame's quads fit u32");
                quads.join(first, count);
            }
            _ => {}
        }
        self.streak = points;
    }

    /// The color `particle` draws in, linear, and its alpha; white and opaque in an alpha test.
    fn color(book: &EffectBook, particle: &Particle) -> [f32; 4] {
        if let DrawGroup::Painted {
            blend: Blend::Mask { .. },
            ..
        } = book.groups()[particle.group.index()]
        {
            [1.0; 4]
        } else {
            let [red, green, blue] = particle.color.to_array();
            LinearRgba::from(Srgba::new(red, green, blue, particle.alpha)).to_f32_array()
        }
    }

    /// The quads of the group `id`, which its mesh takes and gives its last frame's for.
    pub(crate) fn group_mut(&mut self, id: GroupId) -> &mut GroupQuads {
        &mut self.groups[id.index()]
    }
}

impl GroupQuads {
    /// Holds no quad, its lists' room kept.
    pub(crate) fn clear(&mut self) {
        self.positions.clear();
        self.uvs.clear();
        self.colors.clear();
        self.jitters.clear();
        self.indices.clear();
    }

    /// Puts a square about `center` across `span`, its corners half its right and its up from
    /// its center, from its top left counter-clockwise, its texture whole across it, of `color`.
    pub(crate) fn square(&mut self, center: Vec3, span: ViewAxes, color: [f32; 4]) {
        let first = u32::try_from(self.positions.len()).expect("a frame's quads fit u32");
        for ([x, y], uv) in CORNERS.into_iter().zip(UVS) {
            let corner = center + span.right * x + span.up * y;
            self.positions.push(corner.to_array());
            self.uvs.push(uv);
            self.colors.push(color);
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|at| first + at));
    }

    /// Puts the two vertices of a strip facing `eye` across its point at `cross`: its left, `u`
    /// 0, and its right, `u` 1, each half its width from the point, square to its way and to the
    /// eye's line to the point (`SegLineRendererClass`).
    pub(crate) fn cross(&mut self, cross: StripCross, eye: Vec3) {
        let side = cross.along.cross(eye - cross.point).normalize_or_zero() * cross.half;
        for (end, u) in [(cross.point - side, 0.0), (cross.point + side, 1.0)] {
            self.positions.push(end.to_array());
            self.uvs.push([u, cross.v]);
            self.colors.push(cross.color);
        }
    }

    /// Joins the `count` crossings put from the vertex `first` into a strip: two triangles
    /// between each and the next.
    pub(crate) fn join(&mut self, first: u32, count: u32) {
        for index in 0..count.saturating_sub(1) {
            let left = first + 2 * index;
            let [right, next_left, next_right] = [left + 1, left + 2, left + 3];
            self.indices
                .extend_from_slice(&[left, right, next_left, next_left, right, next_right]);
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod bench;

#[cfg(test)]
mod tests;
