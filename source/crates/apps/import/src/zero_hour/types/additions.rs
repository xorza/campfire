use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::collections::btree_map::{Iter, IterMut};

use campfire_airfields::AirfieldData;
use campfire_combat::{AssistsData, BarrelsData, DefenseData, MineData, PulseData, ResponseData};
use campfire_common::DeclaredName;
use campfire_interaction::{EnterData, PickupData, RidesData, TypeUsesData};
use campfire_math::Distance;
use campfire_production::{
    DockData, DriveData, DrivenData, DropOffData, FollowData, NodeData, ProductionData,
    RebuildData, RepairData, SellData, SpawnsData, TypeLimitData,
};
use campfire_progression::{ExperienceData, TypeTracksData};
use campfire_projectiles::DecoysData;
use campfire_stats::{UpgradeData, UpgradesData};
use campfire_vision::{SpyData, StealthData};

use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::types::airfield_bones::AirfieldBones;
use crate::zero_hour::types::area_write::AreaWrite;
use crate::zero_hour::types::carried_look::CarriedLook;
use crate::zero_hour::types::exit_bones::ExitBones;
use crate::zero_hour::types::model_bones::ModelBones;

/// What the import's stages give each unit type beside the fields its object gives, by the
/// type's name: each stage sets its own as it runs, a later stage reads an earlier one's, and the
/// units' file writes each type's with its own fields (09-zero-hour.md, The stages give a type's
/// sections to one store).
#[derive(Debug, Default)]
pub(crate) struct Additions {
    types: BTreeMap<TypeName, TypeAdditions>,
}

/// What the stages give one unit type: the actions of its slot kinds `weapon`, in its starting
/// weapon set's order, and `command`, in its command set's order, its gather last; its
/// `production` section when it trains; its `sell` when its command set sells it; its `node` when
/// it is a dock and its `drop_off` when it is a supply center; and its `upgrades`
/// (09-zero-hour.md, Every command set's trains and builds are imported; 09-zero-hour.md, A weapon
/// converts when it hits one target at once; 09-zero-hour.md, A box is money;
/// 04-capabilities/stats.md, A unit type takes modifiers by upgrades).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TypeAdditions {
    pub(crate) weapons: Vec<DeclaredName>,
    /// The weapons of each of its weapon sets' slots, `PRIMARY` first, which its turret carries
    /// by.
    pub(crate) weapon_slots: Vec<Vec<DeclaredName>>,
    pub(crate) commands: Vec<DeclaredName>,
    /// Those of its commands no player may order until a script allows it, as a map's script adds
    /// their buttons (campaign.md, An added button waits barred).
    pub(crate) barred: Vec<DeclaredName>,
    pub(crate) production: Option<ProductionData>,
    pub(crate) sell: Option<SellData>,
    /// The `repair` of a dozer or a worker (04-capabilities/production.md, Repair is a builder's
    /// own).
    pub(crate) repair: Option<RepairData>,
    /// The `follow` of a slave (09-zero-hour.md, A `SlavedUpdate` is a follow).
    pub(crate) follow: Option<FollowData>,
    /// The `drive` of a cannon's building and the `driven` of its beam
    /// (04-capabilities/production.md, A tied unit may be driven).
    pub(crate) drive: Option<DriveData>,
    pub(crate) driven: Option<DrivenData>,
    /// The `dock` of a repair dock (04-capabilities/production.md, A dock mends one unit at a
    /// time).
    pub(crate) repair_dock: Option<DockData>,
    /// The `rebuild` of a hole (04-capabilities/production.md, A hole rebuilds its building).
    pub(crate) rebuild: Option<RebuildData>,
    pub(crate) airfield: Option<AirfieldData>,
    pub(crate) node: Option<NodeData>,
    pub(crate) drop_off: Option<DropOffData>,
    pub(crate) spawns: Option<SpawnsData>,
    pub(crate) upgrades: Option<UpgradesData>,
    pub(crate) barrels: Option<BarrelsData>,
    /// The bones its turret reads of its model.
    pub(crate) bones: Option<ModelBones>,
    /// What production reads of its model, on the ground in its object's frame, the game's axes:
    /// its helipad, its airfield's places and runways, and the point where a gatherer docks at it
    /// (04-capabilities/production.md, A dock has its point).
    pub(crate) helipad: Option<[f32; 2]>,
    pub(crate) airfield_bones: Option<AirfieldBones>,
    pub(crate) dock: Option<[f32; 2]>,
    /// The points a gatherer enters its dock at and leaves it by, `DockStart` and `DockEnd`, with
    /// its dock (09-zero-hour.md, The import gives a dock's drive).
    pub(crate) dock_drive: Option<[[f32; 2]; 2]>,
    /// The points where the gatherers waiting at its dock stand, in order, on the ground in its
    /// object's frame, the game's axes.
    pub(crate) waiting: Vec<[f32; 2]>,
    /// The fire points of a garrison whose model names one, on the ground in its object's frame,
    /// the game's axes.
    pub(crate) fire_points: Vec<[f32; 2]>,
    /// The exit paths its model's bones name.
    pub(crate) exit_bones: ExitBones,
    /// Its track of veterancy and what its death gives (09-zero-hour.md, Veterancy is
    /// progression's data).
    pub(crate) tracks: Option<TypeTracksData>,
    pub(crate) experience: Option<ExperienceData>,
    /// The area of the marker a power's cast lands (09-zero-hour.md, The import converts a
    /// marker's burst).
    pub(crate) area: Option<AreaWrite>,
    /// The `enter` of a container, and the `rides` of a rider, which takes a `uses` of the slot
    /// kind of its entry (04-capabilities/interaction.md, A container says who rides).
    pub(crate) enter: Option<EnterData>,
    pub(crate) rides: Option<RidesData>,
    /// The looks of the portable structures its upgrades make inside it, whose barrels wait for
    /// the weapon slots their weapons take.
    pub(crate) carried: Vec<CarriedLook>,
    /// The actions of the kind `death` its unit runs as it dies, its `combat.deaths`, and the
    /// `pickup` of a crate (09-zero-hour.md, A crate template is a death action; 09-zero-hour.md, A
    /// crate object is a pickup).
    pub(crate) deaths: Vec<DeclaredName>,
    /// The attacks its unit fires at its own place, its `combat.pulses` (04-capabilities/combat.md,
    /// A type may fire at its place).
    pub(crate) pulses: Vec<PulseData>,
    /// The attacks its unit fires at what its scans track, its `combat.defenses`
    /// (04-capabilities/combat.md, A type may defend with a weapon of its own).
    pub(crate) defenses: Vec<DefenseData>,
    /// Its mines, its `combat.mine` (04-capabilities/combat.md, A mine is a unit its toucher sets
    /// off).
    pub(crate) mine: Option<MineData>,
    /// How its unit answers the damage it takes, its `combat.responses` (04-capabilities/combat.md,
    /// A type answers the damage it takes).
    pub(crate) responses: Vec<ResponseData>,
    /// How its unit answers its allies' calls for help, its `combat.assists`
    /// (04-capabilities/combat.md, An attack may ask for help).
    pub(crate) assists: Option<AssistsData>,
    /// The modifier each damage that takes its unit's life gives it, its `combat.struck`, of its
    /// heals' start delay (04-capabilities/combat.md, A type may hold its own struck modifier).
    pub(crate) struck: Option<DeclaredName>,
    /// Its `decoys`, of its `CountermeasuresBehavior` (04-capabilities/actions.md, A type may
    /// throw decoys).
    pub(crate) decoys: Option<DecoysData>,
    pub(crate) pickup: Option<PickupData>,
    /// The key of the mode's limit that counts its units (04-capabilities/production.md, A type may
    /// be limited).
    pub(crate) limit: Option<TypeLimitData>,
    /// The uses of an object others use, in their order, as infantry crews an unmanned vehicle
    /// and a pilot enters a manned one (09-zero-hour.md, A pilot's death leaves its vehicle to any
    /// infantry; 09-zero-hour.md, A pilot's entry is a use).
    pub(crate) uses: TypeUsesData,
    /// Its `stealth`, the tags it holds beside its kinds', how far it detects, its sight when
    /// none, and the tag of the hidden it detects alone (09-zero-hour.md, A `StealthUpdate` is a
    /// stealth; 09-zero-hour.md, A `StealthDetectorUpdate` detects; 04-capabilities/vision.md, A
    /// detector may detect mines alone).
    pub(crate) stealth: Option<StealthData>,
    pub(crate) tags: Vec<DeclaredName>,
    pub(crate) detect_range: Option<Distance>,
    pub(crate) detects: Option<DeclaredName>,
    /// The spies of its `vision` (04-capabilities/vision.md, A type may spy).
    pub(crate) spies: Vec<SpyData>,
}

impl TypeAdditions {
    /// The entries of its upgrades, after those the stages before gave it, to give it more.
    pub(crate) fn upgrades_mut(&mut self) -> &mut Vec<UpgradeData> {
        &mut self
            .upgrades
            .get_or_insert_with(|| UpgradesData(Vec::new()))
            .0
    }
}

impl Additions {
    /// What the stages gave the type of `name`, if any.
    pub(crate) fn get<Q: Ord + ?Sized>(&self, name: &Q) -> Option<&TypeAdditions>
    where
        TypeName: Borrow<Q>,
    {
        self.types.get(name)
    }

    /// The actions of the slot kind `command` of the type of `name`, in its command set's order.
    pub(crate) fn commands<Q: Ord + ?Sized>(&self, name: &Q) -> &[DeclaredName]
    where
        TypeName: Borrow<Q>,
    {
        self.get(name).map_or(&[], |added| &added.commands)
    }

    /// What the stages give the type of `name`, none yet when no stage gave it any.
    pub(crate) fn type_mut(&mut self, name: &TypeName) -> &mut TypeAdditions {
        self.types.entry(name.clone()).or_default()
    }

    /// Each type the stages gave anything, in the order of their names, to give it more.
    pub(crate) fn iter_mut(&mut self) -> IterMut<'_, TypeName, TypeAdditions> {
        self.types.iter_mut()
    }

    /// Each type the stages gave anything, in the order of their names.
    pub(crate) fn iter(&self) -> Iter<'_, TypeName, TypeAdditions> {
        self.types.iter()
    }
}

impl<'a> IntoIterator for &'a Additions {
    type Item = (&'a TypeName, &'a TypeAdditions);
    type IntoIter = Iter<'a, TypeName, TypeAdditions>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
