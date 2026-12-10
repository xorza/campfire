use std::f32::consts::FRAC_PI_2;

use bevy::camera::visibility::Visibility;
use bevy::camera::{Camera3d, Projection};
use bevy::ecs::bundle::Bundle;
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Allow, Changed, Has, Or, With, Without};
use bevy::ecs::system::{Commands, Local, Query, Res, Single};
use bevy::ecs::world::Ref;
use bevy::math::{Quat, Vec3};
use bevy::mesh::Mesh3d;
use bevy::pbr::MeshMaterial3d;
use bevy::transform::components::Transform;
use bevy::window::{PrimaryWindow, Window};
use campfire_actions::{ActionBook, ActionSlots, SlotCharges, SlotTimes};
use campfire_progression::{Learning, Points};
use campfire_sim::{SimTick, StableId, Unpredicted};
use campfire_stats::{Level, Pools};
use campfire_units::{Dead, Life};
use campfire_values::{Rank, Relation, Relations, Team};

use crate::hud::gauge::{Cooling, Gauge, GaugeKind, Layout, SlotPlace};
use crate::hud::marked_units::MarkedUnits;
use crate::hud::{Allegiance, HudPalette};
use crate::own_player::OwnPlayer;
use crate::pointer::Pointer;
use crate::view::drawing::{Drawing, DrawingOf};
use crate::view::look::UnitShape;
use crate::view::match_hud::MatchHud;
use crate::view::pixel_scale::PixelScale;

/// On the root of a unit's drawing, the client's own entity: its gauges are made, on their stand,
/// when it has any; and on the own avatar's, the rows of the ability slots they were made for.
#[derive(Component, Debug, Default)]
pub(super) struct Gauged {
    pub(super) stand: Option<GaugeParts>,
    pub(super) slots: Option<Vec<SlotRows>>,
}

/// A unit's stand and what stands on it: its bars, which a HUD that shows the selected units'
/// bars alone hides, and, of a unit with a life, the badge of its level and the icon of its
/// marked tag, which show whether or not it is selected, as Zero Hour's `Drawable::drawIconUI`
/// draws its icons (02-engine-core.md, A level shows its icon; 02-engine-core.md, A tag's mark
/// may show an icon).
#[derive(Debug, Clone, Copy)]
pub(super) struct GaugeParts {
    pub(super) stand: Entity,
    pub(super) bars: Entity,
    pub(super) badge: Option<Entity>,
    pub(super) icon: Option<Entity>,
}

/// Over a unit's drawing's top, the stand its gauges stand on, which turns to face the camera.
#[derive(Component, Debug)]
pub(super) struct GaugeStand;

/// On a stand, the parent of its unit's bars.
#[derive(Component, Debug)]
pub(super) struct GaugeBars;

/// A tag's icon on a unit's stand, shown while the unit holds a tag whose mark shows one.
#[derive(Component, Debug)]
pub(super) struct TagIconQuad;

/// The quad of a gauge that fills as its share grows, over the gauge's back.
#[derive(Component, Debug)]
pub(super) struct GaugeFill;

/// A level's badge on a unit's stand, shown at each level the HUD file gives an icon.
#[derive(Component, Debug)]
pub(super) struct LevelBadge;

/// The scratch `Gauged::add` builds each unit's gauges in.
#[derive(Debug, Default)]
pub(super) struct GaugeScratch {
    kinds: Vec<GaugeKind>,
    ranks: Vec<Ranked>,
    /// The own avatar's slots, as their rows show them.
    slots: Vec<SlotRows>,
}

/// What an ability slot's rows show of it: the count of ranks of an ability that ranks up, and
/// the most charges of one with charges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SlotRows {
    ranks: Option<u8>,
    charges: Option<u8>,
}

/// An ability slot whose ability ranks up, and its count of ranks.
#[derive(Debug, Clone, Copy)]
struct Ranked {
    slot: u8,
    ranks: u8,
}

/// The roots of the drawings of a shape with no gauges yet: the unit each draws, and its shape;
/// a projectile's drawing has none, and no gauges.
type Ungauged<'w, 's> =
    Query<'w, 's, (Entity, &'static DrawingOf, &'static UnitShape), Without<Gauged>>;

/// What the gauges read of a drawn unit as they are made: its team, its life, its other pools, and
/// its ability slots.
type Gaugeable<'w, 's> = Query<
    'w,
    's,
    (
        &'static Team,
        Option<&'static Life>,
        Option<&'static Pools>,
        Option<&'static ActionSlots>,
    ),
    Allow<Unpredicted>,
>;

/// The gauges of each drawing's root.
pub(super) type Roots<'w, 's> = Query<'w, 's, &'static Gauged>;

/// What the gauges show of each unit, and where they stand.
type Shown<'w, 's> = Query<
    'w,
    's,
    (
        &'static Drawing,
        Has<Dead>,
        (Option<&'static Life>, Option<&'static Pools>),
        (Option<&'static ActionSlots>, Option<&'static SlotTimes>),
        Option<&'static Points>,
        Option<&'static Level>,
    ),
    Allow<Unpredicted>,
>;

/// The drawn units whose gauges may show something else this frame, as what they show changed.
type Restated<'w, 's> = Query<
    'w,
    's,
    Entity,
    (
        With<Drawing>,
        Or<(
            Changed<Life>,
            Changed<Pools>,
            Changed<ActionSlots>,
            Changed<SlotTimes>,
            Changed<Points>,
            Changed<Level>,
            Added<Dead>,
        )>,
        Allow<Unpredicted>,
    ),
>;

/// The drawn units whose ability slots changed.
type Reslotted<'w, 's> = Query<
    'w,
    's,
    (&'static Drawing, &'static ActionSlots),
    (Changed<ActionSlots>, Allow<Unpredicted>),
>;

/// The drawings of the units whose team changed this frame.
type Resided<'w, 's> = Query<'w, 's, &'static Drawing, (Changed<Team>, Allow<Unpredicted>)>;

/// The units whose gauges are new this frame, by their drawings' roots.
pub(super) type NewlyGauged<'w, 's> = Query<'w, 's, &'static DrawingOf, Added<Gauged>>;

/// The camera's place and projection, which turn and scale the stands.
type Eye<'w, 's> = Single<
    'w,
    's,
    (Ref<'static, Transform>, Ref<'static, Projection>),
    (With<Camera3d>, Without<GaugeStand>),
>;

/// Each drawing's root that is gauged, with its unit.
type GaugedRoots<'w, 's> = Query<'w, 's, (&'static DrawingOf, Ref<'static, Gauged>)>;

/// The parents of the bars, by the gauges they hold.
pub(super) type Bars<'w, 's> = Query<'w, 's, &'static Children, With<GaugeBars>>;

/// The fill of each gauge: a drawn quad that no gauge holds.
type Fills<'w, 's> = Query<'w, 's, &'static mut Transform, With<GaugeFill>>;

impl Gauged {
    /// Takes the gauges of the drawing `root` down: its stand, and its mark of gauges.
    fn take_down(&self, root: Entity, commands: &mut Commands<'_, '_>) {
        if let Some(parts) = self.stand {
            commands.entity(parts.stand).despawn();
        }
        commands.entity(root).remove::<Self>();
    }

    /// Takes down the gauges of each drawing torn off its unit, as an aircraft's falls as a wreck
    /// of its own (02-engine-core.md, An aircraft's death falls as a wreck).
    pub(super) fn take_down_torn(
        mut torn: RemovedComponents<'_, '_, DrawingOf>,
        roots: Roots<'_, '_>,
        mut commands: Commands<'_, '_>,
    ) {
        for root in torn.read() {
            if let Ok(gauged) = roots.get(root) {
                gauged.take_down(root, &mut commands);
            }
        }
    }

    /// Takes the own avatar's gauges down when its ability slots change their rows, as an
    /// ability or an item joins or leaves them, or a rank gives charges, so `add` makes
    /// them again.
    pub(super) fn regauge(
        (learning, book): (Learning<'_>, Res<'_, ActionBook>),
        avatars: Reslotted<'_, '_>,
        roots: Roots<'_, '_>,
        mut scratch: Local<'_, GaugeScratch>,
        mut commands: Commands<'_, '_>,
    ) {
        for (drawing, slots) in &avatars {
            let Ok(gauged) = roots.get(drawing.root()) else {
                continue;
            };
            let Some(rows) = &gauged.slots else {
                continue;
            };
            scratch.read_slots(slots, &learning, &book);
            if scratch.slots == *rows {
                continue;
            }
            gauged.take_down(drawing.root(), &mut commands);
        }
    }

    /// Takes down the gauges of each unit whose team changed, and of every unit once the teams'
    /// relations change, so `add` makes them again in the colors of how the client's side
    /// regards each unit now.
    pub(super) fn reside(
        (moved, relations): (Resided<'_, '_>, Query<'_, '_, (), Changed<Relations>>),
        (gauged, roots): (Query<'_, '_, Entity, With<Self>>, Roots<'_, '_>),
        mut commands: Commands<'_, '_>,
    ) {
        let mut take_down = |root: Entity| {
            if let Ok(gauged) = roots.get(root) {
                gauged.take_down(root, &mut commands);
            }
        };
        if relations.is_empty() {
            for drawing in &moved {
                take_down(drawing.root());
            }
        } else {
            for root in &gauged {
                take_down(root);
            }
        }
    }

    /// Gives each drawn unit its gauges, once the client plays or watches, its side telling
    /// friend from foe: life for every unit with a life; for the own avatar, each other pool,
    /// then, when an ability ranks up, a row of learn marks, then a cooldown per ability slot,
    /// then the rank ticks of each ability that ranks up, then the charge ticks of each ability
    /// with charges. The gauges stand over the drawing's top, facing the camera, as children of
    /// its root.
    pub(super) fn add(
        (palette, hud): (Res<'_, HudPalette>, Option<Res<'_, MatchHud>>),
        (learning, book): (Learning<'_>, Res<'_, ActionBook>),
        own: OwnPlayer<'_, '_>,
        (roots, units): (Ungauged<'_, '_>, Gaugeable<'_, '_>),
        mut scratch: Local<'_, GaugeScratch>,
        mut commands: Commands<'_, '_>,
    ) {
        if own.side().is_none() {
            return;
        }
        let avatar = own.avatar().map(|avatar| avatar.entity);
        for (root, &DrawingOf(unit), shape) in &roots {
            let Ok((team, life, pools, slots)) = units.get(unit) else {
                continue;
            };
            let mine = Some(unit) == avatar;
            let allegiance = match own.relation_to(*team) {
                Some(Relation::Friendly) => Allegiance::Own,
                Some(Relation::Neutral | Relation::Hostile) | None => Allegiance::Other,
            };
            scratch.kinds.clear();
            if let Some(life) = life {
                scratch.kinds.push(GaugeKind::Life {
                    shown: Some(life.current()),
                });
            }
            let mut row = 1;
            if mine && let Some(pools) = pools {
                for pool in pools.ids() {
                    scratch.kinds.push(GaugeKind::Pool { pool, row });
                    row += 1;
                }
            }
            let rows = if mine && let Some(slots) = slots {
                scratch.read_slots(slots, &learning, &book);
                scratch.ability_rows(row);
                Some(scratch.slots.clone())
            } else {
                None
            };
            if scratch.kinds.is_empty() {
                commands.entity(root).insert(Self {
                    stand: None,
                    slots: rows,
                });
                continue;
            }
            let top = Vec3::Y * shape.height;
            let stand = commands
                .spawn((
                    GaugeStand,
                    Transform::from_translation(top),
                    Visibility::Inherited,
                ))
                .id();
            let bars = commands
                .spawn((GaugeBars, Transform::default(), Visibility::Inherited))
                .id();
            commands.entity(stand).add_child(bars);
            let badge = life.map(|_| {
                Self::on_stand(
                    &mut commands,
                    &palette,
                    stand,
                    (LevelBadge, Layout::badge()),
                )
            });
            let icon = (life.is_some() && hud.as_ref().is_some_and(|hud| hud.shows_tag_icons()))
                .then(|| {
                    let part = (TagIconQuad, Transform::default());
                    Self::on_stand(&mut commands, &palette, stand, part)
                });
            commands.entity(root).add_child(stand).insert(Self {
                stand: Some(GaugeParts {
                    stand,
                    bars,
                    badge,
                    icon,
                }),
                slots: rows,
            });
            for &kind in &scratch.kinds {
                let layout = kind.layout();
                let back = commands
                    .spawn((
                        Mesh3d(palette.quad.clone()),
                        MeshMaterial3d(palette.back.clone()),
                        layout.back(),
                    ))
                    .id();
                let fill = commands
                    .spawn((
                        GaugeFill,
                        Mesh3d(palette.quad.clone()),
                        MeshMaterial3d(palette.fill(kind, allegiance).clone()),
                        layout.fill(0.0),
                    ))
                    .id();
                let gauge = commands
                    .spawn((Gauge { kind, fill }, layout.place(), Visibility::Hidden))
                    .add_children(&[back, fill])
                    .id();
                commands.entity(bars).add_child(gauge);
            }
        }
    }

    /// Puts `part`, a quad hidden until its own system shows it, on `stand`.
    fn on_stand(
        commands: &mut Commands<'_, '_>,
        palette: &HudPalette,
        stand: Entity,
        part: impl Bundle,
    ) -> Entity {
        let quad = (
            Mesh3d(palette.quad.clone()),
            MeshMaterial3d(palette.back.clone()),
            Visibility::Hidden,
        );
        let part = commands.spawn((quad, part)).id();
        commands.entity(stand).add_child(part);
        part
    }

    /// Shows the bars of the units the HUD marks as selected and of the one under the cursor
    /// alone, and hides the others', their stands' badges and icons shown still
    /// (02-engine-core.md, Bars in screen space). Bars show or hide again only as the marked
    /// units or the pointed unit change, or as they are new.
    pub(super) fn show_selected(
        (marked, pointer): (Res<'_, MarkedUnits>, Pointer<'_, '_>),
        (roots, units): (
            GaugedRoots<'_, '_>,
            Query<'_, '_, &StableId, Allow<Unpredicted>>,
        ),
        mut shown_bars: Query<'_, '_, &mut Visibility, With<GaugeBars>>,
        mut pointed: Local<'_, Option<StableId>>,
    ) {
        let now = pointer.unit_under(&[]).map(|unit| unit.id);
        let changed = marked.is_changed() || now != *pointed;
        *pointed = now;
        for (&DrawingOf(unit), gauged) in &roots {
            if !changed && !gauged.is_changed() {
                continue;
            }
            let (Some(parts), Ok(&id)) = (gauged.stand, units.get(unit)) else {
                continue;
            };
            let shown = now == Some(id) || marked.contains(id);
            let visibility = if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if let Ok(mut bars) = shown_bars.get_mut(parts.bars) {
                bars.set_if_neq(visibility);
            }
        }
    }

    /// Turns each gauge stand to face the camera in the world, its up, the gauges' face, toward
    /// the camera's back, its right along the camera's, and scales it so one of its units is a
    /// pixel of the screen at its depth, as an RTS draws its bars (02-engine-core.md, Bars in
    /// screen space). A stand turns in its drawing's root, which turns as its unit faces, so its
    /// own turn takes the root's away. A stand changes again only as the camera, its projection or
    /// the window's height changes, its root moves, or it is new: a window changes as its cursor
    /// moves, which moves no stand.
    pub(super) fn face_camera(
        camera: Eye<'_, '_>,
        window: Single<'_, '_, &Window, With<PrimaryWindow>>,
        mut drawn_height: Local<'_, f32>,
        roots: Query<'_, '_, Ref<'_, Transform>, (Without<GaugeStand>, Without<Camera3d>)>,
        mut stands: Query<'_, '_, (&ChildOf, Ref<'_, GaugeStand>, &mut Transform)>,
    ) {
        let (eye, projection) = camera.into_inner();
        let facing = eye.rotation * Quat::from_rotation_x(FRAC_PI_2);
        let resized = *drawn_height != window.height();
        *drawn_height = window.height();
        let moved = eye.is_changed() || projection.is_changed() || resized;
        let pixels = PixelScale::of(*eye, &projection, window.height());
        for (&ChildOf(root), stand, mut place) in &mut stands {
            let Ok(root) = roots.get(root) else {
                continue;
            };
            if !moved && !root.is_changed() && !stand.is_added() {
                continue;
            }
            let rotation = root.rotation.inverse() * facing;
            let point = root.translation + root.rotation * place.translation;
            let scale = pixels.meters_at(point).map_or(place.scale, Vec3::splat);
            if place.rotation != rotation || place.scale != scale {
                place.rotation = rotation;
                place.scale = scale;
            }
        }
    }

    /// Sets the gauges' fills of each unit whose gauges may show something else, and of the own
    /// avatar, whose cooldowns fill with the ticks; hides the gauges of the dead, of unlearned
    /// abilities' cooldowns, and the learn marks of the abilities the unit may not learn now. A
    /// dead unit may learn, so its learn marks show.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each resource and query it reads"
    )]
    pub(super) fn fill(
        tick: Res<'_, SimTick>,
        own: OwnPlayer<'_, '_>,
        (learning, book): (Learning<'_>, Res<'_, ActionBook>),
        (restated, newly, gauged): (Restated<'_, '_>, NewlyGauged<'_, '_>, Roots<'_, '_>),
        mut revived: RemovedComponents<'_, '_, Dead>,
        units: Shown<'_, '_>,
        bars: Bars<'_, '_>,
        (mut gauges, mut fills): (Query<'_, '_, (&mut Gauge, &mut Visibility)>, Fills<'_, '_>),
        mut touched: Local<'_, Vec<Entity>>,
    ) {
        let avatar = own.avatar().map(|avatar| avatar.entity);
        touched.clear();
        let new = newly.iter().map(|&DrawingOf(unit)| unit);
        touched.extend(
            restated
                .iter()
                .chain(new)
                .chain(revived.read())
                .chain(avatar),
        );
        touched.sort_unstable();
        touched.dedup();
        let now = tick.start();
        for &unit in &*touched {
            let Ok((drawing, dead, (life, pools), (slots, times), points, level)) = units.get(unit)
            else {
                continue;
            };
            let parts = gauged
                .get(drawing.root())
                .ok()
                .and_then(|gauged| gauged.stand);
            let Some(Ok(children)) = parts.map(|parts| bars.get(parts.bars)) else {
                continue;
            };
            let mut gauges = gauges.iter_many_mut(children);
            while let Some(gauge) = gauges.fetch_next() {
                let Ok((mut gauge, mut visibility)) = gauge else {
                    continue;
                };
                let fill = |pool| {
                    let pools = pools?;
                    Some(Gauge::share(pools.current(pool)?, pools.max(pool)?))
                };
                let fraction =
                    match &mut gauge.kind {
                        GaugeKind::Life { .. } => {
                            life.map(|life| Gauge::share(life.current(), life.max()))
                        }
                        GaugeKind::Pool { pool, .. } => fill(*pool),
                        GaugeKind::Cooldown {
                            at: SlotPlace { slot, .. },
                            cooling,
                            ..
                        } => {
                            let learned = slots
                                .and_then(|slots| slots.slot(*slot))
                                .filter(|held| held.rank.is_some());
                            let time = learned.and(times).and_then(|times| times.slot(*slot));
                            time.map(|time| {
                                if cooling.is_none_or(|cooling| cooling.ready_at != time.ready_at) {
                                    *cooling = Some(Cooling {
                                        ready_at: time.ready_at,
                                        seen_at: now,
                                    });
                                }
                                cooling.map_or(1.0, |cooling| cooling.filled(now))
                            })
                        }
                        GaugeKind::Rank {
                            at: SlotPlace { slot, .. },
                            rank,
                            ..
                        } => slots.and_then(|slots| slots.slot(*slot)).map(|held| {
                            if Rank::count(held.rank) >= *rank {
                                1.0
                            } else {
                                0.0
                            }
                        }),
                        GaugeKind::Charge {
                            at: SlotPlace { slot, .. },
                            charge,
                            ..
                        } => {
                            let held = slots.and_then(|slots| slots.slot(*slot));
                            let rule = held.and_then(|held| held.charge_rule(&book));
                            let time = times.and_then(|times| times.slot(*slot));
                            time.zip(rule).map(|(time, rule)| {
                                // A slot that spent none yet holds every charge.
                                let charges = time.charges.unwrap_or_else(|| SlotCharges {
                                    count: rule.max.get(),
                                    next: now,
                                });
                                GaugeKind::charge_fill(*charge, charges, rule, now)
                            })
                        }
                        GaugeKind::Learnable {
                            at: SlotPlace { slot, .. },
                            ..
                        } => {
                            let held = slots.and_then(|slots| slots.slot(*slot));
                            let learnable = held.zip(points.zip(level)).is_some_and(
                                |(held, (&points, &level))| learning.learnable(held, points, level),
                            );
                            learnable.then_some(1.0)
                        }
                    };
                let learns = matches!(gauge.kind, GaugeKind::Learnable { .. });
                let shown = fraction.filter(|_| !dead || learns);
                visibility.set_if_neq(if shown.is_some() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
                if let (Some(fraction), Ok(mut fill)) = (shown, fills.get_mut(gauge.fill)) {
                    fill.set_if_neq(gauge.kind.layout().fill(fraction));
                }
            }
        }
    }
}

impl GaugeScratch {
    /// Reads the rows of each of `slots`, in order: its ranks as `learning` gives them, and its
    /// charges as `book` holds them.
    fn read_slots(&mut self, slots: &ActionSlots, learning: &Learning<'_>, book: &ActionBook) {
        self.slots.clear();
        self.slots.extend(slots.iter().map(|held| SlotRows {
            ranks: learning.ranks(held),
            charges: held.charge_rule(book).map(|rule| rule.max.get()),
        }));
    }

    /// The own avatar's ability rows from row `row`, for the slots `slots` holds in order: a learn
    /// mark over each ability that ranks up, when one does; a cooldown pip for each slot; the
    /// rank ticks of each ability that ranks up; and the charge ticks of each ability with
    /// charges.
    fn ability_rows(&mut self, mut row: u8) {
        let Self {
            kinds,
            ranks,
            slots,
        } = self;
        let of = u16::try_from(slots.len()).expect("a unit's slots fit u16");
        let at = |slot| SlotPlace { slot, of };
        let slots = slots.iter().copied();
        ranks.clear();
        ranks.extend((0..).zip(slots.clone()).filter_map(|(slot, held)| {
            Some(Ranked {
                slot,
                ranks: held.ranks?,
            })
        }));
        if !ranks.is_empty() {
            kinds.extend(ranks.iter().map(|ranked| GaugeKind::Learnable {
                at: at(ranked.slot),
                row,
            }));
            row += 1;
        }
        kinds.extend(
            (0..)
                .zip(slots.clone())
                .map(|(slot, _)| GaugeKind::Cooldown {
                    at: at(slot),
                    row,
                    cooling: None,
                }),
        );
        row += 1;
        for &Ranked { slot, ranks } in &*ranks {
            kinds.extend((1..=ranks).map(|rank| GaugeKind::Rank {
                at: at(slot),
                rank,
                ranks,
                row,
            }));
        }
        if !ranks.is_empty() {
            row += 1;
        }
        for (slot, held) in (0..).zip(slots) {
            let Some(max) = held.charges else {
                continue;
            };
            kinds.extend((1..=max).map(|charge| GaugeKind::Charge {
                at: at(slot),
                charge,
                max,
                row,
            }));
        }
    }
}

#[cfg(test)]
mod tests;
