use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use campfire_common::DeclaredName;
use campfire_projectiles::ProjectileData;

use crate::zero_hour::error::{NameClash, NameError, NameSpace, TypeError};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::imported_type::ImportedType;
use crate::zero_hour::types::ping_scan::PingScan;
use crate::zero_hour::types::unit_types::ImportedTypes;

/// The name each object of the original takes in the package, for its look and for its unit
/// type, with the object that took it, so a look and a unit type of one name are of one object:
/// the second object to give a name is refused. It keeps the unit types each stage makes, each
/// with the fields its object gives, in three phases its types state, each of the stages that
/// may run in it: the looks and the placements of the maps and the start; then production, which
/// starts from every placed type; then the projectiles combat's weapons fire, which are none of
/// the others; `close` gives their closed set. Each type's stages read the object that fields it:
/// its own, or a parent's first build variation
/// (04-capabilities/00-overview.md, A unit type may vary its units).
#[derive(Debug, Default)]
pub(crate) struct ImportNames<'r> {
    taken: BTreeMap<TypeName, &'r IniObject>,
    types: BTreeMap<TypeName, TypeEntry<'r>>,
}

/// A unit type made so far: the fields its object gives, and the object that fields it.
#[derive(Debug)]
struct TypeEntry<'r> {
    imported: ImportedType,
    object: &'r IniObject,
}

/// The names as production makes the types its command sets make, every placement done, and the
/// objects it typed that the walk of command sets has yet to visit.
#[derive(Debug)]
pub(crate) struct ProductionNames<'r> {
    names: ImportNames<'r>,
    fresh: Vec<NamedObject<'r>>,
}

/// The object that fields a unit type, and the type's name.
#[derive(Debug, Clone)]
pub(crate) struct NamedObject<'r> {
    pub(crate) name: TypeName,
    pub(crate) object: &'r IniObject,
}

/// A unit type converted from reads alone, not yet a type of the import: the object that names
/// it, its name, the fields its object gives, and the object that fields it. What converts it
/// changes nothing, so a stage may drop what it planned and leave no type behind.
#[derive(Debug)]
pub(crate) struct PlannedType<'r> {
    object: &'r IniObject,
    name: TypeName,
    imported: ImportedType,
    fielded: &'r IniObject,
}

/// The names as combat names the projectiles its weapons fire, every other type made.
#[derive(Debug)]
pub(crate) struct ProjectileNames<'r>(ImportNames<'r>);

/// An object's unit type, by its name, the fields its object gives, and the object that fields
/// it, which every stage after reads for it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NamedType<'n, 'r> {
    pub(crate) name: &'n TypeName,
    pub(crate) imported: &'n ImportedType,
    pub(crate) object: &'r IniObject,
}

impl<'r> ImportNames<'r> {
    /// The name `object` takes; an error when another object took it, or when it passes the
    /// bytes a declared name holds.
    pub(crate) fn take(&mut self, object: &'r IniObject) -> Result<TypeName, NameError> {
        let name = TypeName::of(object)?;
        self.claim(&name, object)?;
        Ok(name)
    }

    /// The unit type of `object`, which a map places, the start makes or a command set makes,
    /// its name taken as `take` takes it, and its fields those `rules` give it.
    pub(crate) fn unit_type(
        &mut self,
        object: &'r IniObject,
        rules: &'r ZeroHourRules,
    ) -> Result<NamedType<'_, 'r>, TypeError> {
        let name = self.take(object)?;
        if !self.types.contains_key(&name) {
            let entry = TypeEntry {
                imported: ImportedType::of(object, rules)?,
                object: rules.variations.fielded(&rules.objects, object),
            };
            self.types.insert(name.clone(), entry);
        }
        let (name, entry) = self.types.get_key_value(&name).expect("the type is made");
        Ok(NamedType {
            name,
            imported: &entry.imported,
            object: entry.object,
        })
    }

    /// The unit type a map's scripts make of `object`: its own, as `unit_type` makes it, but of a
    /// power's ping, whose own type is the area the power delivers, a unit of its sight that lives
    /// as long as the ping's scan (campaign.md, A ping a script makes is a unit of its own type).
    pub(crate) fn script_type(
        &mut self,
        object: &'r IniObject,
        rules: &'r ZeroHourRules,
    ) -> Result<DeclaredName, TypeError> {
        let Ok(scan) = PingScan::of(object) else {
            return Ok(self.unit_type(object, rules)?.name.declared().clone());
        };
        let name = TypeName::scripted(object)?;
        self.claim(&name, object).map_err(NameError::from)?;
        if let Entry::Vacant(new) = self.types.entry(name.clone()) {
            new.insert(TypeEntry {
                imported: ImportedType::of(object, rules)?.living(scan.duration_ms)?,
                object,
            });
        }
        Ok(name.declared().clone())
    }

    /// Ends the placements, so production starts from every placed type.
    pub(crate) const fn into_production(self) -> ProductionNames<'r> {
        ProductionNames {
            names: self,
            fresh: Vec::new(),
        }
    }

    /// `name` for `object`; an error when another object took it.
    fn claim(&mut self, name: &TypeName, object: &'r IniObject) -> Result<(), NameClash> {
        let taker = *self.taken.entry(name.clone()).or_insert(object);
        if taker.id == object.id {
            Ok(())
        } else {
            Err(NameClash {
                space: NameSpace::UnitType,
                first: taker.name.clone(),
                second: object.name.clone(),
            })
        }
    }

    /// The unit type of the projectile `object` fires, `imported`, by `name`, its object's own or
    /// one of its own for a weapon's projectile; an error when another object took the name, or
    /// when the object's own unit type took it.
    fn projectile(
        &mut self,
        name: TypeName,
        object: &'r IniObject,
        imported: ImportedType,
    ) -> Result<TypeName, NameError> {
        self.claim(&name, object)?;
        match self.types.entry(name.clone()) {
            Entry::Occupied(_) => Err(NameError::ProjectileOfType {
                object: object.name.clone(),
                name: name.to_string(),
            }),
            Entry::Vacant(new) => {
                new.insert(TypeEntry { imported, object });
                Ok(name)
            }
        }
    }

    /// Each unit type so far, in the order of their names.
    fn types(&self) -> impl Iterator<Item = NamedType<'_, 'r>> {
        self.types.iter().map(|(name, entry)| NamedType {
            name,
            object: entry.object,
            imported: &entry.imported,
        })
    }

    /// The objects of the unit types so far, in the order of their names.
    fn typed_objects(&self) -> Vec<NamedObject<'r>> {
        let named = |(name, entry): (&TypeName, &TypeEntry<'r>)| NamedObject {
            name: name.clone(),
            object: entry.object,
        };
        self.types.iter().map(named).collect()
    }
}

impl<'r> PlannedType<'r> {
    /// The unit type of `object`, of the fields `rules` give it; an error for a name past the
    /// bytes a declared name holds, and for an object that gives no unit type.
    pub(crate) fn of(object: &'r IniObject, rules: &'r ZeroHourRules) -> Result<Self, TypeError> {
        Ok(Self {
            object,
            name: TypeName::of(object)?,
            imported: ImportedType::of(object, rules)?,
            fielded: rules.variations.fielded(&rules.objects, object),
        })
    }

    /// The projectile type of `object`, of `flight`, as `ImportedType::projectile` makes it; an
    /// error for a name past the bytes a declared name holds, and for an object that gives no unit
    /// type.
    pub(crate) fn projectile(
        object: &'r IniObject,
        flight: ProjectileData,
        rules: &'r ZeroHourRules,
    ) -> Result<Self, TypeError> {
        Ok(Self {
            object,
            name: TypeName::of(object)?,
            imported: ImportedType::projectile(flight, object, rules)?,
            fielded: object,
        })
    }

    /// The object that names it.
    pub(crate) const fn object(&self) -> &'r IniObject {
        self.object
    }

    pub(crate) const fn name(&self) -> &TypeName {
        &self.name
    }

    pub(crate) const fn imported(&self) -> &ImportedType {
        &self.imported
    }
}

impl<'r> ProductionNames<'r> {
    /// The objects of the placed types, and those production made so far, in the order of their
    /// names.
    pub(crate) fn typed_objects(&self) -> Vec<NamedObject<'r>> {
        self.names.typed_objects()
    }

    /// The unit type of `object`, which a command set makes or its prerequisites name: planned,
    /// then admitted.
    pub(crate) fn unit_type(
        &mut self,
        object: &'r IniObject,
        rules: &'r ZeroHourRules,
    ) -> Result<NamedType<'_, 'r>, TypeError> {
        let planned = PlannedType::of(object, rules)?;
        Ok(self.admit(planned).map_err(NameError::from)?)
    }

    /// Makes `planned` a unit type, the one way production makes one: claims its name for its
    /// object, and, when no stage made the type before, keeps its fields and gives it to
    /// `take_fresh`, by the object that fields it. An error when another object took the name,
    /// which changes nothing.
    pub(crate) fn admit(
        &mut self,
        planned: PlannedType<'r>,
    ) -> Result<NamedType<'_, 'r>, NameClash> {
        let PlannedType {
            object,
            name,
            imported,
            fielded,
        } = planned;
        self.names.claim(&name, object)?;
        if let Entry::Vacant(new) = self.names.types.entry(name.clone()) {
            self.fresh.push(NamedObject {
                name: name.clone(),
                object: fielded,
            });
            new.insert(TypeEntry {
                imported,
                object: fielded,
            });
        }
        let types = &self.names.types;
        let (name, entry) = types.get_key_value(&name).expect("the type is made");
        Ok(NamedType {
            name,
            imported: &entry.imported,
            object: entry.object,
        })
    }

    /// The fields of the unit type `name`, which production typed or a map placed.
    pub(crate) fn imported(&self, name: &TypeName) -> &ImportedType {
        &self.names.types[name].imported
    }

    /// The objects typed since the last take, in the order they were.
    pub(crate) fn take_fresh(&mut self) -> std::vec::Drain<'_, NamedObject<'r>> {
        self.fresh.drain(..)
    }

    /// Ends production, so combat names its projectiles beside every other type.
    pub(crate) fn into_projectiles(self) -> ProjectileNames<'r> {
        ProjectileNames(self.names)
    }
}

impl<'r> ProjectileNames<'r> {
    /// Each unit type but the projectiles, and the projectiles named so far, as
    /// `ImportNames::types` gives them.
    pub(crate) fn types(&self) -> impl Iterator<Item = NamedType<'_, 'r>> {
        self.0.types()
    }

    /// The unit type of a projectile, as `ImportNames::projectile` names it.
    pub(crate) fn projectile(
        &mut self,
        name: TypeName,
        object: &'r IniObject,
        imported: ImportedType,
    ) -> Result<TypeName, NameError> {
        self.0.projectile(name, object, imported)
    }

    /// Makes the decoy `object`, which a thrower's decoys name, a unit type of its tags alone, as
    /// `ImportedType::decoy` makes it, its name taken as `ImportNames::take` takes it, unless a
    /// stage made its type before; an error when another object took its name.
    pub(crate) fn decoy(
        &mut self,
        object: &'r IniObject,
        names: &RulesNames,
    ) -> Result<(), NameError> {
        let name = self.0.take(object)?;
        if let Entry::Vacant(new) = self.0.types.entry(name) {
            let imported = ImportedType::decoy(object, names);
            new.insert(TypeEntry { imported, object });
        }
        Ok(())
    }

    /// Whether a stage made the unit type `name`.
    pub(crate) fn has(&self, name: &TypeName) -> bool {
        self.0.types.contains_key(name)
    }

    /// The closed set of the unit types the stages made, which no stage after adds to.
    pub(crate) fn close(self) -> ImportedTypes {
        let types = self.0.types.into_iter();
        ImportedTypes::new(types.map(|(name, entry)| (name, entry.imported)).collect())
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::{Toml, TomlTable};

    use super::*;
    use crate::zero_hour::format::ini::object_ini::ObjectFiles;

    #[test]
    fn an_objects_name_is_its_own_unless_another_took_it() {
        let mut ini = ObjectFiles::default();
        let objects = "Object Rocks1\nEnd\nObject AmericaTank\nEnd\nObject ROCKS1\nEnd\nObject Oak\nEnd\nObject Elm\nEnd\n";
        ini.read(objects.as_bytes()).unwrap();
        let ini = ini.finish();
        let object = |name: &str| ini.named(name).unwrap();
        let object_of = object;
        let rules = ZeroHourRules::default();
        let mut names = ImportNames::default();
        // A look's name, then the same object placed: one name. Another object placed.
        assert_eq!(names.take(object("Rocks1")).unwrap().as_str(), "rocks1");
        for (object_name, name) in [("Rocks1", "rocks1"), ("AmericaTank", "americatank")] {
            let placed = names.unit_type(object(object_name), &rules).unwrap();
            assert_eq!(placed.name.as_str(), name);
        }
        // Another object of the same name is refused, as a look or a unit type alike.
        let clash = NameClash {
            space: NameSpace::UnitType,
            first: "Rocks1".to_owned(),
            second: "ROCKS1".to_owned(),
        };
        assert_eq!(names.take(object("ROCKS1")), Err(clash.clone().into()));
        let refused = names.unit_type(object("ROCKS1"), &rules).unwrap_err();
        assert_eq!(refused, TypeError::Name(clash.clone().into()));
        // A look alone is no unit type: the file lists the placed types, which neither drive nor
        // block, so no speed bounds them.
        names.take(object("Oak")).unwrap();
        let tank = names.unit_type(object("AmericaTank"), &rules).unwrap();
        let (name, object, imported) = (tank.name.clone(), tank.object, tank.imported.clone());
        // Production admits a planned type once, and gives it as fresh the first time; a plan
        // changes nothing, and a type another object named is refused and changes nothing.
        let mut production = names.into_production();
        let planned = |name: &str| PlannedType::of(object_of(name), &rules).unwrap();
        let oak = planned("Elm");
        assert_eq!(
            (oak.name().as_str(), oak.object().name.as_str()),
            ("elm", "Elm")
        );
        let typed = |production: &ProductionNames<'_>| {
            let typed = production.typed_objects().into_iter();
            typed
                .map(|named| named.name.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(typed(&production), ["americatank", "rocks1"]);
        for fresh in [&["elm"][..], &[]] {
            assert_eq!(
                production.admit(planned("Elm")).unwrap().name.as_str(),
                "elm"
            );
            let taken: Vec<String> = production
                .take_fresh()
                .map(|named| named.name.to_string())
                .collect();
            assert_eq!(taken, fresh);
        }
        assert_eq!(production.admit(planned("ROCKS1")).unwrap_err(), clash);
        let refused = production
            .unit_type(object_of("ROCKS1"), &rules)
            .unwrap_err();
        assert_eq!(refused, TypeError::Name(clash.into()));
        assert_eq!(typed(&production), ["americatank", "elm", "rocks1"]);
        assert_eq!(production.take_fresh().count(), 0);
        let mut projectiles = production.into_projectiles();
        // A projectile of the tank's that gives the tank's own name is refused, naming both.
        let own = projectiles.projectile(name, object, imported);
        let refused = NameError::ProjectileOfType {
            object: "AmericaTank".to_owned(),
            name: "americatank".to_owned(),
        };
        assert_eq!(own, Err(refused));
        let file = projectiles.close().bare_file();
        assert_eq!(file.max_speed, None);
        let toml = file.text;
        assert_eq!(
            toml,
            "[units.americatank]\n\n[units.elm]\n\n[units.rocks1]\n"
        );
        // Each type's section reads by its name as the engine's unit type, where the import's
        // package loads.
        let mut file: TomlTable = Toml::parse(&toml).unwrap();
        let units = file.take::<BTreeMap<DeclaredName, TomlTable>>("units");
        let units = units.unwrap().unwrap();
        let read: Vec<&str> = units.keys().map(DeclaredName::as_str).collect();
        assert_eq!(read, ["americatank", "elm", "rocks1"]);
    }
    #[test]
    fn a_ping_a_script_makes_is_a_unit_that_lives_its_scan() {
        // The Radar Van's ping scans for 8,333 ms, 7,500 and a third of its shrink's 2,500
        // (`PingScan`): its own name stays its power's area's, and the script's unit has one of
        // its own. A tank's unit is its own type, of no lifespan.
        let mut ini = ObjectFiles::default();
        let objects = "Object RadarVanPing\n  VisionRange = 150.0\n  \
            Behavior = DynamicShroudClearingRangeUpdate M1\nShrinkDelay = 7500\n\
            ShrinkTime = 2500\n  End\nEnd\nObject Tank\nEnd\n";
        ini.read(objects.as_bytes()).unwrap();
        let ini = ini.finish();
        let rules = ZeroHourRules::default();
        let mut names = ImportNames::default();
        let mut made = |name: &str| {
            let object = ini.named(name).unwrap();
            let made = [(); 2].map(|()| names.script_type(object, &rules).unwrap());
            assert_eq!(made[0], made[1]);
            made[0].as_str().to_owned()
        };
        assert_eq!(made("RadarVanPing"), "script_radarvanping");
        assert_eq!(made("Tank"), "tank");
        let plain = |name: &str| ImportedType::of(ini.named(name).unwrap(), &rules).unwrap();
        let made: Vec<_> = names
            .types()
            .map(|named| (named.name.as_str(), named.imported.clone()))
            .collect();
        let ping = plain("RadarVanPing").living(8333).unwrap();
        assert_eq!(
            made,
            [("script_radarvanping", ping), ("tank", plain("Tank"))]
        );
    }
}
