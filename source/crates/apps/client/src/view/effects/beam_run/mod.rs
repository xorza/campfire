use std::collections::VecDeque;
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::math::Vec3;

use crate::view::effects::effect_plays::{BeamLayerPlay, BeamPlay};
use crate::view::effects::particle_quads::GroupQuads;

/// The beams the match's shots draw (projectiles-that-can-be-shot.md, A beam is a look of its
/// shot), the oldest first, and the quads of each of their textures' groups.
#[derive(Resource, Debug)]
pub(crate) struct BeamRun {
    beams: VecDeque<Beam>,
    groups: Vec<GroupQuads>,
}

/// A beam: the node it starts at, the barrel its shot left; the drawing's root it ends at, none
/// for a shot at a point or once that drawing is gone; where it ends, which follows that root;
/// the time of the match's view its shot fired at; and how it draws, by its place among the
/// plays' beams.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Beam {
    pub(crate) from: Entity,
    pub(crate) to: Option<Entity>,
    pub(crate) end: Vec3,
    pub(crate) shot: Duration,
    pub(crate) play: usize,
}

/// What a beam's strips are drawn for: where the camera stands, which each strip faces, and the
/// time the match's view has run.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BeamView {
    pub(crate) eye: Vec3,
    pub(crate) now: Duration,
}

impl BeamRun {
    /// The beams it holds at most: past them, the oldest goes.
    const BEAMS: usize = 1024;

    /// No beam yet, in `groups` groups of textures.
    pub(crate) fn new(groups: usize) -> Self {
        Self {
            beams: VecDeque::with_capacity(Self::BEAMS),
            groups: vec![GroupQuads::default(); groups],
        }
    }

    /// Adds `beam`, the oldest gone once it holds `BEAMS`.
    pub(crate) fn add(&mut self, beam: Beam) {
        if self.beams.len() == Self::BEAMS {
            self.beams.pop_front();
        }
        self.beams.push_back(beam);
    }

    /// Drops each beam its time from its shot passed by `view`'s time, or whose start `place`
    /// gives no place of; ends each other at the place of the root it ends at, and one whose root
    /// is gone where it last stood, as `LaserUpdate::updateEndPos` keeps it; then writes each
    /// group's quads of its beams, of `plays`: of each, a strip of each of its layers from its
    /// start to its end, facing `view`'s eye at each, its layer's width across, two vertices an
    /// end, its texture's `u` 0 and 1 across and its `v` from 0 at its start to its tiles at its
    /// end, scrolled by its scroll a second since its shot, of its layer's color, opaque, as
    /// `W3DLaserDraw::doDrawModule` sets its lines (`SegLineRendererClass`'s
    /// `TILED_TEXTURE_MAP`).
    pub(crate) fn build(
        &mut self,
        plays: &[BeamPlay],
        view: BeamView,
        place: impl Fn(Entity) -> Option<Vec3>,
    ) {
        for group in &mut self.groups {
            group.positions.clear();
            group.uvs.clear();
            group.colors.clear();
            group.indices.clear();
        }
        self.beams.retain_mut(|beam| {
            let ends = beam.shot + plays[beam.play].time;
            if view.now >= ends || place(beam.from).is_none() {
                return false;
            }
            match beam.to.and_then(&place) {
                Some(end) => beam.end = end,
                None => beam.to = None,
            }
            true
        });
        for beam in &self.beams {
            let play = &plays[beam.play];
            let start = place(beam.from).expect("a beam held has its start");
            let since = view.now.saturating_sub(beam.shot).as_secs_f64();
            let scroll = (f64::from(play.scroll) * since).rem_euclid(1.0);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a fraction of 1 that a texture's coordinate holds"
            )]
            let scroll = scroll as f32;
            let group = &mut self.groups[play.group];
            for &layer in &play.layers {
                let ends = [(start, scroll), (beam.end, play.tiles + scroll)];
                Self::strip(group, ends, layer, view.eye);
            }
        }
    }

    /// Writes into `group` the strip of `layer` between `ends`, each its place and its `v`,
    /// facing `eye`.
    fn strip(group: &mut GroupQuads, ends: [(Vec3, f32); 2], layer: BeamLayerPlay, eye: Vec3) {
        let first = u32::try_from(group.positions.len()).expect("a group's vertices fit u32");
        let along = ends[1].0 - ends[0].0;
        let [red, green, blue] = layer.color;
        for (point, v) in ends {
            let side = along.cross(eye - point).normalize_or_zero() * (layer.width * 0.5);
            for (end, u) in [(point - side, 0.0), (point + side, 1.0)] {
                group.positions.push(end.to_array());
                group.uvs.push([u, v]);
                group.colors.push([red, green, blue, 1.0]);
            }
        }
        let [right, next_left, next_right] = [first + 1, first + 2, first + 3];
        group
            .indices
            .extend_from_slice(&[first, right, next_left, next_left, right, next_right]);
    }

    /// The quads of the group `group`, which its mesh takes and gives its last frame's for.
    pub(crate) fn group_mut(&mut self, group: usize) -> &mut GroupQuads {
        &mut self.groups[group]
    }
}

#[cfg(test)]
mod tests;
