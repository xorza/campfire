use campfire_common::NamedEnum;

use crate::recipients::Recipients;

/// A group of a match's state that the rules send to clients as one: each kind has its own
/// audience, `audience`, so a state type of one kind goes to one set of clients. The order its
/// kinds are declared in is the one the session's terms keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, NamedEnum)]
pub enum DataKind {
    /// A unit's public state: its type, team, owner, place, body, level, death, destination, the
    /// action under way, its status tags, and a site and its progress.
    Unit,
    /// A unit's life pool.
    Life,
    /// A unit's other pools.
    Pools,
    /// A unit's modifiers, which an aura's carrier shows to the units it reaches.
    Modifiers,
    /// Each of a unit's action slots' ready tick, charges and toggle.
    Cooldowns,
    /// A unit's or a player's experience and points.
    Progression,
    /// A unit's inventory.
    Inventory,
    /// The match's public state, on the match's entity and each player's: the teams' relations,
    /// the match's end, the players' slots.
    Match,
    /// The mode's script state fields of `audience = "all"`, on the match's entity.
    ModeState,
    /// A player's resources, on its entity.
    Resources,
    /// A player's supply: what its units and queued trains use, and its cap; and its power, what
    /// its units give and take (04-capabilities/production.md, The count runs as each tick ends).
    Supply,
    /// A producer's train queue.
    Queues,
    /// The modifiers a player holds for its units, on its entity.
    PlayerModifiers,
    /// What only the owner's prediction reads: a unit's spawn point, route, progress,
    /// modifiers' clocks and respawn, and a spawner's living spawns.
    Prediction,
    /// A unit's script state fields of `audience = "owner"`.
    UnitStateOwner,
    /// A unit's script state fields of `audience = "team"`.
    UnitStateTeam,
    /// A unit's script state fields of `audience = "all"`.
    UnitStateAll,
    /// A player's script state fields of `audience = "owner"`, on its entity.
    PlayerStateOwner,
    /// A player's script state fields of `audience = "team"`, on its entity.
    PlayerStateTeam,
    /// A player's script state fields of `audience = "all"`, on its entity.
    PlayerStateAll,
    /// State no client receives.
    Server,
    /// The units a player's orders command, on its entity, which its prediction reads
    /// (10-replication-audiences.md, The commanded units are their player's prediction).
    Commanded,
    /// The cells a player's team sees and explored, on its entity, which its client draws as its
    /// fog (04-capabilities/vision.md, The server sends a team's cells to its player).
    Sight,
    /// The ready ticks of the actions whose cooldown a player keeps, on its entity, which its
    /// prediction reads (04-capabilities/actions.md, A power's cooldown may be its player's).
    PlayerCooldowns,
    /// A container's riders, in their order, which its panel lists (04-capabilities/interaction.md,
    /// A container keeps its riders in order).
    Riders,
    /// The public cooldowns of a player's units, on its entity, which every client shows
    /// (04-capabilities/actions.md, A cooldown may be public).
    PublicTimers,
    /// What a player may not order of its units, on its entity, which its prediction and its panel
    /// read (04-capabilities/actions.md, A player may be barred from an action).
    PlayerBars,
}

impl DataKind {
    /// Whether a client receives state of this kind.
    pub const fn is_sent(self) -> bool {
        !matches!(self, Self::Server)
    }

    /// Who beside the owner receives this kind unless the mode says (10-replication-audiences.md,
    /// Each kind has a default audience, and a mode may set it): every client that holds the entity
    /// for public state, the owner alone for its own; no one at all for the server's, which
    /// `is_sent` tells. Vision decides who holds a unit.
    pub const fn audience(self) -> Recipients {
        match self {
            Self::Unit
            | Self::Life
            | Self::Modifiers
            | Self::Match
            | Self::ModeState
            | Self::PlayerModifiers
            | Self::UnitStateAll
            | Self::PlayerStateAll
            | Self::PublicTimers => Recipients::ALL,
            Self::UnitStateTeam | Self::PlayerStateTeam => Recipients::ALLIES,
            Self::Pools
            | Self::Cooldowns
            | Self::Progression
            | Self::Inventory
            | Self::Resources
            | Self::Supply
            | Self::Queues
            | Self::Prediction
            | Self::UnitStateOwner
            | Self::PlayerStateOwner
            | Self::Server
            | Self::Commanded
            | Self::Sight
            | Self::PlayerCooldowns
            | Self::PlayerBars
            | Self::Riders => Recipients::NONE,
        }
    }

    /// The recipients a mode, or its host, may add to this kind's audience or take from it
    /// (10-replication-audiences.md, Each kind has a default audience, and a mode may set it); the
    /// others keep their place in `audience`. None for a kind vision alone decides, the owner's
    /// prediction, and the server's.
    pub const fn settable(self) -> Recipients {
        match self {
            Self::Life | Self::Modifiers | Self::PlayerModifiers | Self::ModeState => {
                Recipients::ENEMIES.union(Recipients::SPECTATORS)
            }
            Self::Pools
            | Self::Cooldowns
            | Self::PlayerCooldowns
            | Self::Progression
            | Self::Inventory
            | Self::Resources
            | Self::Supply
            | Self::Queues
            | Self::Riders => Recipients::ALL,
            Self::UnitStateOwner
            | Self::UnitStateTeam
            | Self::UnitStateAll
            | Self::PlayerStateOwner
            | Self::PlayerStateTeam
            | Self::PlayerStateAll => Recipients::SPECTATORS,
            Self::Unit
            | Self::Match
            | Self::Prediction
            | Self::Server
            | Self::Commanded
            | Self::Sight
            | Self::PlayerBars
            | Self::PublicTimers => Recipients::NONE,
        }
    }

    /// Whether the kind is a player's own state, on its entity, which its player's client
    /// receives whatever the audience says of others.
    pub const fn is_players(self) -> bool {
        match self {
            Self::Resources
            | Self::Supply
            | Self::PlayerModifiers
            | Self::Commanded
            | Self::Sight
            | Self::PlayerStateOwner
            | Self::PlayerStateTeam
            | Self::PlayerStateAll
            | Self::PlayerCooldowns
            | Self::PlayerBars
            | Self::PublicTimers => true,
            Self::Unit
            | Self::Life
            | Self::Pools
            | Self::Modifiers
            | Self::Cooldowns
            | Self::Progression
            | Self::Inventory
            | Self::Match
            | Self::ModeState
            | Self::Queues
            | Self::Prediction
            | Self::UnitStateOwner
            | Self::UnitStateTeam
            | Self::UnitStateAll
            | Self::Server
            | Self::Riders => false,
        }
    }

    /// Its place in `ALL`.
    pub const fn index(self) -> usize {
        self as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_place_and_its_name() {
        for (at, kind) in DataKind::ALL.into_iter().enumerate() {
            assert_eq!(kind.index(), at);
            assert_eq!(DataKind::named(kind.name()), Some(kind));
        }
        assert_eq!(DataKind::named("Pools"), None);
        assert_eq!(DataKind::named("unit_state"), None);
        // A kind the server keeps reaches no one, and no mode may send it.
        assert_eq!(DataKind::Server.audience(), Recipients::NONE);
        assert_eq!(DataKind::Server.settable(), Recipients::NONE);
        // A player's own kinds are those on its entity, its script state of every audience among
        // them; the match's public state, on each player's entity too, is no player's own.
        let players: Vec<DataKind> = DataKind::ALL
            .into_iter()
            .filter(|kind| kind.is_players())
            .collect();
        assert_eq!(
            players,
            [
                DataKind::Resources,
                DataKind::Supply,
                DataKind::PlayerModifiers,
                DataKind::PlayerStateOwner,
                DataKind::PlayerStateTeam,
                DataKind::PlayerStateAll,
                DataKind::Commanded,
                DataKind::Sight,
                DataKind::PlayerCooldowns,
                DataKind::PublicTimers,
                DataKind::PlayerBars,
            ]
        );
    }
}
