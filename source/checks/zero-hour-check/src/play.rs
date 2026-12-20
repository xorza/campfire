use std::fmt::{self, Display, Formatter};

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::pins::{
    ALLIANCE_MAP, DOCK_MAP, FENCE_MAP, LIGHTNING_MAP, MAP, MISSION_MAP, USA02_MAP, USA03_MAP,
    WALL_MAP,
};

/// A play of the check, by the name its command line gives it.
/// The golden file keys a play's work by the same name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Play {
    /// Player 1 trains, builds and fights the skirmish's bot.
    Skirmish,
    /// China's free truck delivers supply.
    Supply,
    /// America's Chinook delivers supply, and its Comanche falls to GLA's base; once Supply Lines
    /// comes, the Chinook delivers more.
    Helicopter,
    /// America's Raptor takes off, strikes, lands and reloads.
    Jet,
    /// America's Aurora strikes China's command center at its attack's speed and flies home
    /// sluggish, its Comanche lands at its airfield to heal, and China's Helix drops its napalm
    /// bomb.
    Aircraft,
    /// America learns the Paladin's science, and its war factory then trains one.
    Science,
    /// A Gattling Cannon kills a dozer.
    Gattling,
    /// A Patriot battery kills a dozer.
    Patriot,
    /// A Stinger site kills a dozer.
    Stinger,
    /// America's Patriot batteries stand disabled while its player is short of power, and stand
    /// again under a second power plant.
    Power,
    /// A Tank Hunter's missiles kill a dozer.
    Missile,
    /// America's Avenger, then its Paladin, shoots down China's Tank Hunter's missiles.
    Shield,
    /// America's Comanche chooses its weapons, its Crusaders answer a rocket buggy, and one fires
    /// from its turret as it drives.
    Combat,
    /// America's Crusaders scatter, walk a path, fire at the ground, move in formation with a
    /// Humvee and guard a point against GLA's Rebels.
    Orders,
    /// America's Chinook flies a Ranger and a Crusader across the map, its Ranger and Missile
    /// Defender fire from a Humvee, and its Crusaders destroy China's Troop Crawler of Red Guards.
    Transport,
    /// China's Red Guards leave their Troop Crawlers and walk into one, a Helix and an Overlord's
    /// bunker.
    Entry,
    /// America's dozer repairs its barracks, a power plant regenerates, a Crusader docks at the
    /// war factory, and the barracks and an ambulance heal a Ranger each.
    Repair,
    /// GLA's Rebels garrison a free building, outrange America's Ranger, and leave it as
    /// America's Crusaders shell it.
    Garrison,
    /// China's Red Guards fire at their horde's rate, and America's Ranger switches to its flash
    /// bang and back.
    Sets,
    /// GLA's Technical kills two of America's ambulances and takes their salvage crates, its weapon
    /// rising with each.
    Salvage,
    /// GLA's Jarmen Kell hides from America's Ranger until its Sentry Drone detects him.
    Stealth,
    /// America's Ranger captures an oil derrick once its barracks researches the capture, and the
    /// derrick pays America.
    Capture,
    /// GLA's barracks dies and leaves a hole, whose worker rebuilds it.
    Hole,
    /// China's Black Lotus steals money from America's supply center.
    Steal,
    /// China, at rank 3, learns the Cash Hack's first two sciences and hacks America's supply
    /// center, which its Black Lotus sees, of 2000.
    CashHack,
    /// GLA, at rank 3, learns its first Cash Bounty, and its base kills America's Ranger, whose
    /// death pays it 5 % of his cost.
    CashBounty,
    /// America's strategy center casts the CIA's intelligence once it reloads, and America sees
    /// what China's units see for its time.
    Spy,
    /// America's Avenger shoots player 2's Comanche with its turret's lasers.
    Avenger,
    /// GLA's worker walks into one tunnel network and out of another.
    Tunnel,
    /// GLA's worker gets its shoes, toggles its fake set, and builds a fake barracks, which
    /// becomes real.
    Worker,
    /// GLA's combat cycle fires its Rebel's gun, Jarmen Kell takes another's seat, and an empty
    /// one falls.
    Bike,
    /// GLA's Hijacker takes America's Crusader, which keeps America's Advanced Training.
    Hijack,
    /// America's Humvee turns veteran, its pilot ejects as it dies, and enters its Crusader.
    Pilot,
    /// China's Nuke Cannon unpacks to fire, and packs to walk on.
    Deploy,
    /// America's strategy center unpacks Bombardment, then changes to Hold the Line.
    Plan,
    /// America's supply drop zone takes a cargo plane's crates, and another an interval later.
    DropZone,
    /// America's Crusader buys a Battle drone, which follows it, welds it and fights beside it,
    /// frees it to buy another as it is shot down, and falls with it.
    Drone,
    /// GLA's Terrorist blows up America's Ranger, Colonel Burton's timed charge GLA's Radar Van,
    /// and GLA's Bomb Truck, disguised as America's Crusader, the Crusader.
    Demolitions,
    /// China's command center lays its mines, and America's Crusader sets one off.
    Mines,
    /// America's Crusader walks on toward GLA's worker behind a ridge until its line clears.
    Line,
    /// China's dozer builds a war factory on a slope, whose site flattens the ground under it, and
    /// two power plants three cells apart, between which its Battlemaster passes and round which
    /// its Overlord drives.
    Pathfinder,
    /// America's Crusader drives over GLA's Rebels and crushes them.
    Crush,
    /// America's Crusader drives across a chain-link fence's line, which it fells to one of the
    /// fence's sides, on Tournament Urban.
    Fence,
    /// China's Dragon Tank lays its fire wall within its weapon's range, then past it.
    FireWall,
    /// GLA's Toxin Tractor poisons and kills America's Ranger, and its Scud's toxin warhead leaves
    /// a field that kills another.
    Toxin,
    /// America's Particle Cannon waits its timer, the ticks its player stood short of power
    /// added, and fires at China's command center.
    Cannon,
    /// China's Nuclear Missile waits its timer, alike, and fires at America's command center.
    Nuke,
    /// GLA's Scud Storm waits its timer and fires at America's command center.
    ScudStorm,
    /// China, at rank 3, learns Frenzy and casts it at its Red Guard, whose damage rises for its
    /// time.
    Frenzy,
    /// GLA, at rank 5, learns the GPS Scrambler and casts it at its Rebel, which hides.
    Scrambler,
    /// GLA, at rank 5, learns the Rebel Ambush and casts it on open ground, where 4 Rebels spawn
    /// apart.
    Ambush,
    /// America learns the Spy Drone and casts it on open ground, where its drone spawns.
    SpyDrone,
    /// GLA, at rank 5, learns Sneak Attack and places its start on open ground, which becomes
    /// its tunnel.
    SneakAttack,
    /// China, at rank 3, learns the cluster mines and casts them on open ground, where its cargo
    /// plane's bomb lays 8 mines apart.
    ClusterMines,
    /// America, at rank 5, learns the Leaflet Drop and casts it at China's Red Guard, which its
    /// leaflets disable, while they spare China's supply center.
    LeafletDrop,
    /// China, at rank 5, learns the EMP Pulse and casts it at America's Crusader, which its pulse
    /// disables, while it spares America's Ranger.
    EmpPulse,
    /// America, at rank 5, learns the Spectre Gunship and casts it at China's Red Guard, which its
    /// gunship circles, its guns aimed for its orbit's time, then flies off.
    SpectreGunship,
    /// Two attackers from base starts.
    Base,
    /// China's attacker against GLA's builder from standard starts.
    Attack,
    /// China and America, allies, against two GLA players on Tournament Tundra.
    Alliance,
    /// The skirmish AI at each level builds its base on Tournament Tundra.
    SkirmishAi,
    /// GLA's hard skirmish AI keeps its tunnel guard in its tunnels, lets it out at America's
    /// tanks, and takes it back.
    TunnelGuard,
    /// America's Crusader fires at a fortress wall of Fallen Empire, which the map places
    /// indestructible.
    Wall,
    /// Tournament Desert's scripts set its supply docks' values as the match starts.
    Docks,
    /// Eastern Everglades' rain scripts set their sounds' volumes, then flash and thunder.
    Lightning,
    /// The USA's first mission starts each side as a player of its own team.
    Sides,
    /// The USA's first mission, at its easy level, plays from its intro to its victory.
    Usa01,
    /// The USA's second mission, at its easy level, plays from its intro to its victory.
    Usa02,
    /// The USA's third mission, at its easy level, plays from its intro to its victory.
    Usa03,
    /// A dozer drives from player 1's start to player 2's.
    Drive,
}

/// Its name on the command line, which names its probe's file.
impl Play {
    /// The map its match plays: the check's, but for the plays of more than two starts.
    pub(crate) const fn map(self) -> &'static str {
        match self {
            Self::Alliance | Self::SkirmishAi | Self::TunnelGuard => ALLIANCE_MAP,
            Self::Fence => FENCE_MAP,
            Self::Wall => WALL_MAP,
            Self::Docks => DOCK_MAP,
            Self::Lightning => LIGHTNING_MAP,
            Self::Sides | Self::Usa01 => MISSION_MAP,
            Self::Usa02 => USA02_MAP,
            Self::Usa03 => USA03_MAP,
            _ => MAP,
        }
    }
}

impl Display for Play {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let value = self.to_possible_value().expect("the check skips no play");
        f.write_str(value.get_name())
    }
}
