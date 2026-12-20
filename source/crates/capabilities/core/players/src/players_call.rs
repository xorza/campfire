use bevy_ecs::query::{Has, QueryState};
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_script::{CallError, CallExtension, CallStart, Commit};

use crate::bot_plays::BotPlays;
use crate::held_at_start::HeldAtStart;
use crate::mode_plays::ModePlays;
use crate::out_of_play::OutOfPlay;
use crate::player::Player;
use crate::player_resources::PlayerResources;
use crate::players_world::PlayersWorld;

/// The players' part of a call: their resources as the call sees them, by player slot, none in a
/// match with no mode, and whether the call changed them, which commit before its effects apply, so
/// an effect that pays from them pays from what the call left; whether each player slot was held as
/// the match started, whether a bot plays it, whether each player is out of play and whether the
/// mode plays it. It reads the resources as each call begins, and the rest, whose changes a call's
/// effects make after it, as each batch begins, through one query of the players, each in the place
/// it held at the last read, so a call allocates none.
#[derive(Debug, Default)]
pub struct PlayersCall {
    /// The players, their resources, whether each player slot was held and whether each is out of
    /// play, made at the first call.
    players: Option<QueryState<PlayerParts>>,
    resources: Vec<PlayerResources>,
    held: Vec<bool>,
    bots: Vec<bool>,
    outs: Vec<bool>,
    played: Vec<bool>,
    written: bool,
}

/// The parts of a player the call reads.
type PlayerParts = (
    &'static Player,
    &'static PlayerResources,
    Has<HeldAtStart>,
    Has<BotPlays>,
    Has<OutOfPlay>,
    Has<ModePlays>,
);

impl PlayersCall {
    /// The resources of player `player_slot`, as the call changed them; `None` for a player the
    /// session lacks, or in a match with no mode.
    pub fn resources(&self, player_slot: PlayerSlot) -> Option<&PlayerResources> {
        self.resources.get(player_slot.index())
    }

    /// The resources of player `player_slot`, for the call to change; `None` for a player the
    /// session lacks, or in a match with no mode.
    pub fn resources_mut(&mut self, player_slot: PlayerSlot) -> Option<&mut PlayerResources> {
        self.written = true;
        self.resources.get_mut(player_slot.index())
    }

    /// Whether a player or a bot held `player_slot` as the match started; `None` for a player the
    /// session lacks, or in a match with no mode.
    pub fn is_held(&self, player_slot: PlayerSlot) -> Option<bool> {
        self.held.get(player_slot.index()).copied()
    }

    /// Whether a bot plays `player_slot`, as `BotPlays` marks it; `None` for a player the session
    /// lacks, or in a match with no mode.
    pub fn is_bot(&self, player_slot: PlayerSlot) -> Option<bool> {
        self.bots.get(player_slot.index()).copied()
    }

    /// Whether player `player_slot` is out of play, as the last tick's end derived it; `None` for a
    /// player the session lacks, or in a match with no mode.
    pub fn is_out(&self, player_slot: PlayerSlot) -> Option<bool> {
        self.outs.get(player_slot.index()).copied()
    }

    /// Whether the mode plays player `player_slot`, as `ModePlays` marks it; `None` for a player
    /// the session lacks, or in a match with no mode.
    pub fn is_played(&self, player_slot: PlayerSlot) -> Option<bool> {
        self.played.get(player_slot.index()).copied()
    }
}

impl PlayersCall {
    /// The players' query, made at the first read, its archetypes as `world` holds them.
    fn players(&mut self, world: &World) -> &QueryState<PlayerParts> {
        let players = self.players.get_or_insert_with(|| {
            QueryState::try_new(world).expect("the install registers every declared component")
        });
        players.update_archetypes(world);
        players
    }
}

impl CallExtension for PlayersCall {
    const COMMITS: Commit = Commit::BeforeEffects;

    /// Reads the holders, the bots, the outs and the players the mode plays, as the batch begins.
    fn begin_batch(&mut self, world: &World) {
        let mut held = std::mem::take(&mut self.held);
        let mut bots = std::mem::take(&mut self.bots);
        let mut outs = std::mem::take(&mut self.outs);
        let mut played = std::mem::take(&mut self.played);
        held.clear();
        bots.clear();
        outs.clear();
        played.clear();
        for (player, _, is_held, is_bot, out, is_played) in self.players(world).iter_manual(world) {
            let at = player.player_slot().index();
            if at >= held.len() {
                held.resize(at + 1, false);
                bots.resize(at + 1, false);
                outs.resize(at + 1, false);
                played.resize(at + 1, false);
            }
            held[at] = is_held;
            bots[at] = is_bot;
            outs[at] = out;
            played[at] = is_played;
        }
        self.held = held;
        self.bots = bots;
        self.outs = outs;
        self.played = played;
    }

    /// Reads the resources, which an earlier call's effects of the batch change.
    fn begin(&mut self, world: &World, _: &CallStart) -> Result<(), CallError> {
        self.written = false;
        let mut resources = std::mem::take(&mut self.resources);
        let (mut count, mut player_slots) = (0, 0);
        for (player, held, ..) in self.players(world).iter_manual(world) {
            let at = player.player_slot().index();
            if at >= resources.len() {
                resources.resize_with(at + 1, || PlayerResources::new(0));
            }
            resources[at].clone_from(held);
            count += 1;
            player_slots = player_slots.max(at + 1);
        }
        debug_assert_eq!(
            count, player_slots,
            "the players hold the player slots from the first on"
        );
        resources.truncate(count);
        self.resources = resources;
        Ok(())
    }

    fn commit(&mut self, world: &mut World) {
        if !self.written {
            return;
        }
        for (player_slot, resources) in (0..).map(PlayerSlot::new).zip(&self.resources) {
            let mut held = world
                .player_resources_mut(player_slot)
                .expect("a player the call read");
            if *held != *resources {
                held.clone_from(resources);
            }
        }
    }
}
