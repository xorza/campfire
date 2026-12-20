use std::collections::BTreeMap;

use campfire_actions::{TypeBarredData, TypeSlotsData};
use campfire_areas::AreaData;
use campfire_codec::{Toml, TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_declarations::SectionWriter;
use campfire_interaction::UsesData;
use campfire_math::Num;
use campfire_orders::{AcquireData, RetaliateData};
use campfire_package::UnitsFile;

use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierClash, ModifierSource};
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::types::additions::{Additions, TypeAdditions};
use crate::zero_hour::types::crush_import::CrushImport;
use crate::zero_hour::types::imported_type::ImportedType;
use crate::zero_hour::types::mover_import::MoverImport;
use crate::zero_hour::types::second_life_import::SecondLifeImport;

/// The closed set of the import's unit types, by their names: each the fields its object gives.
/// The stages after it read it and add no type; what the stages give a type, its actions and its
/// production among them, its additions hold.
#[derive(Debug)]
pub(crate) struct ImportedTypes {
    types: BTreeMap<TypeName, ImportedType>,
}

/// The modifiers the units' file names of the types' second lives (04-capabilities/combat.md, A
/// type may live twice).
#[derive(Debug, Default)]
pub(crate) struct TypeModifiers {
    second_lives: SecondLifeImport,
}

/// The package's `data/units.toml`, and the largest speed of its types, when one drives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WrittenUnits {
    pub(crate) text: String,
    pub(crate) max_speed: Option<Num>,
}

impl ImportedTypes {
    pub(crate) const fn new(types: BTreeMap<TypeName, ImportedType>) -> Self {
        Self { types }
    }

    /// Whether it holds the type of `name`.
    pub(crate) fn holds(&self, name: &DeclaredName) -> bool {
        self.types.contains_key(name)
    }

    /// The crush's import: the actions of its types that crush and that run on rails.
    pub(crate) fn crush(&self) -> CrushImport {
        let any = |of: fn(&ImportedType) -> bool| self.types.values().any(of);
        CrushImport::of(any(ImportedType::crushes), any(ImportedType::rails))
    }

    /// The second lives of its types and the hurts of its movers, their modifiers, of `names`'
    /// life stat and tag, and the deploy's modifier of a type that deploys, given to `modifiers`,
    /// and the upgrade entry of each mover's hurt to its type's `additions`
    /// (04-capabilities/stats.md, A hurt is an upgrade entry); an error for a modifier's name
    /// another stage gave.
    pub(crate) fn modifiers(
        &self,
        names: &RulesNames,
        modifiers: &mut ModeModifiers,
        additions: &mut Additions,
    ) -> Result<TypeModifiers, ModifierClash> {
        let types = self.types.values();
        let movers = types.clone().filter_map(ImportedType::mover);
        let raises = types.clone().filter_map(ImportedType::second_life);
        if types.clone().any(ImportedType::deploys) {
            let deployed = ImportedModifier::tagged(&names.deployed);
            modifiers.insert(ModifierSource::Deploy, names.deployed.clone(), deployed)?;
        }
        let movers = MoverImport::of(movers, modifiers)?;
        for (name, imported) in &self.types {
            if let Some(mover) = imported.mover() {
                let upgrades = additions.type_mut(name).upgrades_mut();
                upgrades.extend(movers.hurt(mover));
                upgrades.extend(movers.drives(mover));
            }
        }
        Ok(TypeModifiers {
            second_lives: SecondLifeImport::of(raises, names, modifiers)?,
        })
    }

    /// The package's `data/units.toml`: each unit type in the order of their names, of the
    /// fields its object gives, what `additions` gives it, its slots of the kinds `names` gives,
    /// and the `modifiers` of its second life.
    pub(crate) fn units_file(
        &self,
        additions: &Additions,
        modifiers: &TypeModifiers,
        names: &RulesNames,
    ) -> WrittenUnits {
        let none = TypeAdditions::default();
        let units: BTreeMap<DeclaredName, TomlTable> = self
            .types
            .iter()
            .map(|(name, imported)| {
                let added = additions.get(name).unwrap_or(&none);
                let mut writer = SectionWriter::default();
                imported.write(&mut writer, added);
                if let Some(raise) = imported.second_life() {
                    writer.section(&modifiers.second_lives.data(raise));
                }
                let slots: BTreeMap<DeclaredName, Vec<DeclaredName>> = [
                    (&names.weapon_slot, &added.weapons),
                    (&names.command_slot, &added.commands),
                ]
                .into_iter()
                .filter(|(_, actions)| !actions.is_empty())
                .map(|(slot, actions)| (slot.clone(), actions.clone()))
                .collect();
                // A scan and an answer take a weapon to attack what they find.
                let armed = slots.contains_key(&names.weapon_slot);
                if !slots.is_empty() {
                    writer.section(&TypeSlotsData(slots));
                }
                if let Some(acquire) = imported.acquire(added).filter(|_| armed) {
                    writer.patch::<AcquireData>(&acquire);
                }
                if let Some(retaliate) = imported.retaliate().filter(|_| armed) {
                    writer.patch::<RetaliateData>(retaliate);
                }
                Self::write_additions(&mut writer, added, names);
                (name.declared().clone(), writer.into_table())
            })
            .collect();
        let max_speed = self
            .types
            .values()
            .filter_map(ImportedType::move_speed)
            .max();
        WrittenUnits {
            text: Toml::write(&UnitsFile::of(&units)),
            max_speed,
        }
    }

    /// Writes the sections of `added` into `writer`, a rider's `uses` of the slot kind `names`
    /// gives its entry beside its `rides`.
    fn write_additions(writer: &mut SectionWriter, added: &TypeAdditions, names: &RulesNames) {
        let TypeAdditions {
            weapons: _,
            weapon_slots: _,
            commands: _,
            barred,
            bones: _,
            helipad: _,
            airfield_bones: _,
            dock: _,
            dock_drive: _,
            waiting: _,
            fire_points: _,
            exit_bones: _,
            carried: _,
            deaths: _,
            pulses: _,
            defenses: _,
            mine: _,
            responses: _,
            assists: _,
            struck: _,
            production,
            sell,
            repair,
            follow,
            drive,
            driven,
            repair_dock,
            rebuild,
            airfield,
            node,
            drop_off,
            spawns,
            upgrades,
            barrels,
            tracks,
            experience,
            area,
            enter,
            rides,
            pickup,
            limit,
            uses,
            stealth,
            decoys,
            tags: _,
            detect_range: _,
            detects: _,
            spies: _,
        } = added;
        if !barred.is_empty() {
            writer.section(&TypeBarredData(barred.clone()));
        }
        if let Some(production) = production {
            writer.section(production);
        }
        if let Some(sell) = sell {
            writer.section(sell);
        }
        if let Some(repair) = repair {
            writer.section(repair);
        }
        if let Some(follow) = follow {
            writer.section(follow);
        }
        if let Some(drive) = drive {
            writer.section(drive);
        }
        if let Some(driven) = driven {
            writer.section(driven);
        }
        if let Some(dock) = repair_dock {
            writer.section(dock);
        }
        if let Some(rebuild) = rebuild {
            writer.section(rebuild);
        }
        if let Some(airfield) = airfield {
            writer.section(airfield);
        }
        if let Some(node) = node {
            writer.section(node);
        }
        if let Some(drop_off) = drop_off {
            writer.section(drop_off);
        }
        if let Some(spawns) = spawns {
            writer.section(spawns);
        }
        if let Some(upgrades) = upgrades {
            writer.section(upgrades);
        }
        if let Some(barrels) = barrels {
            writer.section(barrels);
        }
        if let Some(tracks) = tracks {
            writer.section(tracks);
        }
        if let Some(experience) = experience {
            writer.section(experience);
        }
        if let Some(area) = area {
            writer.value::<AreaData>(TomlValue::of(area));
        }
        if let Some(enter) = enter {
            writer.section(enter);
        }
        if let Some(rides) = rides {
            writer.section(rides);
            writer.section(&UsesData {
                kind: names.use_slot.clone(),
            });
        }
        if let Some(pickup) = pickup {
            writer.section(pickup);
        }
        if !uses.0.is_empty() {
            writer.section(uses);
        }
        if let Some(stealth) = stealth {
            writer.section(stealth);
        }
        if let Some(decoys) = decoys {
            writer.section(decoys);
        }
        if let Some(limit) = limit {
            writer.section(limit);
        }
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use crate::zero_hour::rules::rules_names::RulesNames;
    use crate::zero_hour::types::additions::Additions;
    use crate::zero_hour::types::unit_types::{ImportedTypes, TypeModifiers, WrittenUnits};

    impl ImportedTypes {
        /// Its `data/units.toml` of no stage's additions.
        pub(crate) fn bare_file(&self) -> WrittenUnits {
            let modifiers = TypeModifiers::default();
            self.units_file(&Additions::default(), &modifiers, &RulesNames::default())
        }
    }
}
