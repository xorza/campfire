use bevy::ecs::resource::Resource;
use campfire_client_files::ClientUnits;
use campfire_common::Ticks;
use campfire_names::MatchNames;
use campfire_units::TypeOriginBook;
use campfire_values::{ActionId, NameId, PackageIndex, PackagePath, UnitType};

use crate::view::dying::dying_play::{DyingPlay, TopplePlay};
use crate::view::effects::chassis_run::ChassisPlay;
use crate::view::effects::effect_book::{EffectBook, ListId, SoundId, SystemId};
use crate::view::effects::fall_run::FallPlay;
use crate::view::effects::wreck_run::WreckPlay;
use crate::view::float_num::FloatNum;

/// What the match's unit types and actions play, of the mode's own package's looks, each name
/// resolved once to the book's list or system (02-engine-core.md, An effect is the client's, from
/// the state it holds): each type's plays and each action's, dense by the type's and the action's
/// place among the match's, as the looks are, and the textures of the tracks, each once, by their
/// groups.
#[derive(Resource, Debug, Default)]
pub(crate) struct EffectPlays {
    types: Vec<Option<TypePlays>>,
    actions: Vec<Option<ActionPlays>>,
    track_textures: Vec<PackagePath>,
}

/// What a unit type plays: its death and its fall, how its drawing moves as it dies and as it is
/// felled, its treads and its chassis, and its projectile's end and trail, each if its look
/// gives one the book holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TypePlays {
    pub(crate) death: Option<DeathPlays>,
    pub(crate) fall: Option<FallPlay>,
    pub(crate) dying: Option<DyingPlay>,
    pub(crate) topple: Option<TopplePlay>,
    pub(crate) tread: Option<TreadPlay>,
    pub(crate) chassis: Option<ChassisPlay>,
    pub(crate) end: Option<ListId>,
    pub(crate) trail: Option<SystemId>,
}

/// What an action plays: its fire and its hit, and its fire's sound, each if its look gives one
/// the book holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ActionPlays {
    pub(crate) fire: Option<ListId>,
    pub(crate) hit: Option<ListId>,
    pub(crate) fire_sound: Option<SoundId>,
}

/// The lists a type's death plays, of those the book holds: as its unit dies, at the middle of its
/// keep, and as it goes (02-engine-core.md, A death plays its phases); and the wrecks each of those
/// phases throws, of each one list drawn at random (02-engine-core.md, A death names its wrecks by
/// phase); and the ticks its type keeps its dead, none until combat's part of the client gives
/// them, and in a mode of no combat.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct DeathPlays {
    pub(crate) start: Vec<ListId>,
    pub(crate) middle: Vec<ListId>,
    pub(crate) end: Vec<ListId>,
    pub(crate) wrecks: [Vec<Vec<WreckPlay>>; 3],
    pub(crate) kept: Option<Ticks>,
}

/// What a type's treads play (02-engine-core.md, A tread throws dust while it drives;
/// 02-engine-core.md, A tread lays track marks): their systems, of those the book holds, and their
/// track.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TreadPlay {
    pub(crate) systems: Vec<SystemId>,
    pub(crate) track: Option<TrackPlay>,
}

/// A tread's track: its texture's group, and its width in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TrackPlay {
    pub(crate) group: usize,
    pub(crate) width: f32,
}

/// What the plays are of: the effects' book, the mode's own package's looks, the match's types'
/// origins and its names.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlaySources<'a> {
    pub(crate) book: &'a EffectBook,
    pub(crate) looks: &'a ClientUnits,
    pub(crate) origins: &'a TypeOriginBook,
    pub(crate) names: &'a MatchNames,
}

impl EffectPlays {
    /// The plays of `sources`' looks, of its types and its actions, in its book; a name the book
    /// does not hold plays nothing, and a type or an action that plays nothing holds none.
    pub(crate) fn of(sources: PlaySources<'_>) -> Self {
        let PlaySources {
            book,
            looks,
            origins,
            names,
        } = sources;
        let mut plays = Self::default();
        for (unit_type, origin) in origins.iter() {
            if origin.package != PackageIndex::MODE {
                continue;
            }
            let Some(look) = looks.units().get(&*origin.name) else {
                continue;
            };
            let list = |name: &Option<_>| book.list_id(name.as_ref()?);
            let lists = |names: &[_]| names.iter().filter_map(|name| book.list_id(name)).collect();
            let throws = |lists| WreckPlay::lists(lists, PackageIndex::MODE);
            let wrecks = &look.death.wrecks;
            let death = DeathPlays {
                start: lists(&look.death.start),
                middle: lists(&look.death.middle),
                end: lists(&look.death.end),
                wrecks: [
                    throws(&wrecks.start),
                    throws(&wrecks.middle),
                    throws(&wrecks.end),
                ],
                kept: None,
            };
            let tread = TreadPlay {
                systems: (look.tread.systems.iter())
                    .filter_map(|name| book.id(name))
                    .collect(),
                track: look.tread.track.as_ref().map(|track| {
                    let textures = &mut plays.track_textures;
                    let group = textures
                        .iter()
                        .position(|texture| *texture == track.texture);
                    let group = group.unwrap_or_else(|| {
                        textures.push(track.texture.clone());
                        textures.len() - 1
                    });
                    TrackPlay {
                        group,
                        width: track.width.float(),
                    }
                }),
            };
            let of_type = TypePlays {
                death: (death != DeathPlays::default()).then_some(death),
                fall: (look.death.fall.as_ref()).map(|fall| FallPlay::of(fall, book)),
                dying: look.death.motion.as_ref().map(DyingPlay::of),
                topple: look.topple.as_ref().map(TopplePlay::of),
                tread: (tread != TreadPlay::default()).then_some(tread),
                chassis: look.chassis.as_ref().map(ChassisPlay::of),
                end: list(&look.end),
                trail: look.trail.as_ref().and_then(|name| book.id(name)),
            };
            Self::set(&mut plays.types, unit_type.index(), of_type);
        }
        for (name, look) in looks.actions() {
            let Some(action) = names.named::<ActionId>((PackageIndex::MODE, name.as_str())) else {
                continue;
            };
            let of_action = ActionPlays {
                fire: look.fire.as_ref().and_then(|name| book.list_id(name)),
                hit: look.hit.as_ref().and_then(|name| book.list_id(name)),
                fire_sound: (look.fire_sound.as_ref()).and_then(|name| book.sound_id(name)),
            };
            Self::set(&mut plays.actions, action.index(), of_action);
        }
        plays
    }

    /// Puts `plays` at `at` of `table`, which grows to hold it; plays of nothing leave none.
    fn set<P: Default + PartialEq>(table: &mut Vec<Option<P>>, at: usize, plays: P) {
        if plays == P::default() {
            return;
        }
        if table.len() <= at {
            table.resize_with(at + 1, || None);
        }
        table[at] = Some(plays);
    }

    /// What `unit_type` plays; none for a type that plays nothing.
    pub(crate) fn of_type(&self, unit_type: UnitType) -> Option<&TypePlays> {
        self.types.get(unit_type.index())?.as_ref()
    }

    /// What `action` plays; none for an action that plays nothing.
    pub(crate) fn of_action(&self, action: ActionId) -> Option<ActionPlays> {
        *self.actions.get(action.index())?
    }

    /// Each type's death plays, to give each the ticks its type keeps its dead.
    pub(crate) fn deaths_mut(&mut self) -> impl Iterator<Item = (UnitType, &mut DeathPlays)> {
        let types = self.types.iter_mut().enumerate();
        types.filter_map(|(at, plays)| Some((UnitType::at(at), plays.as_mut()?.death.as_mut()?)))
    }

    /// The textures of the tracks, each once, by their groups.
    pub(crate) fn track_textures(&self) -> &[PackagePath] {
        &self.track_textures
    }
}

#[cfg(test)]
mod tests;
