use std::collections::BTreeMap;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, IniText};
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// The special powers of Zero Hour's `SpecialPower.ini` files, as `SpecialPowerStore` reads them,
/// by their names, of their case.
#[derive(Debug, Default)]
pub(crate) struct SpecialPowerIni {
    powers: BTreeMap<String, IniSpecialPower>,
}

/// What the import reads of a power: what it does, its `Enum`, and the superweapon EVA names it
/// as, of the same; the milliseconds it takes to be
/// ready again, `ReloadTime`, 0 by default; the science its player needs for it,
/// `RequiredScience`, none by default or of `NONE`; whether its player keeps one timer for
/// it, `SharedSyncedTimer`, no by default; whether every player sees its timer, `PublicTimer`, no
/// by default; the radius of the cursor that aims it, `RadiusCursorRadius`, 0 by default; and
/// whether its `Enum` lays cluster mines, `SPECIAL_CLUSTER_MINES` or `NUKE_SPECIAL_CLUSTER_MINES`,
/// which the skirmish AI lays at its own base's entrances
/// (`AISkirmishPlayer::computeSuperweaponTarget`).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniSpecialPower {
    pub(crate) kind: SpecialPowerKind,
    pub(crate) superweapon: Option<Superweapon>,
    pub(crate) reload_ms: u32,
    pub(crate) science: Option<String>,
    pub(crate) shared: bool,
    pub(crate) public: bool,
    pub(crate) cursor_radius: f32,
    pub(crate) mines: bool,
}

/// A power's `Enum`, of those whose effect a `SpecialAbilityUpdate` triggers that the import
/// converts (`SpecialAbilityUpdate::triggerAbilityEffect`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SpecialPowerKind {
    /// `SPECIAL_INFANTRY_CAPTURE_BUILDING` and `SPECIAL_BLACKLOTUS_CAPTURE_BUILDING`: its unit
    /// captures the building it targets.
    CaptureBuilding,
    /// `SPECIAL_HACKER_DISABLE_BUILDING`: its unit disables the building it targets.
    DisableBuilding,
    /// `SPECIAL_BLACKLOTUS_DISABLE_VEHICLE_HACK`: its unit disables the vehicle it targets.
    DisableVehicle,
    /// `SPECIAL_BLACKLOTUS_STEAL_CASH_HACK`: its unit steals money from the supply building it
    /// targets.
    StealCash,
    /// `SPECIAL_MISSILE_DEFENDER_LASER_GUIDED_MISSILES`: its unit attacks the vehicle it targets
    /// with its `SECONDARY_WEAPON` alone.
    LaserLock,
    /// `SPECIAL_REMOTE_CHARGES`: its unit places its special object on the building or the
    /// vehicle it targets, or, of no target, detonates those it placed.
    RemoteCharges,
    /// `SPECIAL_TIMED_CHARGES`: its unit places its special object on the building or the vehicle
    /// it targets.
    TimedCharges,
    /// `SPECIAL_TANKHUNTER_TNT_ATTACK`: its unit places its special object on the building or the
    /// ground vehicle it targets.
    TankHunterTnt,
    /// `SPECIAL_BOOBY_TRAP`: its unit places its special object on the allied or neutral building
    /// it targets.
    BoobyTrap,
    /// `SPECIAL_DISGUISE_AS_VEHICLE`: its unit disguises itself as the vehicle it targets.
    DisguiseAsVehicle,
    /// `SPECIAL_HELIX_NAPALM_BOMB`: its unit drops its special object, a bomb, from where it
    /// stands, near the point it targets.
    HelixNapalmBomb,
    /// Any other.
    #[default]
    Other,
}

/// The superweapon a power is to EVA, by its `Enum`, as `SpecialPowerModule::doSpecialPower`,
/// `Player::onStructureConstructionComplete` and `InGameUI` name its messages by it: each by the
/// name its messages end in, as `TheEvaMessageNames` spells them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Superweapon {
    ParticleCannon,
    Nuke,
    ScudStorm,
    GpsScrambler,
    SneakAttack,
}

impl Superweapon {
    /// Each power's `Enum` of a superweapon, by its name.
    const NAMED: [(&'static str, Option<Self>); 10] = [
        ("SPECIAL_PARTICLE_UPLINK_CANNON", Some(Self::ParticleCannon)),
        (
            "SUPW_SPECIAL_PARTICLE_UPLINK_CANNON",
            Some(Self::ParticleCannon),
        ),
        (
            "LAZR_SPECIAL_PARTICLE_UPLINK_CANNON",
            Some(Self::ParticleCannon),
        ),
        ("SPECIAL_NEUTRON_MISSILE", Some(Self::Nuke)),
        ("NUKE_SPECIAL_NEUTRON_MISSILE", Some(Self::Nuke)),
        ("SUPW_SPECIAL_NEUTRON_MISSILE", Some(Self::Nuke)),
        ("SPECIAL_SCUD_STORM", Some(Self::ScudStorm)),
        ("SPECIAL_GPS_SCRAMBLER", Some(Self::GpsScrambler)),
        ("SLTH_SPECIAL_GPS_SCRAMBLER", Some(Self::GpsScrambler)),
        ("SPECIAL_SNEAK_ATTACK", Some(Self::SneakAttack)),
    ];

    /// Each superweapon, in the order EVA's messages list them.
    pub(crate) const ALL: [Self; 5] = [
        Self::ParticleCannon,
        Self::Nuke,
        Self::ScudStorm,
        Self::GpsScrambler,
        Self::SneakAttack,
    ];

    /// The name its messages end in.
    pub(crate) const fn message(self) -> &'static str {
        match self {
            Self::ParticleCannon => "ParticleCannon",
            Self::Nuke => "Nuke",
            Self::ScudStorm => "ScudStorm",
            Self::GpsScrambler => "GPS_Scrambler",
            Self::SneakAttack => "Sneak_Attack",
        }
    }
}

impl SpecialPowerKind {
    /// Each kind the import converts by its names.
    const NAMED: [(&'static str, Self); 12] = [
        ("SPECIAL_INFANTRY_CAPTURE_BUILDING", Self::CaptureBuilding),
        ("SPECIAL_BLACKLOTUS_CAPTURE_BUILDING", Self::CaptureBuilding),
        ("SPECIAL_HACKER_DISABLE_BUILDING", Self::DisableBuilding),
        (
            "SPECIAL_BLACKLOTUS_DISABLE_VEHICLE_HACK",
            Self::DisableVehicle,
        ),
        ("SPECIAL_BLACKLOTUS_STEAL_CASH_HACK", Self::StealCash),
        (
            "SPECIAL_MISSILE_DEFENDER_LASER_GUIDED_MISSILES",
            Self::LaserLock,
        ),
        ("SPECIAL_REMOTE_CHARGES", Self::RemoteCharges),
        ("SPECIAL_TIMED_CHARGES", Self::TimedCharges),
        ("SPECIAL_TANKHUNTER_TNT_ATTACK", Self::TankHunterTnt),
        ("SPECIAL_BOOBY_TRAP", Self::BoobyTrap),
        ("SPECIAL_DISGUISE_AS_VEHICLE", Self::DisguiseAsVehicle),
        ("SPECIAL_HELIX_NAPALM_BOMB", Self::HelixNapalmBomb),
    ];

    /// The weapon slot it locks while its unit attacks its target, as `triggerAbilityEffect`
    /// locks `SECONDARY_WEAPON`; none for a kind that locks none.
    pub(crate) const fn locked(self) -> Option<WeaponSlot> {
        match self {
            Self::LaserLock => Some(WeaponSlot::Secondary),
            Self::CaptureBuilding
            | Self::DisableBuilding
            | Self::DisableVehicle
            | Self::StealCash
            | Self::RemoteCharges
            | Self::TimedCharges
            | Self::TankHunterTnt
            | Self::BoobyTrap
            | Self::DisguiseAsVehicle
            | Self::HelixNapalmBomb
            | Self::Other => None,
        }
    }
}

impl SpecialPowerIni {
    /// The `Enum`s of the powers that lay cluster mines.
    const MINES: [(&'static str, bool); 2] = [
        ("SPECIAL_CLUSTER_MINES", true),
        ("NUKE_SPECIAL_CLUSTER_MINES", true),
    ];

    /// Reads one INI file, adding its powers to those read before: a power read again keeps the
    /// fields it does not name.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes)
            .lines()
            .blocks(BlockKinds::One("specialpower"))
        {
            let block = block?;
            let power = self.powers.entry(block.name()?.to_owned()).or_default();
            for line in &block.fields {
                match line.word() {
                    "enum" => {
                        let named = &SpecialPowerKind::NAMED;
                        power.kind = line.listed_or(named, SpecialPowerKind::Other)?;
                        power.superweapon = line.listed_or(&Superweapon::NAMED, None)?;
                        power.mines = line.listed_or(&Self::MINES, false)?;
                    }
                    "reloadtime" => {
                        power.reload_ms = u32::try_from(line.int()?)
                            .map_err(|_| IniError::Range { line: line.number })?;
                    }
                    "requiredscience" => {
                        power.science = line.named()?.map(str::to_owned);
                    }
                    "sharedsyncedtimer" => power.shared = line.yes()?,
                    "publictimer" => power.public = line.yes()?,
                    "radiuscursorradius" => power.cursor_radius = line.real()?,
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// The power `name`, of its case; none for one no file defines.
    pub(crate) fn named(&self, name: &str) -> Option<&IniSpecialPower> {
        self.powers.get(name)
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// `Data\INI\SpecialPower.ini` of the fixture install: Emergency Repair.
    pub(crate) const SPECIAL_POWERS: &str = "SpecialPower SuperweaponEmergencyRepair\r
  Enum = SPECIAL_REPAIR_VEHICLES\r
  ReloadTime = 240000 ; in milliseconds\r
  RequiredScience = SCIENCE_EmergencyRepair1\r
  SharedSyncedTimer = Yes\r
  PublicTimer = No\r
  RadiusCursorRadius  = 100  \r
End\r
";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::special_power_ini::samples::SPECIAL_POWERS;

    #[test]
    fn a_power_takes_its_kind_reload_science_shared_and_public_timer_cursor_radius_and_mines() {
        let mut ini = SpecialPowerIni::default();
        ini.read(SPECIAL_POWERS.as_bytes()).unwrap();
        assert_eq!(
            ini.named("SuperweaponEmergencyRepair"),
            Some(&IniSpecialPower {
                kind: SpecialPowerKind::Other,
                superweapon: None,
                reload_ms: 240_000,
                science: Some("SCIENCE_EmergencyRepair1".to_owned()),
                shared: true,
                public: false,
                cursor_radius: 100.0,
                mines: false,
            })
        );
        ini.read(b"SpecialPower SuperweaponEmergencyRepair\n PublicTimer = Yes\nEnd\n")
            .unwrap();
        assert!(ini.named("SuperweaponEmergencyRepair").unwrap().public);
        ini.read(b"SpecialPower SuperweaponEmergencyRepair\n RequiredScience = NONE\nEnd\n")
            .unwrap();
        let power = ini.named("SuperweaponEmergencyRepair").unwrap();
        assert_eq!((power.reload_ms, &power.science), (240_000, &None));
        let captures = b"SpecialPower A\n Enum = SPECIAL_INFANTRY_CAPTURE_BUILDING\nEnd\n\
            SpecialPower B\n Enum = special_blacklotus_capture_building\nEnd\n";
        ini.read(captures).unwrap();
        let kind = |name| ini.named(name).unwrap().kind;
        assert_eq!(kind("A"), SpecialPowerKind::CaptureBuilding);
        assert_eq!(kind("B"), SpecialPowerKind::CaptureBuilding);
        // A superweapon's `Enum`, of any case and of each general's, names it; another none.
        let superweapons = b"SpecialPower C\n Enum = supw_special_neutron_missile\nEnd\n\
            SpecialPower D\n Enum = SLTH_SPECIAL_GPS_SCRAMBLER\nEnd\n";
        ini.read(superweapons).unwrap();
        let superweapon = |name| ini.named(name).unwrap().superweapon;
        assert_eq!(
            ["A", "C", "D"].map(superweapon),
            [
                None,
                Some(Superweapon::Nuke),
                Some(Superweapon::GpsScrambler)
            ]
        );
        assert_eq!(ini.named("C").unwrap().kind, SpecialPowerKind::Other);
        // Each general's cluster mines lay mines, of any case; a neutron missile none.
        let mines = b"SpecialPower E\n Enum = special_cluster_mines\nEnd\n\
            SpecialPower F\n Enum = NUKE_SPECIAL_CLUSTER_MINES\nEnd\n";
        ini.read(mines).unwrap();
        let mines = |name| ini.named(name).unwrap().mines;
        assert_eq!(["C", "E", "F"].map(mines), [false, true, true]);
        let wrong = b"SpecialPower A\n ReloadTime = -1\nEnd\n";
        assert_eq!(
            SpecialPowerIni::default().read(wrong),
            Err(IniError::Range { line: 2 })
        );
    }
}
