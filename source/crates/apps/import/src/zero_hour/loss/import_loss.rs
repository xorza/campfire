use std::fmt::{self, Display, Formatter};

use campfire_common::MapName;
use serde::{Deserialize, Serialize};

use crate::zero_hour::format::map::map_object::object_state::ObjectProperty;
use crate::zero_hour::loss::animation_drop_cause::AnimationDropCause;
use crate::zero_hour::loss::bone_drop_cause::BoneDropCause;
use crate::zero_hour::loss::bridge_drop_cause::BridgeDropCause;
use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
use crate::zero_hour::loss::contain_drop_cause::ContainDropCause;
use crate::zero_hour::loss::crate_drop_cause::CrateDropCause;
use crate::zero_hour::loss::decoy_drop_cause::DecoyDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::dropped_roads::DroppedRoads;
use crate::zero_hour::loss::dropped_states::DroppedStates;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::eject_drop_cause::EjectDropCause;
use crate::zero_hour::loss::heal_drop_cause::HealDropCause;
use crate::zero_hour::loss::hole_drop_cause::HoleDropCause;
use crate::zero_hour::loss::map_script_drop_cause::MapScriptDropCause;
use crate::zero_hour::loss::panel_drop_cause::PanelDropCause;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::loss::skipped_model::SkipReason;
use crate::zero_hour::loss::skipped_model::SkippedModel;
use crate::zero_hour::loss::skirmish_drop_cause::SkirmishDropCause;
use crate::zero_hour::loss::slave_drop_cause::SlaveDropCause;
use crate::zero_hour::loss::sound_drop_cause::SoundDropCause;
use crate::zero_hour::loss::stealth_drop_cause::StealthDropCause;
use crate::zero_hour::loss::supply_drop_cause::SupplyDropCause;
use crate::zero_hour::loss::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::loss::variation_drop_cause::VariationDropCause;
use crate::zero_hour::loss::weapon_drop_cause::WeaponDropCause;
use crate::zero_hour::loss::window_drop_cause::WindowDropCause;

/// What the import does not hold of the install as the original holds it, each with what it is
/// and why (09-zero-hour.md, Losses).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ImportLoss {
    /// A model the objects name that the package lacks.
    Model(SkippedModel),
    /// An animation a look names that the package lacks (09-zero-hour.md, An animation is a
    /// glTF file of its own).
    Animation(Dropped<AnimationDropCause>),
    /// A texture a model names that no archive holds, by the name the model gives, which it
    /// draws as the game's `MissingTexture`, its lit color tinted.
    Texture(String),
    /// Cells of a map whose terrain draws a tile of no texture, by their count.
    UntexturedCells { map: MapName, cells: usize },
    /// A map's weather of a number no weather holds, by the map's name, which falls nowhere
    /// (12-client.md, Weather falls about the camera).
    Weather(MapName),
    /// A map's sky whose five pictures are not squares of one size and one block format, by the
    /// map's name, which draws none (12-client.md, A map's sky is a cube of six pictures).
    Sky(MapName),
    /// The looks of objects of no unit type, which nothing draws, by their count, with each model,
    /// animation and texture no other look draws (09-zero-hour.md, A look is a unit type's).
    UnnamedLooks { looks: usize },
    /// A waypoint of a map past its bounds, by its name, which the import drops.
    Waypoint { map: MapName, waypoint: String },
    /// An area of a map's scripts of a point past its bounds or of edges that cross, by its name,
    /// which the import drops (09-zero-hour.md, An area is a marker of a region).
    Area { map: MapName, area: String },
    /// A map's path label that reads as a number, which the import drops from each waypoint, as a
    /// marker's text is no number.
    Label { map: MapName, label: String },
    /// A campaign of no mission, or of a mission whose map the import does not write, by its name
    /// and the map's path, which no button plays (campaign.md, A campaign is the shell's list of
    /// missions).
    Campaign {
        campaign: String,
        map: Option<String>,
    },
    /// A map's road segments of a type the import does not draw (09-zero-hour.md, A road's type is
    /// `Roads.ini`'s).
    Road { map: MapName, dropped: DroppedRoads },
    /// A map's drawn bridge, by its template, the import lays no deck of and does not draw
    /// (09-zero-hour.md, A drawn bridge is a map's deck and a map's model).
    Bridge {
        map: MapName,
        dropped: Dropped<BridgeDropCause>,
    },
    /// A map's drawn bridges, by their count, which stand as decks and no unit, so a force-fire at
    /// one fires at the ground beneath it (09-zero-hour.md, A drawn bridge is no unit).
    UnitlessBridges { map: MapName, bridges: usize },
    /// A command button the import does not convert (09-zero-hour.md, Every command set's
    /// trains and builds are imported).
    Button(Dropped<ButtonDropCause>),
    /// A supply module the import does not convert (09-zero-hour.md, A box is money).
    Supply(Dropped<SupplyDropCause>),
    /// An object's weapon sets and armor sets, or its propaganda tower, by the object's name, the
    /// import does not convert (09-zero-hour.md, Zero Hour's upgrade flags are tags and stats).
    Upgrade(Dropped<UpgradeDropCause>),
    /// An upgrade module of an object the import does not convert, by its object's name and its
    /// class, as the INI names it.
    UpgradeModule {
        object: String,
        class: String,
        cause: UpgradeDropCause,
    },
    /// A weapon the import does not convert (09-zero-hour.md, A weapon converts when it hits one
    /// target at once).
    Weapon(Dropped<WeaponDropCause>),
    /// An object whose body the import gives no life, by its name (09-zero-hour.md, Life is the
    /// original's).
    Unliving(String),
    /// An object whose body starts below its most life, by its name, which the engine starts
    /// full.
    Wounded(String),
    /// An object's `FireWeaponUpdate` of an `ExclusiveWeaponDelay`, by the object's name, whose
    /// pulse fires on while its object attacks (04-capabilities/combat.md, A type may fire at
    /// its place).
    Exclusive(String),
    /// An object's `FlammableUpdate` of a limit or a time of no number the engine holds, by the
    /// object's name, which flame sets aflame no more (04-capabilities/combat.md, A type answers
    /// the damage it takes).
    Unflammable(String),
    /// An object's `AssistedTargetingUpdate` of a clip the engine does not hold, of a type that
    /// switches its weapons too, or whose slot holds no weapon the import converts, by the object's
    /// name, which answers no call for help (04-capabilities/combat.md, An attack may ask
    /// for help).
    Unassisting(String),
    /// An object's `CleanupHazardUpdate` whose `ScanRange` is not its weapon's range, by the
    /// object's name, which scans as far as its weapon reaches (09-zero-hour.md, An ambulance
    /// cleans what its scan finds).
    CleanupReach(String),
    /// A weapon whose `PreferredAgainst` names a kind of no tag, by its name, which prefers no
    /// target (09-zero-hour.md, The import converts what the choice and the answer read).
    Unpreferred(String),
    /// A trainable object whose `ExperienceRequired` does not start at 0 and rise in each step,
    /// by its name, which gains no level (09-zero-hour.md, Veterancy is progression's data).
    Untrainable(String),
    /// An object's build variations the import converts otherwise than whole, by the parent's
    /// name, or a map's placement of a variation it converts otherwise than to its parent, by the
    /// variation's (09-zero-hour.md, A chassis converts to the parent of its file).
    Variation(Dropped<VariationDropCause>),
    /// The condition states of an object's draw module, or of its whole look, the import does not
    /// convert (09-zero-hour.md, A look's draws are its draw modules).
    States(DroppedStates),
    /// What a unit type reads of its model's bones, or the models it carries, by its object's
    /// name, the import does not convert (09-zero-hour.md, A fault of one object drops its part).
    Bones(Dropped<BoneDropCause>),
    /// A particle system, a part of one, or a nugget of an effect list, by the system's or the
    /// list's name, the import does not convert (09-zero-hour.md, Particles and effects).
    Effect(Dropped<EffectDropCause>),
    /// A command set's button, or a part of one, the panel does not show (09-zero-hour.md, The
    /// panel).
    Panel(Dropped<PanelDropCause>),
    /// A special power's button, by its name, the import converts to no cast (09-zero-hour.md, A
    /// power is a cast of its building).
    Power(Dropped<PowerDropCause>),
    /// An audio event, by its name, or a part of how the game plays it, the import does not
    /// convert (09-zero-hour.md, Sound).
    Sound(Dropped<SoundDropCause>),
    /// A name of the skirmish AI's data the import does not convert (09-zero-hour.md, A script
    /// keeps its parts and its parameters by type).
    Skirmish(Dropped<SkirmishDropCause>),
    /// A part of a map's scripts the mode does not run, by the map's name and the part's
    /// (09-zero-hour.md, A map's scripts run as its mode's).
    MapScript {
        map: MapName,
        dropped: Dropped<MapScriptDropCause>,
    },
    /// A property the units of a map are placed with that the import makes nothing of, by the
    /// map's name (campaign.md, A placed unit's state is its params).
    Placed {
        map: MapName,
        property: ObjectProperty,
    },
    /// An object's contain module, or a part of one, by the object's name, the import does not
    /// convert (09-zero-hour.md, Transports and garrisons).
    Contain(Dropped<ContainDropCause>),
    /// An object's heal module, by the object's name, the import does not convert (09-zero-hour.md,
    /// The import converts every heal of a unit).
    Heal(Dropped<HealDropCause>),
    /// An object's crate, or a part of one, or a crate template its death names, by the object's
    /// name, the import does not convert (09-zero-hour.md, A crate object is a pickup).
    Crate(Dropped<CrateDropCause>),
    /// An object's stealth or detection, by the object's name, the import does not convert
    /// (09-zero-hour.md, A `StealthUpdate` is a stealth).
    Stealth(Dropped<StealthDropCause>),
    /// An object's decoys, by the object's name, the import does not convert
    /// (04-capabilities/actions.md, A type may throw decoys).
    Decoys(Dropped<DecoyDropCause>),
    /// An object's pilot ejection, by the object's name, the import does not convert
    /// (09-zero-hour.md, An ejection is a death action).
    Eject(Dropped<EjectDropCause>),
    /// An object's hole, or a part of it, by the object's name, the import does not convert
    /// (09-zero-hour.md, A hole is its building's death).
    Hole(Dropped<HoleDropCause>),
    /// An object's `SlavedUpdate` or `UpgradeDie`, by the object's name, the import does not
    /// convert (09-zero-hour.md, A `SlavedUpdate` is a follow).
    Slave(Dropped<SlaveDropCause>),
    /// A window of a layout, or a part of one, by the window's name, the import does not convert
    /// (09-zero-hour.md, A layout converts what the client draws).
    Window(Dropped<WindowDropCause>),
    /// A playable template's beacon, by the template's name and the beacon's, other than the
    /// mode's one, which is the first playable template's, so its players place the mode's
    /// (04-capabilities/control.md, What beacons leave out, planned).
    Beacon { template: String, beacon: String },
    /// The flash of a selected object in its house's color, `SelectionFlashHouseColor`, which
    /// the import draws in the color its unit wears, short of the game's saturation, as a tint
    /// adds a share of a color and no offset (12-client.md, A selection flashes its units).
    HouseFlash,
}

/// What the loss is, then the part of the install it is of, and why.
impl Display for ImportLoss {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Model(skipped) => {
                let what = match skipped.reason {
                    SkipReason::Missing => "an object names a model no file of the install holds",
                    SkipReason::Emitter => {
                        "an object names a particle emitter, which the importer does not convert"
                    }
                    SkipReason::Aggregate => {
                        "a model's HLOD adds an aggregate, which the importer does not convert"
                    }
                };
                write!(f, "{what}: {}", skipped.name)
            }
            Self::Animation(animation) => {
                write!(f, "a look's animation is not imported: {animation}")
            }
            Self::Texture(texture) => write!(
                f,
                "a model names a texture no archive holds, and draws the game's MissingTexture: \
                 {texture}"
            ),
            Self::UnnamedLooks { looks } => write!(f, "{looks} looks of no unit type"),
            Self::UntexturedCells { map, cells } => write!(
                f,
                "a map's terrain draws cells of a tile with no texture: {map}, {cells} cells"
            ),
            Self::Weather(map) => {
                write!(f, "a map's weather holds a number no weather holds: {map}")
            }
            Self::Sky(map) => write!(
                f,
                "a map's sky is of pictures no cube holds, not five DDS squares alike: {map}"
            ),
            Self::Waypoint { map, waypoint } => write!(
                f,
                "a map's waypoint past its bounds is dropped: {map}, {waypoint}"
            ),
            Self::Area { map, area } => write!(
                f,
                "a map's area past its bounds or of crossed edges is dropped: {map}, {area}"
            ),
            Self::Placed { map, property } => write!(
                f,
                "a map's units are placed without a property of theirs: {map}, {property}"
            ),
            Self::Label { map, label } => write!(
                f,
                "a map's path label of a number is dropped: {map}, {label}"
            ),
            Self::Campaign { campaign, map } => write!(
                f,
                "a campaign of no mission, or of a map not imported, is not played: {campaign}, \
                 {}",
                map.as_deref().unwrap_or("no mission")
            ),
            Self::Road { map, dropped } => {
                write!(f, "a map's road segments are not drawn: {map}, {dropped}")
            }
            Self::Bridge { map, dropped } => {
                write!(f, "a map's drawn bridge lays no deck: {map}, {dropped}")
            }
            Self::UnitlessBridges { map, bridges } => {
                write!(f, "a map's drawn bridges are no unit: {map}, {bridges}")
            }
            Self::Button(button) => {
                write!(f, "a command button is not imported: {button}")
            }
            Self::Supply(supply) => {
                write!(f, "an object's supply is not imported: {supply}")
            }
            Self::Upgrade(object) => {
                write!(f, "an object's sets or tower are not imported: {object}")
            }
            Self::UpgradeModule {
                object,
                class,
                cause,
            } => write!(
                f,
                "an upgrade module is not imported: {object} {class} ({cause:?})"
            ),
            Self::Weapon(weapon) => {
                write!(f, "a weapon is not imported: {weapon}")
            }
            Self::Unliving(object) => {
                write!(
                    f,
                    "an object's body is none the import gives life: {object}"
                )
            }
            Self::Wounded(object) => write!(
                f,
                "an object's body starts below its most life, which the engine starts full: \
                 {object}"
            ),
            Self::Exclusive(object) => write!(
                f,
                "an object's pulse holds its fire after its own shots, which the engine's fires \
                 on: {object}"
            ),
            Self::Unflammable(object) => write!(
                f,
                "an object burns by a number the engine does not hold, so it does not burn: \
                 {object}"
            ),
            Self::Unassisting(object) => write!(
                f,
                "an object answers calls for help by a clip or a slot the engine does not hold, \
                 so it answers none: {object}"
            ),
            Self::CleanupReach(object) => write!(
                f,
                "an object's cleanup scans another reach than its weapon's, so it scans as far as \
                 its weapon reaches: {object}"
            ),
            Self::Unpreferred(weapon) => write!(
                f,
                "a weapon prefers a kind of no tag, which no unit is: {weapon}"
            ),
            Self::Untrainable(object) => write!(
                f,
                "a trainable object's experience levels do not rise from 0, so it gains no \
                 level: {object}"
            ),
            Self::Variation(variation) => {
                write!(
                    f,
                    "an object's build variations are not imported whole: {variation}"
                )
            }
            Self::States(states) => write!(
                f,
                "a look's condition states are not imported: {} ({:?}), {} states",
                states.object, states.cause, states.states
            ),
            Self::Bones(bones) => write!(f, "an object's bones are not imported: {bones}"),
            Self::Effect(effect) => write!(f, "an effect is not imported: {effect}"),
            Self::Panel(button) => write!(f, "a panel's button is not shown whole: {button}"),
            Self::Power(button) => write!(f, "a special power is not a cast: {button}"),
            Self::Sound(event) => write!(f, "a sound is not played whole: {event}"),
            Self::Skirmish(name) => write!(f, "a skirmish AI's name is not converted: {name}"),
            Self::MapScript { map, dropped } => {
                write!(f, "a map's script part is not run: {map}, {dropped}")
            }
            Self::Contain(contain) => {
                write!(
                    f,
                    "an object's contain module is not imported whole: {contain}"
                )
            }
            Self::Heal(heal) => write!(f, "an object's heal is not imported: {heal}"),
            Self::Crate(dropped) => write!(f, "a crate is not imported whole: {dropped}"),
            Self::Stealth(dropped) => {
                write!(
                    f,
                    "an object's stealth or detection is not imported: {dropped}"
                )
            }
            Self::Decoys(dropped) => write!(f, "an object's decoys are not imported: {dropped}"),
            Self::Eject(dropped) => {
                write!(f, "an object's pilot ejection is not imported: {dropped}")
            }
            Self::Hole(dropped) => write!(f, "an object's hole is not imported whole: {dropped}"),
            Self::Slave(dropped) => {
                write!(
                    f,
                    "an object's slave or upgrade death is not imported: {dropped}"
                )
            }
            Self::Window(dropped) => write!(f, "a window is not drawn whole: {dropped}"),
            Self::Beacon { template, beacon } => write!(
                f,
                "a faction's beacon is not the mode's, and its players place the mode's: \
                 {template}, {beacon}"
            ),
            Self::HouseFlash => f.write_str(
                "a selection flashes in the color its unit wears, unsaturated, not its house's \
                 saturated color",
            ),
        }
    }
}

/// Each loss that is a part's name and a cause, of its cause's kind.
macro_rules! dropped_losses {
    ($($loss:ident($cause:ty)),+ $(,)?) => {
        $(impl From<Dropped<$cause>> for ImportLoss {
            fn from(dropped: Dropped<$cause>) -> Self {
                Self::$loss(dropped)
            }
        })+
    };
}

dropped_losses!(
    Animation(AnimationDropCause),
    Button(ButtonDropCause),
    Supply(SupplyDropCause),
    Upgrade(UpgradeDropCause),
    Weapon(WeaponDropCause),
    Variation(VariationDropCause),
    Bones(BoneDropCause),
    Effect(EffectDropCause),
    Panel(PanelDropCause),
    Power(PowerDropCause),
    Sound(SoundDropCause),
    Skirmish(SkirmishDropCause),
    Contain(ContainDropCause),
    Heal(HealDropCause),
    Crate(CrateDropCause),
    Stealth(StealthDropCause),
    Decoys(DecoyDropCause),
    Eject(EjectDropCause),
    Hole(HoleDropCause),
    Slave(SlaveDropCause),
    Window(WindowDropCause),
);

impl From<SkippedModel> for ImportLoss {
    fn from(skipped: SkippedModel) -> Self {
        Self::Model(skipped)
    }
}

impl From<DroppedStates> for ImportLoss {
    fn from(states: DroppedStates) -> Self {
        Self::States(states)
    }
}
