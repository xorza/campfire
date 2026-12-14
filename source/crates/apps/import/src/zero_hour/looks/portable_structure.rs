use campfire_common::DeclaredName;

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::ini::creation_list_ini::CreationNugget;
use crate::zero_hour::format::ini::object_ini::ini_contain::ContainClass;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;

/// The portable structure an upgrade module `module` of `rules` makes inside its object, as
/// `OCL_OverlordGattlingCannon` makes the Overlord's Gattling cannon (`ContainInsideSourceObject`),
/// which the import folds into its object (09-zero-hour.md, A portable structure is a part
/// of its carrier); none for a module of no such creation.
pub(crate) fn structure<'r>(
    rules: &'r ZeroHourRules,
    module: &IniUpgradeModule,
) -> Option<&'r IniObject> {
    let UpgradeEffect::ObjectCreation { list: Some(list) } = &module.effect else {
        return None;
    };
    let nuggets = rules.creation_lists.lists().get(list)?;
    nuggets.iter().find_map(|nugget| {
        let CreationNugget::Objects(creation) = nugget else {
            return None;
        };
        let name = creation.names.first().filter(|_| creation.inside)?;
        let object = rules.objects.named(name)?;
        object
            .kinds()
            .holds(ObjectKind::PortableStructure)
            .then_some(object)
    })
}

/// The portable structure `object` of `rules` is made with inside it, which the import folds into
/// its object armed always (09-zero-hour.md, A payload's portable structure is a part of its
/// carrier): its `SpectreGunshipUpdate`'s gattling, of a portable structure, in its contain, as
/// `SpectreGunshipUpdate::initiateIntentToDoSpecialPower` puts it there as its gunship deploys,
/// else its Overlord contain's first
/// payload of a portable structure, as the Avenger's laser turret
/// (`OverlordContain::createPayload`); none for an object of no such payload.
pub(crate) fn payload<'r>(rules: &'r ZeroHourRules, object: &IniObject) -> Option<&'r IniObject> {
    let portable = |name: &str| {
        let structure = rules.objects.named(name)?;
        let kinds = structure.kinds();
        kinds
            .holds(ObjectKind::PortableStructure)
            .then_some(structure)
    };
    if let Some(gunship) = object.gunship() {
        object.contain()?;
        return portable(gunship.gattling.as_deref()?);
    }
    let contain = object
        .contain()
        .filter(|contain| contain.class == ContainClass::Overlord)?;
    contain
        .payload_templates
        .iter()
        .find_map(|name| portable(name))
}

/// The transport an upgrade module `module` of `rules` makes inside its object, as
/// `OCL_OverlordBattleBunker` makes the Overlord's battle bunker, a portable structure of a
/// `TransportContain`, whose riders the import gives its object
/// (04-capabilities/interaction.md, A bunker is an entry a tag opens); none for a module of no such
/// creation.
pub(crate) fn transport<'r>(
    rules: &'r ZeroHourRules,
    module: &IniUpgradeModule,
) -> Option<&'r IniObject> {
    structure(rules, module).filter(|object| {
        object
            .contain()
            .is_some_and(|contain| contain.class == ContainClass::Transport)
    })
}

/// The tag the `PassengersFireUpgrade` module `module` gives its object, its first trigger's name
/// suffixed `fire`, while which its riders fire (04-capabilities/interaction.md, A rider's fire
/// follows its container's tags); none for a module of no trigger.
pub(crate) fn fire_tag(module: &IniUpgradeModule) -> Result<Option<DeclaredName>, NameError> {
    trigger_tag(module, "fire")
}

/// The tag the upgrade module `module` gives its object as it makes a portable structure inside
/// it, its first trigger's name suffixed `created`, which opens its object's entry or arms its
/// structure's weapons; none for a module of no trigger.
pub(crate) fn tag(module: &IniUpgradeModule) -> Result<Option<DeclaredName>, NameError> {
    trigger_tag(module, "created")
}

/// The first trigger's name of `module` suffixed `suffix`; none for a module of no trigger.
fn trigger_tag(module: &IniUpgradeModule, suffix: &str) -> Result<Option<DeclaredName>, NameError> {
    module
        .triggers
        .first()
        .map(|first| ImportName::latin(first).suffixed(suffix))
        .transpose()
}
