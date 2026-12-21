use std::slice;

use bevy_ecs::component::Component;
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionSlots, SlotKind, SlotsMut, SlotsMutItem, TimedSlots};
use campfire_common::PlayerSlot;
use campfire_declarations::ById;
use campfire_geometry::Bounds;
use campfire_math::Num;
use campfire_players::{HeldOut, ModePlays, PlayersWorld};
use campfire_script::{Effect, EffectKind, Frame, ListPlace};
use campfire_sim::{SimTick, SimWorld, StableId};
use campfire_units::{PlayArea, SpawnAt, Spawner, UnitsWorld};
use campfire_values::{ActionId, Rank, Relation, Share, Team, UnitType};

use crate::bounty_share::BountyShare;
use crate::match_camera::{CameraChange, MatchCamera};
use crate::match_caption::MatchCaption;
use crate::match_cues::{Cue, MatchCues};
use crate::match_end::MatchResult;
use crate::match_fade::MatchFade;
use crate::match_mix::{MatchMix, MixPart};
use crate::match_music::MatchMusic;
use crate::match_stage::{MatchStage, StageChange, WreckTimes};
use crate::mode_call::ModeCall;
use crate::mode_sound_id::ModeSoundId;
use crate::mode_world::ModeWorldCrate;
use crate::save_asked::SaveAsked;
use crate::spawn_group::SpawnGroup;
use crate::tallies::Tallies;
use crate::tally_id::TallyId;
use crate::timer_id::TimerId;
use crate::timers::{TimerStart, Timers};

/// A change to the match that a mode call queued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ModeEffect {
    Timer(TimerStart),
    /// The end of every timer of the name that `script`, a place in the mode's list, set.
    CancelTimer {
        script: ListPlace,
        name: TimerId,
    },
    End(MatchResult),
    /// A unit the call spawns, owned by the player it names, if it names one, with the grants
    /// the call gave it, which its slots spawn with.
    SpawnUnit {
        at: SpawnAt,
        grants: Vec<SlotGrant>,
    },
    SpawnGroup(SpawnGroup),
    /// A grant to a unit that stands.
    Grant {
        id: StableId,
        grant: SlotGrant,
    },
    SetRelation {
        a: Team,
        b: Team,
        relation: Relation,
    },
    /// Holds `slot` out of play while `out`.
    SetOut {
        player_slot: PlayerSlot,
        out: bool,
    },
    /// The mode plays `player_slot` from now on.
    Play {
        player_slot: PlayerSlot,
    },
    /// Shows `player_slot`'s score at the match's end, or leaves it out.
    SetScoreShown {
        player_slot: PlayerSlot,
        shown: bool,
    },
    /// Whether `tally`, one the server counts, counts from now on.
    SetTallyCounting {
        tally: TallyId,
        counting: bool,
    },
    /// Sets `slot`'s bounty share, 0 or more, of a mode of a `[bounty]`.
    SetBountyShare {
        player_slot: PlayerSlot,
        share: Share,
    },
    /// Raises `slot`'s bounty share to `share` when it holds less, of a mode of a `[bounty]`.
    RaiseBountyShare {
        player_slot: PlayerSlot,
        share: Share,
    },
    /// A save, at the end of the tick.
    Save,
    /// `unit` taken out of the match as the tick ends, with no death.
    Remove {
        unit: StableId,
    },
    Cue(Cue),
    /// The volume of each play of `sound`, 0 or more, in place of its event's, its event's again
    /// for none.
    SoundVolume {
        sound: ModeSoundId,
        volume: Option<Num>,
    },
    /// Every sound's volume its event's again.
    ResetSoundVolumes,
    /// The volume `part` of the mix plays at times its own, 0 or more.
    PartVolume {
        part: MixPart,
        volume: Num,
    },
    /// Whether the announcer speaks.
    Announcer(bool),
    /// The match's music, in place of any.
    Music(MatchMusic),
    /// The match's caption, in place of any.
    Caption(MatchCaption),
    /// The match's fade, in place of any.
    Fade(MatchFade),
    /// A change of every player's camera.
    Camera(CameraChange),
    /// A change of how a scene stands on every player's screen.
    Stage(StageChange),
    /// How long the wrecks thrown from now on stay and sink, each its own times again for none.
    Wrecks(Option<WreckTimes>),
    /// The area the match plays in, within the map's bounds, in place of the one before.
    PlayArea(Bounds),
}

/// Actions a grant puts in one slot kind of a unit, after the slots of that kind it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SlotGrant {
    pub(crate) kind: SlotKind,
    /// The kind's first rank, which the actions take.
    pub(crate) rank: Option<Rank>,
    pub(crate) abilities: Vec<ActionId>,
}

impl SlotGrant {
    fn apply(&self, unit: &mut SlotsMutItem<'_, '_>) {
        unit.grant(self.kind, &self.abilities, self.rank);
    }

    fn add_to(&self, slots: ActionSlots) -> ActionSlots {
        slots.with_granted(self.kind, &self.abilities, self.rank)
    }
}

/// `slots` with each of `grants`, in order.
fn granted(slots: ActionSlots, grants: &[SlotGrant]) -> ActionSlots {
    grants
        .iter()
        .fold(slots, |slots, grant| grant.add_to(slots))
}

/// Puts `part` on the match's entity, in place of any of its type.
fn put_on_match(world: &mut World, part: impl Component) {
    let entity = world.match_entity();
    let entity = entity.expect("a match that started has its entity");
    world.entity_mut(entity).insert(part);
}

impl Effect for ModeEffect {
    const KIND: EffectKind = EffectKind::Change;

    /// Applies the effect, which a call of the mode's script queued, in the call's tick; a grant
    /// puts its abilities in its kind of a unit, after the slots of that kind it has, at the
    /// kind's first rank, and nothing for a unit that is gone. A spawned unit's grants make its
    /// slots before it spawns, so it spawns whole.
    fn apply(self, world: &mut World, frame: &mut Frame) {
        let now = frame.running().now;
        match self {
            Self::Timer(start) => (world.resource_mut::<Timers>().set(now, start))
                .expect("a call counts its timers against their bound"),
            Self::CancelTimer { script, name } => {
                world.resource_mut::<Timers>().cancel(script, name);
            }
            Self::End(result) => world.end_match(result),
            Self::SpawnUnit { at, grants } => {
                if grants.is_empty() {
                    Spawner::spawn(world, at, ());
                } else {
                    let book = world.get_resource::<ById<UnitType, ActionSlots>>();
                    let slots = book
                        .and_then(|book| book.get(at.unit_type))
                        .cloned()
                        .unwrap_or_else(|| ActionSlots::new([]));
                    let slots = granted(slots, &grants);
                    let slots = TimedSlots::spawned(slots, world.resource::<ActionBook>(), now);
                    Spawner::spawn(world, at, slots);
                }
            }
            Self::SpawnGroup(group) => group.spawn(world),
            Self::Grant { id, grant } => {
                let Some(entity) = world.entity_of(id) else {
                    return;
                };
                ModeCall::of_mut(frame).grant(id, grant.abilities.len());
                let mut unit = world.entity_mut(entity);
                if let Ok(mut held) = unit.get_components_mut::<SlotsMut>() {
                    grant.apply(&mut held);
                } else {
                    let granted = granted(ActionSlots::new([]), slice::from_ref(&grant));
                    unit.insert(TimedSlots::new(granted));
                }
            }
            Self::SetRelation { a, b, relation } => {
                let mut relations = world.relations_mut();
                // One it holds marks nothing changed, as a change is sent and builds vision anew.
                if relations.between(a, b) != relation {
                    relations.regard(a, b, relation);
                }
            }
            Self::SetScoreShown { player_slot, shown } => {
                (world.resource_mut::<Tallies>()).set_shown(player_slot, shown);
            }
            Self::SetTallyCounting { tally, counting } => {
                (world.resource_mut::<Tallies>()).set_counting(tally, counting);
            }
            Self::SetOut { player_slot, out } => {
                let player = world.player_entity(player_slot);
                let mut player = world.entity_mut(player.expect("every slot has its entity"));
                if out {
                    player.insert(HeldOut);
                } else {
                    player.remove::<HeldOut>();
                }
            }
            Self::Play { player_slot } => {
                let player = world.player_entity(player_slot);
                world
                    .entity_mut(player.expect("every slot has its entity"))
                    .insert(ModePlays);
            }
            Self::SetBountyShare { player_slot, share } => {
                let player = world
                    .player_entity(player_slot)
                    .expect("every slot has its entity");
                world.entity_mut(player).insert(BountyShare(share));
            }
            Self::RaiseBountyShare { player_slot, share } => {
                let player = world
                    .player_entity(player_slot)
                    .expect("every slot has its entity");
                let held = world.get::<BountyShare>(player);
                let held = held.expect("a player of a mode of a `[bounty]` holds a share");
                if share > held.0 {
                    world.entity_mut(player).insert(BountyShare(share));
                }
            }
            // The boundary that ends the call's tick, whatever the call counts its time from, as an
            // input's call counts from the tick's start; the match's start asks for its own.
            Self::Save => {
                let at = world.resource::<SimTick>().end();
                world.insert_resource(SaveAsked::new(at));
            }
            Self::Remove { unit } => {
                if let Some(entity) = world.entity_of(unit) {
                    world.end_life(entity, now);
                }
            }
            Self::Cue(cue) => MatchCues::of_match(world).give(cue, now),
            Self::SoundVolume { sound, volume } => {
                MatchMix::of_match(world).set_sound(sound, volume);
            }
            Self::ResetSoundVolumes => MatchMix::of_match(world).reset_sounds(),
            Self::PartVolume { part, volume } => {
                MatchMix::of_match(world).set_part(part, volume);
            }
            Self::Announcer(speaks) => MatchMix::of_match(world).set_announcer(speaks),
            Self::Music(music) => put_on_match(world, music),
            Self::Caption(caption) => put_on_match(world, caption),
            Self::Fade(fade) => put_on_match(world, fade),
            Self::Camera(change) => MatchCamera::give(world, change, now),
            Self::Stage(change) => MatchStage::turn(world, change),
            Self::Wrecks(times) => MatchStage::set_wrecks(world, times),
            Self::PlayArea(area) => PlayArea::set(world, area),
        }
    }
}
