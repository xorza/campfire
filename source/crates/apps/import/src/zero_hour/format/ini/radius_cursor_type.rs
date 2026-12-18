/// A button's `RadiusCursorType`, of `TheRadiusCursorNames` past `NONE`, each the cursor of one
/// block of `InGameUI`'s, whose decal it draws as `InGameUI::setRadiusCursor` draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RadiusCursorType {
    AttackDamageArea,
    AttackScatterArea,
    AttackContinueArea,
    GuardArea,
    EmergencyRepair,
    FriendlySpecialPower,
    OffensiveSpecialPower,
    SuperweaponScatterArea,
    ParticleCannon,
    A10Strike,
    CarpetBomb,
    DaisyCutter,
    Paradrop,
    SpySatellite,
    SpectreGunship,
    HelixNapalmBomb,
    NuclearMissile,
    EmpPulse,
    ArtilleryBarrage,
    NapalmStrike,
    ClusterMines,
    ScudStorm,
    AnthraxBomb,
    Ambush,
    Radar,
    SpyDrone,
    Frenzy,
    ClearMines,
    Ambulance,
}

impl RadiusCursorType {
    /// Each type, its name in a button's `RadiusCursorType` and its block's in `InGameUI`, in
    /// lowercase, as `InGameUI`'s field parse table names it.
    const NAMES: [(Self, &'static str, &'static str); 29] = [
        (
            Self::AttackDamageArea,
            "attack_damage_area",
            "attackdamagearearadiuscursor",
        ),
        (
            Self::AttackScatterArea,
            "attack_scatter_area",
            "attackscatterarearadiuscursor",
        ),
        (
            Self::AttackContinueArea,
            "attack_continue_area",
            "attackcontinuearearadiuscursor",
        ),
        (Self::GuardArea, "guard_area", "guardarearadiuscursor"),
        (
            Self::EmergencyRepair,
            "emergency_repair",
            "emergencyrepairradiuscursor",
        ),
        (
            Self::FriendlySpecialPower,
            "friendly_specialpower",
            "friendlyspecialpowerradiuscursor",
        ),
        (
            Self::OffensiveSpecialPower,
            "offensive_specialpower",
            "offensivespecialpowerradiuscursor",
        ),
        (
            Self::SuperweaponScatterArea,
            "superweapon_scatter_area",
            "superweaponscatterarearadiuscursor",
        ),
        (
            Self::ParticleCannon,
            "particlecannon",
            "particlecannonradiuscursor",
        ),
        (Self::A10Strike, "a10strike", "a10strikeradiuscursor"),
        (Self::CarpetBomb, "carpetbomb", "carpetbombradiuscursor"),
        (Self::DaisyCutter, "daisycutter", "daisycutterradiuscursor"),
        (Self::Paradrop, "paradrop", "paradropradiuscursor"),
        (
            Self::SpySatellite,
            "spysatellite",
            "spysatelliteradiuscursor",
        ),
        (
            Self::SpectreGunship,
            "spectregunship",
            "spectregunshipradiuscursor",
        ),
        (
            Self::HelixNapalmBomb,
            "helix_napalm_bomb",
            "helixnapalmbombradiuscursor",
        ),
        (
            Self::NuclearMissile,
            "nuclearmissile",
            "nuclearmissileradiuscursor",
        ),
        (Self::EmpPulse, "emppulse", "emppulseradiuscursor"),
        (
            Self::ArtilleryBarrage,
            "artillerybarrage",
            "artilleryradiuscursor",
        ),
        (
            Self::NapalmStrike,
            "napalmstrike",
            "napalmstrikeradiuscursor",
        ),
        (
            Self::ClusterMines,
            "clustermines",
            "clusterminesradiuscursor",
        ),
        (Self::ScudStorm, "scudstorm", "scudstormradiuscursor"),
        (Self::AnthraxBomb, "anthraxbomb", "anthraxbombradiuscursor"),
        (Self::Ambush, "ambush", "ambushradiuscursor"),
        (Self::Radar, "radar", "radarradiuscursor"),
        (Self::SpyDrone, "spydrone", "spydroneradiuscursor"),
        (Self::Frenzy, "frenzy", "frenzyradiuscursor"),
        (Self::ClearMines, "clearmines", "clearminesradiuscursor"),
        (Self::Ambulance, "ambulance", "ambulanceradiuscursor"),
    ];

    /// The type a button's `RadiusCursorType` of `name` names, in either case; none for `NONE`
    /// or a name of no type.
    pub(crate) fn of_button(name: &str) -> Option<Self> {
        let named = Self::NAMES
            .iter()
            .find(|(_, button, _)| button.eq_ignore_ascii_case(name));
        named.map(|&(kind, ..)| kind)
    }

    /// The type whose block in `InGameUI` heads with `word`, in lowercase; none for a word of
    /// no type's block.
    pub(crate) fn of_block(word: &str) -> Option<Self> {
        let named = Self::NAMES.iter().find(|&&(_, _, block)| block == word);
        named.map(|&(kind, ..)| kind)
    }

    /// Its block's name in `InGameUI`, in lowercase.
    pub(crate) fn block(self) -> &'static str {
        let named = Self::NAMES.iter().find(|&&(kind, ..)| kind == self);
        named.expect("every type is named").2
    }

    /// Whether `InGameUI::setRadiusCursor` sizes it by its button's power's
    /// `RadiusCursorRadius`; the others size by a weapon or a guard.
    pub(crate) const fn sizes_by_power(self) -> bool {
        !matches!(
            self,
            Self::AttackDamageArea
                | Self::AttackScatterArea
                | Self::AttackContinueArea
                | Self::GuardArea
                | Self::ClearMines
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_type_is_named_by_its_button_and_its_block() {
        // Each type's names find it, and no two types share a name.
        for (kind, button, block) in RadiusCursorType::NAMES {
            assert_eq!(RadiusCursorType::of_button(button), Some(kind));
            assert_eq!(RadiusCursorType::of_block(block), Some(kind));
            assert_eq!(kind.block(), block);
        }
        // A button's name reads in either case; `NONE` names no type, nor does a block's name
        // read as a button's.
        let artillery = RadiusCursorType::of_button("ARTILLERYBARRAGE");
        assert_eq!(artillery, Some(RadiusCursorType::ArtilleryBarrage));
        assert_eq!(RadiusCursorType::of_button("NONE"), None);
        assert_eq!(RadiusCursorType::of_button("artilleryradiuscursor"), None);
        assert_eq!(
            RadiusCursorType::of_block("artilleryradiuscursor"),
            artillery
        );
        // A guard, a weapon's area and a mine clearing size by no power; a power's cursor does.
        assert!(!RadiusCursorType::GuardArea.sizes_by_power());
        assert!(!RadiusCursorType::ClearMines.sizes_by_power());
        assert!(RadiusCursorType::ScudStorm.sizes_by_power());
        assert!(RadiusCursorType::Ambulance.sizes_by_power());
    }
}
