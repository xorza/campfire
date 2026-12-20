use std::collections::BTreeMap;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniText;

/// What Zero Hour's `AIData.ini` files give: each side's information, as `AI::parseSideInfo` reads
/// it, and its skirmish build list, as `AI::parseSkirmishBuildList` reads it, each by the side's
/// name, of its case; the values of a skirmish AI's timing, and of a human player's retaliation
/// and guard, and its `AttackPriorityDistanceModifier`, each its last line's, none when no file
/// gives it.
#[derive(Debug, Default)]
pub(crate) struct AiDataIni {
    sides: BTreeMap<String, SideAi>,
    pub(crate) build_lists: BTreeMap<String, Vec<BuildEntry>>,
    pub(crate) skirmish: SkirmishAi,
    pub(crate) human: HumanAi,
    pub(crate) priority_step: Option<f32>,
}

/// A side's information: its resource gatherers at the easy, the normal and the hard level, its
/// base defense structure, and its sets of sciences a skirmish AI buys, each in the order of its
/// number and its sciences in their order.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct SideAi {
    pub(crate) gatherers: [i32; 3],
    pub(crate) base_defense: Option<String>,
    sets: BTreeMap<u8, Vec<String>>,
}

/// A structure of a skirmish build list: its object, its location of the list's frame, its angle
/// in degrees, its rebuilds, and whether it is initially built and built automatically.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BuildEntry {
    pub(crate) object: String,
    pub(crate) location: [f32; 2],
    pub(crate) degrees: f32,
    pub(crate) rebuilds: i32,
    pub(crate) initially_built: bool,
    pub(crate) automatic: bool,
}

/// The values of a skirmish AI's timing `AIData` gives (`TAiData`): the seconds between two
/// structures and between two teams, the money above which it is wealthy and below which it is
/// poor, the rates of structures and of teams when wealthy and when poor, the share of a team's
/// cost it starts one with, the farthest it recruits a unit, how much farther than its base's
/// edge it places a defense, the radius a supply center is safe in, and the seconds before it
/// rebuilds a building lost; each none when no file gives it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct SkirmishAi {
    pub(crate) structure_s: Option<f32>,
    pub(crate) team_s: Option<f32>,
    pub(crate) wealthy: Option<f32>,
    pub(crate) poor: Option<f32>,
    pub(crate) structures_wealthy_rate: Option<f32>,
    pub(crate) structures_poor_rate: Option<f32>,
    pub(crate) teams_wealthy_rate: Option<f32>,
    pub(crate) teams_poor_rate: Option<f32>,
    pub(crate) team_resources_to_start: Option<f32>,
    pub(crate) recruit_radius: Option<f32>,
    pub(crate) defense_distance: Option<f32>,
    pub(crate) supply_safe_radius: Option<f32>,
    pub(crate) rebuild_delay_s: Option<i32>,
}

/// What `AIData` gives a human player's retaliation and guard (`TAiData`): its
/// `MaxRetaliationDistance`, its `RetaliationFriendsRadius`, its `GuardChaseUnitsDuration` in
/// milliseconds, its `GuardInnerModifierHuman` and `GuardOuterModifierHuman`, the vision range's
/// factors of a retaliator's leash and of its target's reach past it, and of a guard's ranges, and
/// its `GuardEnemyScanRate` and `GuardEnemyReturnScanRate` in milliseconds; each none when no
/// file gives it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct HumanAi {
    pub(crate) distance: Option<f32>,
    pub(crate) radius: Option<f32>,
    pub(crate) chase_ms: Option<i32>,
    pub(crate) inner: Option<f32>,
    pub(crate) outer: Option<f32>,
    pub(crate) scan_ms: Option<i32>,
    pub(crate) return_scan_ms: Option<i32>,
}

impl HumanAi {
    /// Its `GuardChaseUnitsDuration`, 0 as `TAiData` starts when no file gives it one above.
    pub(crate) fn guard_chase_ms(&self) -> u32 {
        (self.chase_ms.and_then(|ms| u32::try_from(ms).ok())).unwrap_or_default()
    }
}

/// The block a line of an `AIData` file is inside.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Inside {
    /// `AIData`.
    AiData,
    /// `SideInfo <side>`.
    Side(String),
    /// `SkillSet<n>` of a side.
    Set { side: String, number: u8 },
    /// A side's `SkirmishBuildList`.
    BuildList(String),
    /// A `Structure` of a side's build list.
    Structure(String),
}

impl AiDataIni {
    /// `SkillSet1` to `SkillSet5`, `MAX_SKILL_SETS`.
    const SETS: u8 = 5;

    /// Reads one INI file, adding its sides to those read before: a set read again starts its
    /// sciences again, as `AI::parseSkillSet` clears it, and a build list read again replaces the
    /// side's, as `TAiData::addFactionBuildList` does. A file of another block, a set of a number
    /// past 1 to 5, a stray `End` and a file that ends inside a block are refused.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let lines = text.lines();
        let mut stack: Vec<Inside> = Vec::new();
        for line in lines.iter() {
            let (word, number) = (line.word(), line.number);
            if word == "end" {
                stack.pop().ok_or(IniError::StrayEnd { line: number })?;
                continue;
            }
            let opened = match (stack.last(), word) {
                (None, "aidata") => Some(Inside::AiData),
                (None, _) => return Err(IniError::NotBlock { line: number }),
                (Some(Inside::AiData), "sideinfo") => {
                    let side = line.value()?.to_owned();
                    self.sides.entry(side.clone()).or_default();
                    Some(Inside::Side(side))
                }
                (Some(Inside::AiData), "skirmishbuildlist") => {
                    let side = line.value()?.to_owned();
                    self.build_lists.insert(side.clone(), Vec::new());
                    Some(Inside::BuildList(side))
                }
                (Some(Inside::AiData), field) => {
                    let human = &mut self.human;
                    let skirmish = &mut self.skirmish;
                    match field {
                        "structureseconds" => skirmish.structure_s = Some(line.real()?),
                        "teamseconds" => skirmish.team_s = Some(line.real()?),
                        "wealthy" => skirmish.wealthy = Some(line.real()?),
                        "poor" => skirmish.poor = Some(line.real()?),
                        "structureswealthyrate" => {
                            skirmish.structures_wealthy_rate = Some(line.real()?);
                        }
                        "structurespoorrate" => skirmish.structures_poor_rate = Some(line.real()?),
                        "teamswealthyrate" => skirmish.teams_wealthy_rate = Some(line.real()?),
                        "teamspoorrate" => skirmish.teams_poor_rate = Some(line.real()?),
                        "teamresourcestostart" => {
                            skirmish.team_resources_to_start = Some(line.real()?);
                        }
                        "maxrecruitradius" => skirmish.recruit_radius = Some(line.real()?),
                        "skirmishbasedefenseextradistance" => {
                            skirmish.defense_distance = Some(line.real()?);
                        }
                        "supplycentersaferadius" => {
                            skirmish.supply_safe_radius = Some(line.real()?);
                        }
                        "rebuilddelaytimeseconds" => skirmish.rebuild_delay_s = Some(line.int()?),
                        "maxretaliationdistance" => human.distance = Some(line.real()?),
                        "retaliationfriendsradius" => human.radius = Some(line.real()?),
                        "guardchaseunitsduration" => human.chase_ms = Some(line.int()?),
                        "guardinnermodifierhuman" => human.inner = Some(line.real()?),
                        "guardoutermodifierhuman" => human.outer = Some(line.real()?),
                        "guardenemyscanrate" => human.scan_ms = Some(line.int()?),
                        "guardenemyreturnscanrate" => human.return_scan_ms = Some(line.int()?),
                        "attackprioritydistancemodifier" => {
                            self.priority_step = Some(line.real()?);
                        }
                        _ => {}
                    }
                    None
                }
                (Some(Inside::BuildList(side)), "structure") => {
                    let list = self
                        .build_lists
                        .get_mut(side)
                        .expect("a list is read as it opens");
                    list.push(BuildEntry {
                        object: line.value()?.to_owned(),
                        location: [0.0; 2],
                        degrees: 0.0,
                        rebuilds: 0,
                        initially_built: false,
                        automatic: false,
                    });
                    Some(Inside::Structure(side.clone()))
                }
                (Some(Inside::Structure(side)), field) => {
                    let list = self
                        .build_lists
                        .get_mut(side)
                        .expect("a list is read as it opens");
                    let entry = list.last_mut().expect("a structure is read as it opens");
                    match field {
                        "location" => entry.location = line.coord(["X", "Y"])?,
                        "angle" => entry.degrees = line.real()?,
                        "rebuilds" => entry.rebuilds = line.int()?,
                        "initiallybuilt" => entry.initially_built = line.yes()?,
                        "automaticallybuild" => entry.automatic = line.yes()?,
                        _ => {}
                    }
                    None
                }
                (Some(Inside::Side(side)), _) if word.starts_with("skillset") => {
                    let set = word["skillset".len()..]
                        .parse::<u8>()
                        .ok()
                        .filter(|set| (1..=Self::SETS).contains(set))
                        .ok_or(IniError::NotListed { line: number })?;
                    let side = side.clone();
                    let info = self
                        .sides
                        .get_mut(&side)
                        .expect("a side is read as it opens");
                    info.sets.insert(set, Vec::new());
                    Some(Inside::Set { side, number: set })
                }
                (Some(Inside::Side(side)), field) => {
                    let info = self
                        .sides
                        .get_mut(side)
                        .expect("a side is read as it opens");
                    match field {
                        "resourcegathererseasy" => info.gatherers[0] = line.int()?,
                        "resourcegatherersnormal" => info.gatherers[1] = line.int()?,
                        "resourcegatherershard" => info.gatherers[2] = line.int()?,
                        "basedefensestructure1" => {
                            info.base_defense = Some(line.value()?.to_owned());
                        }
                        _ => {}
                    }
                    None
                }
                (Some(Inside::Set { side, number: set }), "science") => {
                    let info = self.sides.get_mut(side).expect("a set's side is read");
                    let held = info.sets.get_mut(set).expect("a set is read as it opens");
                    held.push(line.value()?.to_owned());
                    None
                }
                _ => None,
            };
            stack.extend(opened);
        }
        if !stack.is_empty() {
            return Err(IniError::Unclosed);
        }
        Ok(())
    }

    /// The skill sets of `side`, in the order of their numbers, each of its sciences; none for a
    /// side of none.
    pub(crate) fn sets(&self, side: &str) -> impl Iterator<Item = &[String]> {
        self.sides
            .get(side)
            .into_iter()
            .flat_map(|info| info.sets.values().map(Vec::as_slice))
    }

    /// The information of each side, by its name.
    pub(crate) const fn sides(&self) -> &BTreeMap<String, SideAi> {
        &self.sides
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// `Data\INI\Default\AIData.ini` of the fixture install: the values of a skirmish AI's timing,
    /// of retaliation and of the attack priorities' distance, America's side, its two skill sets,
    /// and its build list of a command center and a power plant.
    pub(crate) const AI_DATA: &str = "AIData\r
  StructureSeconds = 0.0 ;  every N seconds\r
  TeamSeconds = 10\r
  Wealthy = 7000\r
  Poor = 2000\r
  StructuresWealthyRate = 2.0\r
  StructuresPoorRate = 0.6\r
  TeamsWealthyRate = 2.0\r
  TeamsPoorRate = 0.6\r
  TeamResourcesToStart = 0.1\r
  MaxRecruitRadius = 500.0\r
  SkirmishBaseDefenseExtraDistance = 150.0\r
  SupplyCenterSafeRadius = 300.0\r
  RebuildDelayTimeSeconds = 30\r
  GuardInnerModifierHuman = 1.8 ;1.1\r
  GuardOuterModifierHuman = 2.2\r
  GuardChaseUnitsDuration = 10000\r
  GuardEnemyScanRate = 500\r
  MaxRetaliationDistance = 200.0\r
  RetaliationFriendsRadius = 120.0\r
  AttackPriorityDistanceModifier = 100.0   ;The distance required to reduce attack priority by 1.\r
  SideInfo America\r
    ResourceGatherersEasy = 2\r
    ResourceGatherersNormal = 3\r
    ResourceGatherersHard = 4\r
    BaseDefenseStructure1 = AmericaPatriotBattery\r
    SkillSet1\r
      Science = SCIENCE_Paradrop1\r
      Science = SCIENCE_Paradrop2\r
    End\r
    SkillSet2\r
      Science = SCIENCE_Paradrop2\r
    End\r
  End\r
  SkirmishBuildList America\r
    Structure AmericaCommandCenter\r
      Location = X:501.25 Y:546.25\r
      Rebuilds = -1\r
      Angle = -135.00\r
      InitiallyBuilt = No\r
      AutomaticallyBuild = Yes\r
    END ;Structure AmericaCommandCenter\r
    Structure AmericaPowerPlant\r
      Location = X:770.5 Y:727.75\r
      Rebuilds = 2\r
      Angle = -45.00\r
      InitiallyBuilt = No\r
      AutomaticallyBuild = No\r
    END\r
  End\r
END\r
";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::ai_data_ini::samples::AI_DATA;

    #[test]
    fn a_side_takes_its_skill_sets_in_order_each_of_its_sciences() {
        let mut ini = AiDataIni::default();
        ini.read(AI_DATA.as_bytes()).unwrap();
        let sets: Vec<&[String]> = ini.sets("America").collect();
        assert_eq!(
            sets,
            [
                &[
                    "SCIENCE_Paradrop1".to_owned(),
                    "SCIENCE_Paradrop2".to_owned()
                ][..],
                &["SCIENCE_Paradrop2".to_owned()][..],
            ]
        );
        assert_eq!(ini.sets("China").count(), 0);
        let america = &ini.sides()["America"];
        assert_eq!(america.gatherers, [2, 3, 4]);
        assert_eq!(
            america.base_defense.as_deref(),
            Some("AmericaPatriotBattery")
        );
        assert_eq!(
            ini.build_lists["America"],
            [
                BuildEntry {
                    object: "AmericaCommandCenter".to_owned(),
                    location: [501.25, 546.25],
                    degrees: -135.0,
                    rebuilds: -1,
                    initially_built: false,
                    automatic: true,
                },
                BuildEntry {
                    object: "AmericaPowerPlant".to_owned(),
                    location: [770.5, 727.75],
                    degrees: -45.0,
                    rebuilds: 2,
                    initially_built: false,
                    automatic: false,
                },
            ]
        );
        assert_eq!(
            ini.skirmish,
            SkirmishAi {
                structure_s: Some(0.0),
                team_s: Some(10.0),
                wealthy: Some(7000.0),
                poor: Some(2000.0),
                structures_wealthy_rate: Some(2.0),
                structures_poor_rate: Some(0.6),
                teams_wealthy_rate: Some(2.0),
                teams_poor_rate: Some(0.6),
                team_resources_to_start: Some(0.1),
                recruit_radius: Some(500.0),
                defense_distance: Some(150.0),
                supply_safe_radius: Some(300.0),
                rebuild_delay_s: Some(30),
            }
        );
        // The retaliation's and the guard's values, each its line's; the return's scan, which the
        // file does not give, none.
        assert_eq!(
            ini.human,
            HumanAi {
                distance: Some(200.0),
                radius: Some(120.0),
                chase_ms: Some(10_000),
                inner: Some(1.8),
                outer: Some(2.2),
                scan_ms: Some(500),
                return_scan_ms: None,
            }
        );
        assert_eq!(ini.priority_step, Some(100.0));
        // A set read again starts again, and a build list read again replaces the side's; a side
        // read again keeps what the new file does not give.
        ini.read(
            b"AIData\n SideInfo America\n  SkillSet1\n   Science = A\n  End\n End\n \
            SkirmishBuildList America\n  Structure A\n  End\n End\nEnd\n",
        )
        .unwrap();
        assert_eq!(ini.sets("America").next(), Some(&["A".to_owned()][..]));
        assert_eq!(ini.sides()["America"].gatherers, [2, 3, 4]);
        let [only] = &*ini.build_lists["America"] else {
            panic!("one structure");
        };
        assert_eq!(only.object, "A");
        assert_eq!(only.location, [0.0; 2]);
        let fails = |text: &[u8]| AiDataIni::default().read(text).unwrap_err();
        assert_eq!(
            fails(b"AIData\n SideInfo A\n  SkillSet6\n  End\n End\nEnd\n"),
            IniError::NotListed { line: 3 }
        );
        assert_eq!(fails(b"Weapon A\nEnd\n"), IniError::NotBlock { line: 1 });
        assert_eq!(fails(b"AIData\nEnd\nEnd\n"), IniError::StrayEnd { line: 3 });
        assert_eq!(fails(b"AIData\n SideInfo A\n"), IniError::Unclosed);
    }
}
