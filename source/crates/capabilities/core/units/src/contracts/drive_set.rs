use campfire_values::{EngineTag, TagProperties, TagSet};

use crate::types::status_tags::StatusTags;

/// The locomotor a mover drives by: its own, its attack's or its way home's, as Zero Hour's jet
/// picks its `AttackLocomotorType` and its `ReturnForAmmoLocomotorType`: a contract the capability
/// that flies the unit turns as its status tags, and navigation and the stats read
/// (04-capabilities/navigation.md, A mover may drive by its sortie's locomotor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveSet {
    Normal,
    Attack,
    Home,
}

impl DriveSet {
    /// The engine tag of a unit that drives by its attack's locomotor.
    pub const ATTACK: EngineTag = EngineTag::new(17, "attack_drive", TagProperties::NONE);

    /// The engine tag of a unit that drives by its way home's locomotor.
    pub const HOME: EngineTag = EngineTag::new(18, "home_drive", TagProperties::NONE);

    /// The set the unit of `status` drives by: its attack's while it holds that tag, as the attack's
    /// wins in `JetAIUpdate::chooseLocomotorSet`, else its way home's while it holds that one.
    pub fn of(status: Option<&StatusTags>) -> Self {
        let tags = status.map_or(TagSet::NONE, |status| status.get());
        let holds = |tag: EngineTag| tags.contains(tag.tag());
        if holds(Self::ATTACK) {
            Self::Attack
        } else if holds(Self::HOME) {
            Self::Home
        } else {
            Self::Normal
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::on_wings::OnWings;

    #[test]
    fn the_attacks_set_wins_over_the_way_homes_and_no_tag_is_its_own() {
        let of = |tags: StatusTags| DriveSet::of(Some(&tags));
        assert_eq!(
            of(StatusTags::from([DriveSet::ATTACK, DriveSet::HOME])),
            DriveSet::Attack
        );
        assert_eq!(of(StatusTags::from([DriveSet::HOME])), DriveSet::Home);
        assert_eq!(of(StatusTags::from([OnWings::TAG])), DriveSet::Normal);
        assert_eq!(DriveSet::of(None), DriveSet::Normal);
    }
}
