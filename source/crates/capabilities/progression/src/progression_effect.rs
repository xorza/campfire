use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_declarations::BookWorld;
use campfire_math::Num;
use campfire_players::PlayersWorld;
use campfire_script::{Effect, EffectKind, Frame, View};
use campfire_sim::{SimWorld, StableId};
use campfire_stats::{Level, PlayerModifiers};
use campfire_values::{PerkId, TrackId};

use crate::barred_perk::PerkBar;
use crate::error::ProgressionRefusal;
use crate::experience_grant::ExperienceGrant;
use crate::learn_orders::{LearnOrders, PlayerLearns};
use crate::level_ups::LevelUps;
use crate::perk_book::PerkBook;
use crate::player_experience::PlayerExperience;
use crate::player_perks::PlayerPerks;
use crate::progression_call::ProgressionCall;
use crate::progression_column::ProgressionColumn;
use crate::tracks::track_book::TrackBook;

/// A change to units' or players' progress that a call queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProgressionEffect {
    /// Experience, not negative, on a track the unit has.
    AddXp {
        id: StableId,
        track: TrackId,
        amount: Num,
    },
    /// The experience for `levels` levels more, none past the last, on a track the unit has.
    AddLevels {
        id: StableId,
        track: TrackId,
        levels: u32,
    },
    /// The experience for `levels` levels more, none past the last, on a player track.
    AddPlayerLevels {
        player: PlayerSlot,
        track: TrackId,
        levels: u32,
    },
    /// The experience `player` needs to reach `level` on a player track, or its last below that,
    /// none for a player already there.
    RaisePlayerLevel {
        player: PlayerSlot,
        track: TrackId,
        level: Level,
    },
    /// The scale, not negative, of what deaths give `player` on its tracks
    /// (04-capabilities/progression.md, A player's gains may be scaled).
    ScalePlayerGains { player: PlayerSlot, scale: Num },
    /// The most a player track gives `player`: what `level`, or its last below that, needs
    /// (04-capabilities/progression.md, A player's level may be capped).
    CapPlayerLevel {
        player: PlayerSlot,
        track: TrackId,
        level: Level,
    },
    /// A perk of the mode for a player, with no point and no requirement.
    GrantPerk { player: PlayerSlot, perk: PerkId },
    /// A perk of the mode a player learns for its cost, as its order would; none when it may not.
    LearnPerk { player: PlayerSlot, perk: PerkId },
    /// `player` barred from learning a perk of the mode, or, of no bar, allowed again
    /// (04-capabilities/progression.md, A perk may be barred).
    BarPerk {
        player: PlayerSlot,
        perk: PerkId,
        bar: Option<PerkBar>,
    },
}

impl ProgressionEffect {
    /// Experience of `amount` to `id` on `track`, which `ctx.add_xp` and a listed `xp` queue
    /// alike: refused when it is negative, or when `view` holds no unit `id` with the track.
    pub(crate) fn add_xp(
        view: &View,
        id: StableId,
        track: TrackId,
        amount: Num,
    ) -> Result<Self, ProgressionRefusal> {
        if amount < Num::ZERO {
            return Err(ProgressionRefusal::NegativeXp);
        }
        if !ProgressionColumn::has(view, id, track) {
            return Err(ProgressionRefusal::NoTrack);
        }
        Ok(Self::AddXp { id, track, amount })
    }

    /// `levels` levels to `id` on `track`, which `ctx.add_levels` and a listed `xp` of levels
    /// queue alike: refused when `levels` is no count from 0 within a `u32`, or when `view` holds
    /// no unit `id` with the track.
    pub(crate) fn add_levels(
        view: &View,
        id: StableId,
        track: TrackId,
        levels: i64,
    ) -> Result<Self, ProgressionRefusal> {
        let levels = u32::try_from(levels).map_err(|_| ProgressionRefusal::Levels)?;
        if !ProgressionColumn::has(view, id, track) {
            return Err(ProgressionRefusal::NoTrack);
        }
        Ok(Self::AddLevels { id, track, levels })
    }

    /// `levels` levels to the player `player` on `track`, which `ctx.add_player_levels` queues:
    /// refused when `levels` is no count from 0 within a `u32`, or when `call` holds `track` of
    /// no player.
    pub(crate) fn add_player_levels(
        call: &ProgressionCall,
        player: PlayerSlot,
        track: TrackId,
        levels: i64,
    ) -> Result<Self, ProgressionRefusal> {
        let levels = u32::try_from(levels).map_err(|_| ProgressionRefusal::Levels)?;
        if !call.holds_track(track) {
            return Err(ProgressionRefusal::NoPlayerTrack);
        }
        Ok(Self::AddPlayerLevels {
            player,
            track,
            levels,
        })
    }

    /// `player` capped at `level` on `track`, which `ctx.cap_player_level` queues: refused when
    /// `level` is none from 1 within a `u32`, or when `call` holds `track` of no player.
    pub(crate) fn cap_player_level(
        call: &ProgressionCall,
        player: PlayerSlot,
        track: TrackId,
        level: i64,
    ) -> Result<Self, ProgressionRefusal> {
        let level = Self::player_level(call, track, level)?;
        Ok(Self::CapPlayerLevel {
            player,
            track,
            level,
        })
    }

    /// `player` raised to `level` on `track`, which `ctx.raise_player_level` queues: refused as
    /// `cap_player_level` refuses.
    pub(crate) fn raise_player_level(
        call: &ProgressionCall,
        player: PlayerSlot,
        track: TrackId,
        level: i64,
    ) -> Result<Self, ProgressionRefusal> {
        let level = Self::player_level(call, track, level)?;
        Ok(Self::RaisePlayerLevel {
            player,
            track,
            level,
        })
    }

    /// `player`'s gains from deaths scaled by `scale`, which `ctx.scale_player_xp` queues: refused
    /// when it is negative.
    pub(crate) fn scale_player_gains(
        player: PlayerSlot,
        scale: Num,
    ) -> Result<Self, ProgressionRefusal> {
        if scale < Num::ZERO {
            return Err(ProgressionRefusal::NegativeScale);
        }
        Ok(Self::ScalePlayerGains { player, scale })
    }

    /// `level` of `track`, a player track of `call`: a refusal for one none from 1 within a
    /// `u32`, or a track of no player.
    fn player_level(
        call: &ProgressionCall,
        track: TrackId,
        level: i64,
    ) -> Result<Level, ProgressionRefusal> {
        let level = u32::try_from(level).ok().and_then(Level::new);
        let level = level.ok_or(ProgressionRefusal::NoLevel)?;
        if !call.holds_track(track) {
            return Err(ProgressionRefusal::NoPlayerTrack);
        }
        Ok(level)
    }
}

impl Effect for ProgressionEffect {
    const KIND: EffectKind = EffectKind::Change;

    /// Applies the effect: experience, scaled as its track scales gains, or that of levels,
    /// unscaled, raises its track's level, and each level reached joins the tick's level-ups. A
    /// level reached on the `level` track gives the unit a point for each level, and raises the
    /// unit's level, which stats owns; a player's levels give it their points. A perk granted gives its player its modifier; one it has
    /// already changes nothing.
    fn apply(self, world: &mut World, _: &mut Frame) {
        match self {
            Self::AddXp { id, track, amount } => {
                let entity = world.entity_of(id).expect("a unit given experience exists");
                let gained = ExperienceGrant {
                    entity,
                    id,
                    track,
                    amount,
                };
                LevelUps::gain(world, gained);
            }
            Self::AddLevels { id, track, levels } => {
                let entity = world.entity_of(id).expect("a unit given levels exists");
                LevelUps::grant_levels(world, entity, id, track, levels);
            }
            Self::AddPlayerLevels {
                player,
                track,
                levels,
            } => {
                let entity = world
                    .player_entity(player)
                    .expect("a player of the session has its entity");
                let held = world
                    .get::<PlayerExperience>(entity)
                    .and_then(|held| held.get().get(track))
                    .expect("a player holds each player track");
                let book = world.resource::<TrackBook>();
                let amount = book.thresholds(track).raise(held.level, held.xp, levels);
                if amount > Num::ZERO {
                    LevelUps::grant_player(world, entity, track, amount);
                }
            }
            Self::RaisePlayerLevel {
                player,
                track,
                level,
            } => {
                let entity = world
                    .player_entity(player)
                    .expect("a player of the session has its entity");
                let held = world
                    .get::<PlayerExperience>(entity)
                    .and_then(|held| held.get().get(track))
                    .expect("a player holds each player track");
                let book = world.resource::<TrackBook>();
                let level = level.min(book.last_level(track));
                let levels = level.get().saturating_sub(held.level.get());
                let amount = book.thresholds(track).raise(held.level, held.xp, levels);
                if amount > Num::ZERO {
                    LevelUps::grant_player(world, entity, track, amount);
                }
            }
            Self::ScalePlayerGains { player, scale } => {
                let entity = world
                    .player_entity(player)
                    .expect("a player of the session has its entity");
                if let Some(mut held) = world.get_mut::<PlayerExperience>(entity) {
                    held.scale(scale);
                }
            }
            Self::CapPlayerLevel {
                player,
                track,
                level,
            } => {
                let level = level.min(world.resource::<TrackBook>().last_level(track));
                let entity = world
                    .player_entity(player)
                    .expect("a player of the session has its entity");
                world
                    .get_mut::<PlayerExperience>(entity)
                    .expect("a player of a mode of player tracks holds its experience")
                    .cap(track, level);
            }
            Self::GrantPerk { player, perk } => {
                let modifier = world.resource::<PerkBook>().modifier(perk);
                let entity = world
                    .player_entity(player)
                    .expect("a player of the session has its entity");
                let added = world
                    .get_mut::<PlayerPerks>(entity)
                    .expect("a player of a mode of perks holds its perks")
                    .add(perk);
                if added {
                    world
                        .get_mut::<PlayerModifiers>(entity)
                        .expect("a player holds its modifiers")
                        .add(modifier);
                }
            }
            Self::LearnPerk { player, perk } => {
                let entity = world
                    .player_entity(player)
                    .expect("a player of the session has its entity");
                world.with_book(|world, book: &PerkBook| {
                    let mut players = world.query::<PlayerLearns>();
                    let held = players
                        .get_mut(world, entity)
                        .expect("a player of a mode of perks holds its perks and modifiers");
                    LearnOrders::learn_perk(book, perk, held).ok();
                });
            }
            Self::BarPerk { player, perk, bar } => {
                let entity = world
                    .player_entity(player)
                    .expect("a player of the session has its entity");
                world
                    .get_mut::<PlayerPerks>(entity)
                    .expect("a player of a mode of perks holds its perks")
                    .set_bar(perk, bar);
            }
        }
    }
}
