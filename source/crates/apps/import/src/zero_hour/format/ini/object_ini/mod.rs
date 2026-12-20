use std::collections::BTreeMap;
use std::ops::Index;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{IniLine, IniText};
use crate::zero_hour::format::ini::object_ini::ini_crate_template::IniCrateTemplate;
use crate::zero_hour::format::ini::object_ini::ini_hole_expose::IniHoleExpose;
use crate::zero_hour::format::ini::object_ini::ini_leaflet_drop::IniLeafletDrop;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::object_reading::{
    OPEN_ALONE, OPEN_WITH_VALUE, OpenObject, Reading,
};

pub(crate) mod die_end;
pub(crate) mod draw_module;
pub(crate) mod fight_data;
pub(crate) mod geometry;
pub(crate) mod ini_animation;
pub(crate) mod ini_assist;
pub(crate) mod ini_auto_heal;
pub(crate) mod ini_battle_plan;
pub(crate) mod ini_beacon_pulse;
pub(crate) mod ini_build;
pub(crate) mod ini_cash_hack;
pub(crate) mod ini_cleanup;
pub(crate) mod ini_collapse;
pub(crate) mod ini_contain;
pub(crate) mod ini_convert;
pub(crate) mod ini_countermeasures;
pub(crate) mod ini_crate_collide;
pub(crate) mod ini_crate_die;
pub(crate) mod ini_crate_template;
pub(crate) mod ini_create_die;
pub(crate) mod ini_crush;
pub(crate) mod ini_damage_fx;
pub(crate) mod ini_death;
pub(crate) mod ini_death_weapon;
pub(crate) mod ini_demo_trap;
pub(crate) mod ini_detector;
pub(crate) mod ini_die;
pub(crate) mod ini_die_mux;
pub(crate) mod ini_eject_pilot;
pub(crate) mod ini_emp;
pub(crate) mod ini_experience;
pub(crate) mod ini_fall;
pub(crate) mod ini_fire_collide;
pub(crate) mod ini_fire_spread;
pub(crate) mod ini_fire_weapon;
pub(crate) mod ini_flammable;
pub(crate) mod ini_float;
pub(crate) mod ini_grant_stealth;
pub(crate) mod ini_gunship;
pub(crate) mod ini_gunship_deployment;
pub(crate) mod ini_height_die;
pub(crate) mod ini_hole_expose;
pub(crate) mod ini_horde;
pub(crate) mod ini_instant_death;
pub(crate) mod ini_laser_draw;
pub(crate) mod ini_launcher_door;
pub(crate) mod ini_leaflet_drop;
pub(crate) mod ini_locomotor_set;
pub(crate) mod ini_minefield;
pub(crate) mod ini_minefield_maker;
pub(crate) mod ini_neutron_blast;
pub(crate) mod ini_neutron_death;
pub(crate) mod ini_object;
pub(crate) mod ini_overcharge;
pub(crate) mod ini_point_defense;
pub(crate) mod ini_poisoned;
pub(crate) mod ini_power;
pub(crate) mod ini_power_module;
pub(crate) mod ini_propaganda;
pub(crate) mod ini_railroad;
pub(crate) mod ini_rebuild_hole;
pub(crate) mod ini_recoil;
pub(crate) mod ini_repair;
pub(crate) mod ini_repair_dock;
pub(crate) mod ini_sabotage;
pub(crate) mod ini_shroud_change;
pub(crate) mod ini_slaved;
pub(crate) mod ini_special_ability;
pub(crate) mod ini_spy_vision;
pub(crate) mod ini_status_test;
pub(crate) mod ini_stealth;
pub(crate) mod ini_steering;
pub(crate) mod ini_sticky_bomb;
pub(crate) mod ini_stream_draw;
pub(crate) mod ini_supply;
pub(crate) mod ini_topple;
pub(crate) mod ini_truck;
pub(crate) mod ini_unit_sounds;
pub(crate) mod ini_upgrade_die;
pub(crate) mod ini_upgrade_module;
pub(crate) mod ini_uplink_cannon;
pub(crate) mod ini_voices;
pub(crate) mod ini_way;
pub(crate) mod ini_weapon_bonus;
pub(crate) mod module_class;
pub(crate) mod neutron_blast;
pub(crate) mod object_kinds;
pub(crate) mod object_reading;
pub(crate) mod set_condition;
pub(crate) mod uplink_beam;

/// The objects of Zero Hour's object INI files, as `ThingFactory` reads them, each with what its
/// draw modules show by default, every file read.
#[derive(Debug, Default)]
pub(crate) struct ObjectIni {
    files: ObjectFiles,
}

/// The object INI files read so far, in their order: what `finish` makes the `ObjectIni` of.
#[derive(Debug, Default)]
pub(crate) struct ObjectFiles {
    /// Each object, in the order the files define them, at its id.
    objects: Vec<IniObject>,
    /// Each object's id by its name, of its case, as `ThingFactory::findTemplate` finds it.
    by_name: BTreeMap<String, ObjectId>,
    /// Each crate template, by its name, of its case, as `CrateSystem::findCrateTemplate` finds
    /// it.
    crates: BTreeMap<String, IniCrateTemplate>,
    /// The files read so far.
    files: u32,
}

/// An object INI file, by its place in the order the files are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IniFile(u32);

/// An object of the INI files, by its place in their order: what every stage names an object by,
/// as the files hold one object of a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ObjectId(u32);

impl ObjectFiles {
    /// Reads one INI file, adding its objects to those read before. An object of a name read
    /// before, and a reskin of a base not yet read, are refused: no known install holds either,
    /// where the game's release build parses the second definition into the first, and refuses
    /// a reskin of no base.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let mut reading = Reading::default();
        let mut template: Option<(String, IniCrateTemplate)> = None;
        for line in text.lines().iter() {
            let word = line.word();
            if let Some((_, open)) = template.as_mut() {
                if word == "end" {
                    let (name, done) = template.take().expect("a template is open");
                    self.crates.insert(name, done);
                } else {
                    open.field(word, &line)?;
                }
            } else if word == "cratedata" && reading.stack.is_empty() {
                let name = *line
                    .tokens
                    .get(1)
                    .ok_or(IniError::NoName { line: line.number })?;
                if self.crates.contains_key(name) {
                    return Err(IniError::Redefined { line: line.number });
                }
                template = Some((name.to_owned(), IniCrateTemplate::default()));
            } else if word == "end" {
                if let Some(done) = reading.end(line.number)? {
                    debug_assert_eq!(done.id, self.next_id(), "an object opens with the next id");
                    self.by_name.insert(done.name.clone(), done.id);
                    self.objects.push(done);
                }
            } else if reading.stack.is_empty() {
                reading.open(self.object_of(word, &line)?);
            } else {
                reading.line(word, &line)?;
            }
        }
        self.files += 1;
        if reading.stack.is_empty() && template.is_none() {
            Ok(())
        } else {
            Err(IniError::Unclosed)
        }
    }

    /// Adds `object`, one the import makes, of a name no object has, as of a file past those
    /// read, with the next id.
    pub(crate) fn add(&mut self, object: IniObject) {
        let id = self.next_id();
        let object = IniObject {
            id,
            file: IniFile(self.files),
            ..object
        };
        let held = self.by_name.insert(object.name.clone(), id);
        assert!(
            held.is_none(),
            "an object the import makes is of a name none has"
        );
        self.objects.push(object);
    }

    /// Adds the area object of the leaflets of each object of a `LeafletDropBehavior`, of no
    /// field of its own, which the object's death lands (09-zero-hour.md, A leaflet's and a
    /// pulse's ends disable), unless an object of its name is read, which no install holds.
    fn add_leaflet_areas(&mut self) {
        let areas: Vec<IniObject> = (self.objects())
            .filter(|object| object.leaflet_drop().is_some())
            .map(|object| IniLeafletDrop::area(&object.name))
            .filter(|area| self.named(area).is_none())
            .map(|area| IniObject::new(self.next_id(), area, IniFile(self.files)))
            .collect();
        for area in areas {
            self.add(area);
        }
    }

    /// Adds the hole each object of a `RebuildHoleExposeDie` leaves, of its `HoleName`'s object,
    /// its body and its `HoleMaxHealth` (09-zero-hour.md, A hole is its building's death),
    /// unless its `HoleName` names no object, or an object of the hole's name is read, which no
    /// install holds.
    fn add_holes(&mut self) {
        let holes: Vec<IniObject> = (self.objects())
            .filter_map(|building| {
                let expose = building.hole_expose()?;
                let hole = self.named(expose.hole.as_deref()?)?;
                let name = IniHoleExpose::hole_of(&building.name);
                let free = self.named(&name).is_none();
                free.then(|| hole.hole_for(building, name, expose.life))
            })
            .collect();
        for hole in holes {
            self.add(hole);
        }
    }

    /// The objects read, every file read, with the leaflets' areas and the holes the import makes
    /// of them.
    pub(crate) fn finish(mut self) -> ObjectIni {
        self.add_leaflet_areas();
        self.add_holes();
        ObjectIni { files: self }
    }

    /// Every object, in the order of their names.
    pub(crate) fn objects(&self) -> impl Iterator<Item = &IniObject> {
        self.by_name.values().map(|&id| &self[id])
    }

    /// The object of the name `name`, of its case; none for a name no object has.
    pub(crate) fn named(&self, name: &str) -> Option<&IniObject> {
        self.by_name.get(name).map(|&id| &self[id])
    }

    /// The id the next object read takes.
    fn next_id(&self) -> ObjectId {
        ObjectId(
            u32::try_from(self.objects.len()).expect("an install holds fewer than 2³² objects"),
        )
    }

    /// The object a top-level line of `word` opens: a new one, or a copy of the reskin's base.
    fn object_of(&self, word: &str, at: &IniLine<'_>) -> Result<OpenObject, IniError> {
        let line = at.number;
        let base = match word {
            "object" => None,
            "objectreskin" => Some(*at.tokens.get(2).ok_or(IniError::NoName { line })?),
            _ => return Err(IniError::NotBlock { line }),
        };
        let name = *at.tokens.get(1).ok_or(IniError::NoName { line })?;
        if self.by_name.contains_key(name) {
            return Err(IniError::Redefined { line });
        }
        let id = self.next_id();
        let object = match base {
            None => IniObject::new(id, name.to_owned(), IniFile(self.files)),
            Some(base) => IniObject {
                id,
                name: name.to_owned(),
                file: IniFile(self.files),
                ..self.named(base).ok_or(IniError::NoBase { line })?.clone()
            },
        };
        Ok(OpenObject {
            object,
            reskin: base.is_some(),
            copied_draws: base.is_some(),
        })
    }

    /// Whether the line of `word` and `tokens` opens a block.
    fn opens(word: &str, tokens: &[&str]) -> bool {
        OPEN_WITH_VALUE.contains(&word) || (tokens.len() == 1 && OPEN_ALONE.contains(&word))
    }

    /// A model field's value, in lowercase, as the game finds a model's file whatever its case:
    /// none for `NONE`.
    fn model(tokens: &[&str]) -> Option<String> {
        tokens
            .get(1)
            .filter(|model| !model.eq_ignore_ascii_case("none"))
            .map(|model| model.to_ascii_lowercase())
    }
}

impl Index<ObjectId> for ObjectFiles {
    type Output = IniObject;

    fn index(&self, id: ObjectId) -> &IniObject {
        &self.objects[usize::try_from(id.0).expect("a u32 fits usize")]
    }
}

impl ObjectIni {
    /// Every object, in the order of their names.
    pub(crate) fn objects(&self) -> impl Iterator<Item = &IniObject> {
        self.files.objects()
    }

    /// The object of the name `name`, of its case, as `findTemplate` finds a map's template; none
    /// for a name no object has, of which the game spawns nothing.
    pub(crate) fn named(&self, name: &str) -> Option<&IniObject> {
        self.files.named(name)
    }

    /// The crate template of the name `name`, of its case; none for a name no template has, of
    /// which the game makes no crate.
    pub(crate) fn crate_template(&self, name: &str) -> Option<&IniCrateTemplate> {
        self.files.crates.get(name)
    }
}

impl Index<ObjectId> for ObjectIni {
    type Output = IniObject;

    fn index(&self, id: ObjectId) -> &IniObject {
        &self.files[id]
    }
}

#[cfg(test)]
pub(crate) mod samples;

#[cfg(test)]
mod tests;
