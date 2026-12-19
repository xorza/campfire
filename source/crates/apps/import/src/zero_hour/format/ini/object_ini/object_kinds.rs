use campfire_common::NamedEnum;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{FlagSet, IniLine};

/// The kinds of an object's `KindOf` that the import reads, each by its bit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ObjectKinds(u128);

/// A kind of `KindOf` the import reads, by its name in lowercase: those that decide who draws an
/// object a map places (`GameLogic::startNewGame`), an optimized tree and a prop the client alone
/// draws, an object a build clears, which is fluff, the client's too, unless it is a fence, and a
/// wall a unit walks on top of, which the game spawns with the bridges; an object a player's score
/// counts, as made, as lost or killed, or both (04-capabilities/games.md, A player's tallies are
/// the mode's); a structure, which routes block when it is not small; an object that counts for a
/// multiplayer victory, which a structure of it keeps its player in the match by (09-zero-hour.md,
/// Defeat by the last building that counts); infantry, which a weapon may scatter more at; a
/// vehicle, which drives through a crowd as one that turns, not one that steps
/// (04-capabilities/navigation.md, A unit moves by its kind of motion); an aircraft, which a weapon
/// may prefer (04-capabilities/combat.md, An attack may prefer its targets); an immobile object, a
/// drone and one that cannot retaliate, which answer no ally's call (09-zero-hour.md, The import
/// converts what the choice and the answer read), and an object whose attack needs a line of sight,
/// which the immobile do not test (09-zero-hour.md, `ATTACK_NEEDS_LINE_OF_SIGHT` needs a clear
/// line); a hulk; an object a capture puts on the radar, one no capture takes, and one that makes
/// money, which a steal takes from (09-zero-hour.md, The import takes what a capture may target by
/// tags), and a power plant and an aircraft carrier, which a sabotage tells apart among the faction
/// structures (09-zero-hour.md, A sabotage is a cast that spends its unit), and a boat and a
/// transport, which a hijack passes over, a transport while it holds riders (09-zero-hour.md, A
/// hijack captures and spends its unit); the kinds a container's masks name, and a garrison that
/// holds riders until it dies (04-capabilities/interaction.md, A container says who rides); an
/// object its player's shortage of power disables (09-zero-hour.md, A disabled unit is the rules
/// package's); the faction structures, `KINDOFMASK_FS`, the base defense among them, which a human
/// player's idle unit takes as a target among structures; and a hero, a harvester, a unit select
/// all passes over and a command center, which the selection's keys take by, with the dozer
/// (09-zero-hour.md, The import tags what the keys select); and a salvager, a weapon salvager and
/// an armor salvager, which a salvage crate's drop and its cases test (09-zero-hour.md, A science a
/// crate tests is a tag); shrubbery, which a projectile may collide with; and a small and a
/// ballistic missile, which a weapon may shoot down (09-zero-hour.md, A projectile's kind is a
/// tag); and an unattackable object, which a demo trap ignores with a projectile (09-zero-hour.md,
/// A demo trap is a defense that spends its unit) and no attack targets (09-zero-hour.md, An
/// unattackable object is no target); and a mine and a demo trap, which an anti-mine weapon reaches
/// and a detector may detect alone (09-zero-hour.md, An anti-mine weapon reaches mines;
/// 04-capabilities/vision.md, A detector may detect mines alone); and a cliff jumper, which a
/// disguise passes over (04-capabilities/vision.md, A disguise is a look and a pass); and an object
/// a player may select, which a map's scripts count (campaign.md, A kind is a tag); and an object
/// that can attack, which a battle plan's members may be (09-zero-hour.md, A plan's bonuses are its
/// player's modifier); and a money hacker, which an Internet Center takes
/// (04-capabilities/interaction.md, A rider may work inside); and a parachute, which takes no
/// crate; and an object an EMP spares in the air, and one whose spawns are its weapons, which an
/// EMP disables though it is no vehicle (09-zero-hour.md, A leaflet's and a pulse's ends disable);
/// and an inert object, as a radiation field, which counts for no player's objects
/// (campaign.md, A player of no object is destroyed); and a hazard, which a cleanup scans for (09-zero-hour.md, An ambulance cleans what its scan
/// finds); and a bridge's tower, which a map draws as a prop (09-zero-hour.md, A landmark bridge
/// holds a deck and stands on its towers); and a dock whose model's dock bones go unread
/// (04-capabilities/production.md, A node's workers wait at its places); and a defensive wall,
/// whose fence is no line (09-zero-hour.md, A fence is a line); and a low overlappable object,
/// which a tread rides flat, as it rides infantry (09-zero-hour.md, The import says how each type
/// is ridden); and an object that collides with nothing, whose walker has no body (09-zero-hour.md,
/// An object of no collision walks of no body); and an object a helipad makes, whose jet's
/// ambient sound plays while it lives, as no jet's engines' does (09-zero-hour.md, A jet's
/// engines run while it moves or burns); and a tech building's base defense, which a sneak attack
/// of the skirmish AI avoids as it avoids a faction's (09-zero-hour.md, A power fires at what the
/// bot sees); and a tech building, which the skirmish AI lists (09-zero-hour.md, A tech building
/// near the base is the map's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, NamedEnum)]
pub(crate) enum ObjectKind {
    OptimizedTree,
    Prop,
    ClearedByBuild,
    WalkOnTopOfWall,
    Structure,
    MpCountForVictory,
    Infantry,
    Vehicle,
    Aircraft,
    Immobile,
    AttackNeedsLineOfSight,
    Drone,
    CannotRetaliate,
    Hulk,
    Capturable,
    ImmuneToCapture,
    CashGenerator,
    AircraftCarrier,
    Boat,
    Transport,
    HugeVehicle,
    Dozer,
    Parachutable,
    Parachute,
    Projectile,
    PortableStructure,
    #[name = "forceattackable"]
    ForceAttackable,
    NoGarrison,
    GarrisonableUntilDestroyed,
    Powered,
    FsFactory,
    FsPower,
    FsBaseDefense,
    FsTechnology,
    FsSupplyDropzone,
    FsSuperweapon,
    FsBlackMarket,
    FsSupplyCenter,
    FsStrategyCenter,
    FsFake,
    FsInternetCenter,
    FsAdvancedTech,
    FsBarracks,
    FsWarfactory,
    FsAirfield,
    Hero,
    Harvester,
    IgnoresSelectAll,
    #[name = "commandcenter"]
    CommandCenter,
    Salvager,
    WeaponSalvager,
    ArmorSalvager,
    Shrubbery,
    SmallMissile,
    BallisticMissile,
    Unattackable,
    Mine,
    Demotrap,
    Inert,
    CliffJumper,
    Selectable,
    CanAttack,
    MoneyHacker,
    EmpHardened,
    SpawnsAreTheWeapons,
    CleanupHazard,
    BridgeTower,
    IgnoreDockingBones,
    DefensiveWall,
    Score,
    ScoreCreate,
    ScoreDestroy,
    LowOverlappable,
    NoCollide,
    ProducedAtHelipad,
    TechBaseDefense,
    TechBuilding,
}

/// A mask of `KindOf` as a container's `AllowInsideKindOf` and `ForbidInsideKindOf` read it, and
/// whether it names a kind the import does not read, which no conversion can test.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct KindMask {
    pub(crate) kinds: ObjectKinds,
    pub(crate) unread: bool,
}

impl ObjectKinds {
    /// Every kind, as a container that refuses by its forbidden kinds alone takes them.
    pub(crate) const EVERY: Self = Self(u128::MAX);

    /// The faction structures, `KINDOFMASK_FS`.
    const FACTION: Self = Self::of(&[
        ObjectKind::FsFactory,
        ObjectKind::FsBaseDefense,
        ObjectKind::FsTechnology,
        ObjectKind::FsSupplyDropzone,
        ObjectKind::FsSuperweapon,
        ObjectKind::FsBlackMarket,
        ObjectKind::FsSupplyCenter,
        ObjectKind::FsStrategyCenter,
        ObjectKind::FsFake,
        ObjectKind::FsInternetCenter,
        ObjectKind::FsAdvancedTech,
        ObjectKind::FsBarracks,
        ObjectKind::FsWarfactory,
        ObjectKind::FsAirfield,
    ]);

    /// The kinds of `kinds`.
    pub(crate) const fn of(kinds: &[ObjectKind]) -> Self {
        let mut of = Self(0);
        let mut at = 0;
        while at < kinds.len() {
            of = of.with(kinds[at]);
            at += 1;
        }
        of
    }

    /// It with `kind`.
    pub(crate) const fn with(self, kind: ObjectKind) -> Self {
        Self(self.0 | Self::bit(kind))
    }

    /// Whether it holds `kind`.
    pub(crate) const fn holds(self, kind: ObjectKind) -> bool {
        self.0 & Self::bit(kind) != 0
    }

    /// Whether it holds any kind of `mask`, as `isAnyKindOf` tests it.
    pub(crate) const fn any_of(self, mask: Self) -> bool {
        self.0 & mask.0 != 0
    }

    /// It without `kind`.
    pub(crate) const fn without(mut self, kind: ObjectKind) -> Self {
        self.set_kind(kind, false);
        self
    }

    /// The kinds it and `other` both hold.
    pub(crate) const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Whether it holds a faction structure's kind, as `Object::isFactionStructure` tests it.
    pub(crate) const fn faction(self) -> bool {
        self.any_of(Self::FACTION)
    }

    /// Sets the kinds by a `KindOf` line's flags, as `BitFlags::parse` does; a kind the import
    /// does not read changes nothing.
    pub(crate) fn set_by(&mut self, at: &IniLine<'_>) -> Result<(), IniError> {
        at.set_flags(self)
    }

    const fn bit(kind: ObjectKind) -> u128 {
        1 << kind as u128
    }

    /// Sets or clears `kind`.
    const fn set_kind(&mut self, kind: ObjectKind, on: bool) {
        if on {
            self.0 |= Self::bit(kind);
        } else {
            self.0 &= !Self::bit(kind);
        }
    }
}

impl FlagSet for ObjectKinds {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        if let Some(kind) = ObjectKind::named(&name.to_ascii_lowercase()) {
            self.set_kind(kind, on);
        }
        true
    }
}

impl KindMask {
    /// The mask of no kind.
    pub(crate) const NONE: Self = Self::of(ObjectKinds(0));

    /// The mask of `kinds` alone.
    pub(crate) const fn of(kinds: ObjectKinds) -> Self {
        Self {
            kinds,
            unread: false,
        }
    }

    /// Sets the mask by a line's flags, as `KindOfMaskType::parseFromINI` does.
    pub(crate) fn set_by(&mut self, at: &IniLine<'_>) -> Result<(), IniError> {
        at.set_flags(self)
    }
}

impl FlagSet for KindMask {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        match ObjectKind::named(&name.to_ascii_lowercase()) {
            Some(kind) => self.kinds.set_kind(kind, on),
            None => self.unread |= on,
        }
        true
    }
}
