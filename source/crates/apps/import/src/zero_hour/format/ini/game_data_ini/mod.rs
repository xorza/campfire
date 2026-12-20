use std::num::NonZeroU32;

use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::battle_plan::BattlePlan;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::fx_list_ini::ShakeKind;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, IniText};
use crate::zero_hour::format::ini::weapon_bonus::{BonusCondition, BonusField, WeaponBonusLine};

/// What the import reads of Zero Hour's `GameData.ini` files, as `GlobalData` reads them: each
/// field from the game's default until a file sets it, a later file's value replacing an earlier
/// one.
#[derive(Debug)]
pub(crate) struct GameDataIni {
    pub(crate) terrain: TerrainDraw,
    /// `CameraPitch` and `CameraYaw`, in degrees.
    pub(crate) camera_pitch: f32,
    pub(crate) camera_yaw: f32,
    /// `CameraHeight`: how far over the ground it starts at the game's view is.
    pub(crate) camera_height: f32,
    pub(crate) min_camera_height: f32,
    pub(crate) max_camera_height: f32,
    pub(crate) horizontal_scroll: f32,
    pub(crate) vertical_scroll: f32,
    /// `KeyboardDefaultScrollSpeedFactor`: the player's scroll factor until their options set one.
    pub(crate) default_scroll: f32,
    /// `KeyboardCameraRotateSpeed`: radians a frame of the game's 30.
    pub(crate) rotate_speed: f32,
    /// `NumberGlobalLights`: the lights the terrain and the objects are drawn in, of the three
    /// each map gives.
    global_lights: usize,
    /// `ValuePerSupplyBox`: the money a supply box pays.
    pub(crate) box_value: NonZeroU32,
    /// `UnitDamagedThreshold` and `UnitReallyDamagedThreshold`: the shares of its most life at or
    /// below which an object is damaged and really damaged (`calcDamageState`).
    pub(crate) damaged_threshold: f32,
    pub(crate) really_damaged_threshold: f32,
    /// `MaxParticleCount`: the most particles alive at once.
    pub(crate) max_particles: u32,
    /// The systems a body spreads over its model's bones of their prefixes, by `BodySystem`'s
    /// order: `AutoFireParticleSmall`, `Medium`, `Large`, `AutoSmokeParticleSmall`, `Medium`,
    /// `Large`, then `AutoAflameParticle`, each of its `Prefix`, `System` and `Max`
    /// (`ActiveBody::updateBodyParticleSystems`).
    pub(crate) body_systems: [BodySystem; 7],
    /// What shows over a unit as its level rises (`Object::createVeterancyLevelFX`).
    pub(crate) level_gain: LevelGain,
    /// `MaxTunnelCapacity`: how many riders a player's tunnel network holds, 0 by default.
    pub(crate) tunnel_capacity: u32,
    /// `Gravity`: the acceleration a falling object takes, in world units a second squared, as
    /// `parseAccelerationReal` reads it; the game's default is −1 a frame squared.
    pub(crate) gravity: f32,
    /// `GroundStiffness`: the share of a falling object's speed down the ground takes as it
    /// lands (`PhysicsBehavior::handleBounce`).
    pub(crate) ground_stiffness: f32,
    /// `MakeTrackMarks`: whether a tread lays a track.
    pub(crate) track_marks: bool,
    /// `MaxTerrainTracks`: the most tracks laid at once.
    pub(crate) most_tracks: u16,
    /// `SellPercentage`, as `parsePercentToReal` reads it, a fraction of 1: the share of its cost
    /// a sold object of no `RefundValue` gives back.
    pub(crate) sell_share: f32,
    /// `ShroudColor`, and the levels of a clear, a fogged and a shrouded cell, `ClearAlpha`,
    /// `FogAlpha` and `ShroudAlpha`, each a byte (`W3DShroud::setShroudLevel`).
    pub(crate) shroud_color: [u8; 3],
    pub(crate) shroud_levels: [u8; 3],
    /// The bonuses of a veteran, an elite and a heroic object, of the global `WeaponBonus`
    /// lines and `HealthBonus_Veteran`, `_Elite` and `_Heroic`, each 1 by default, as the
    /// game's `WeaponBonusSet` and `GlobalData` start them.
    pub(crate) veterancy: [VeterancyBonus; 3],
    /// The bonuses of a single player match's objects, of the global `WeaponBonus` lines of
    /// `SOLO_HUMAN_*` and `SOLO_AI_*`, and `HumanSoloPlayerHealthBonus_*` and
    /// `AISoloPlayerHealthBonus_*`.
    pub(crate) solo: SoloBonuses,
    /// The bonus of a garrisoned object, of the global `WeaponBonus` lines of `GARRISONED`.
    pub(crate) garrison: GarrisonBonus,
    /// What a propaganda tower multiplies its units' rate of fire by, of the global `WeaponBonus`
    /// lines of `ENTHUSIASTIC` and of `SUBLIMINAL`, each 1 by default.
    pub(crate) enthusiastic_rate: f32,
    pub(crate) subliminal_rate: f32,
    /// What a shot at a target of the status `FAERIE_FIRE` multiplies its shooter's rate of fire
    /// by, of the global `WeaponBonus` line of `TARGET_FAERIE_FIRE`, 1 by default.
    pub(crate) faerie_fire_rate: f32,
    /// What Frenzy's three levels multiply a weapon's damage by, of the global `WeaponBonus` lines
    /// of `FRENZY_ONE`, `FRENZY_TWO` and `FRENZY_THREE`, each 1 by default.
    pub(crate) frenzy_damage: [f32; 3],
    /// What a horde, Nationalism and Fanaticism multiply a member's rate of fire by, of the
    /// global `WeaponBonus` lines of `HORDE`, `NATIONALISM` and `FANATICISM`, each 1 by default.
    pub(crate) morale_rates: MoraleRates,
    /// What each battle plan multiplies its members' weapons by, of the global `WeaponBonus`
    /// lines of its `BATTLEPLAN_*` condition, by the plan's place.
    pub(crate) plan_bonuses: [PlanBonus; BattlePlan::ALL.len()],
    /// `BaseRegenHealthPercentPerSecond`, as `parsePercentToReal` reads it, the share of its most
    /// life a base's building regains a second, and `BaseRegenDelay`, the milliseconds it must go
    /// undamaged first, each 0 by default.
    pub(crate) base_regen_share: f32,
    pub(crate) base_regen_ms: f32,
    /// `StandardMinefieldDistance`: how far from its object's center a minefield's rings reach
    /// when its module names no `DistanceAroundObject`, 40 by default.
    pub(crate) minefield_distance: f32,
    /// A short player's production speed: `MinLowEnergyProductionSpeed`,
    /// `MaxLowEnergyProductionSpeed` and `LowEnergyPenaltyModifier` (`calcTimeToBuild`).
    pub(crate) low_energy: LowEnergy,
    /// The control bar's power bar: `PowerBarBase`, `PowerBarIntervals` and `PowerBarYellowRange`
    /// (`W3DPowerDraw`).
    pub(crate) power_bar: IniPowerBar,
    /// The view's shakes: each kind's intensity, `ShakeSubtleIntensity` to
    /// `ShakeCineInsaneIntensity`, by `ShakeKind`'s order, `MaxShakeIntensity` and
    /// `MaxShakeRange` (`W3DView::shake`).
    pub(crate) shakes: IniShakes,
    /// The flash of an object as it is selected (`Drawable::flashAsSelected`).
    pub(crate) selection_flash: IniSelectionFlash,
}

/// The flash of an object as it is selected: `SelectionFlashSaturationFactor`, from 0 to 4, 0.5 by
/// default, which `Drawable::saturateRGB` multiplies its color by, less half of it; and
/// `SelectionFlashHouseColor`, whether its color is its house's, else white, white by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniSelectionFlash {
    pub(crate) saturation: f32,
    pub(crate) house_color: bool,
}

/// The view's shakes: each kind's intensity, by `ShakeKind`'s order, the most the view's
/// intensity reaches, and the range past which a shake adds none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniShakes {
    pub(crate) intensities: [f32; 6],
    pub(crate) most: f32,
    pub(crate) range: f32,
}

/// The 2D animation that shows over a unit as its level rises, `LevelGainAnimationName`, the
/// seconds it shows, `LevelGainAnimationTime`, and how far it rises a second,
/// `LevelGainAnimationZRise`; of no name, 0 and 0 by default.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LevelGain {
    pub(crate) animation: String,
    pub(crate) seconds: f32,
    pub(crate) rise: f32,
}

/// A system a body spreads over its model's bones: their prefix, the system's name and the most
/// of it, of no prefix, no name and none by default.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BodySystem {
    pub(crate) prefix: String,
    pub(crate) system: String,
    pub(crate) most: i32,
}

impl BodySystem {
    /// The words of each system's fields, by their order, each the prefix of its `Prefix`,
    /// `System` and `Max`.
    const WORDS: [&str; 7] = [
        "autofireparticlesmall",
        "autofireparticlemedium",
        "autofireparticlelarge",
        "autosmokeparticlesmall",
        "autosmokeparticlemedium",
        "autosmokeparticlelarge",
        "autoaflameparticle",
    ];
}

/// A short player's production speed's bounds and its penalty, each 0 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LowEnergy {
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) penalty: f32,
}

/// The power bar's base of logarithm, its intervals over its width, and the margin within which
/// it shows yellow, 7, 3 and 5 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniPowerBar {
    pub(crate) base: i32,
    pub(crate) intervals: f32,
    pub(crate) yellow_range: i32,
}

/// What a garrison multiplies its riders' weapons' range and damage by, each 1 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GarrisonBonus {
    pub(crate) range: f32,
    pub(crate) damage: f32,
}

/// What a battle plan multiplies its members' weapons' damage, range and rate of fire by, each 1
/// by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlanBonus {
    pub(crate) damage: f32,
    pub(crate) range: f32,
    pub(crate) rate_of_fire: f32,
}

impl PlanBonus {
    /// No bonus.
    const NONE: Self = Self {
        damage: 1.0,
        range: 1.0,
        rate_of_fire: 1.0,
    };
}

/// What a horde member's morale multiplies its rate of fire by: its horde's, its player's
/// Nationalism's and its Fanaticism's, each 1 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MoraleRates {
    pub(crate) horde: f32,
    pub(crate) nationalism: f32,
    pub(crate) fanaticism: f32,
}

/// What a level of veterancy multiplies: its weapons' damage and rate of fire, and its most
/// health.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VeterancyBonus {
    pub(crate) damage: f32,
    pub(crate) rate_of_fire: f32,
    pub(crate) health: f32,
}

impl VeterancyBonus {
    /// No bonus.
    const NONE: Self = Self {
        damage: 1.0,
        rate_of_fire: 1.0,
        health: 1.0,
    };
}

/// What a single player match's difficulty multiplies of an object's: its weapons' rate of fire and
/// its most health, each 1 by default (`Player::friend_applyDifficultyBonusesForObject`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SoloBonus {
    pub(crate) rate_of_fire: f32,
    pub(crate) health: f32,
}

/// What each difficulty, easy, normal and hard, multiplies of a person's objects and of an AI's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SoloBonuses {
    pub(crate) person: [SoloBonus; 3],
    pub(crate) ai: [SoloBonus; 3],
}

impl SoloBonus {
    /// No bonus.
    const NONE: Self = Self {
        rate_of_fire: 1.0,
        health: 1.0,
    };
}

impl SoloBonuses {
    /// The bonus of the weapons' `condition`; none of a condition of no difficulty.
    const fn of_condition(&mut self, condition: BonusCondition) -> Option<&mut SoloBonus> {
        match condition {
            BonusCondition::SoloHumanEasy => Some(&mut self.person[0]),
            BonusCondition::SoloHumanNormal => Some(&mut self.person[1]),
            BonusCondition::SoloHumanHard => Some(&mut self.person[2]),
            BonusCondition::SoloAiEasy => Some(&mut self.ai[0]),
            BonusCondition::SoloAiNormal => Some(&mut self.ai[1]),
            BonusCondition::SoloAiHard => Some(&mut self.ai[2]),
            _ => None,
        }
    }

    /// The bonus whose health the field `word` gives; none of another field.
    fn of_health(&mut self, word: &str) -> Option<&mut SoloBonus> {
        let (side, level) = word.split_once("soloplayerhealthbonus_")?;
        let side = match side {
            "human" => &mut self.person,
            "ai" => &mut self.ai,
            _ => return None,
        };
        let at = ["easy", "normal", "hard"]
            .iter()
            .position(|&of| of == level)?;
        Some(&mut side[at])
    }
}

/// What the terrain's conversion reads of `GameData.ini`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TerrainDraw {
    /// `AdjustCliffTextures`: a steep cell's tile is stretched to its slope, by its cliff UVs or
    /// by its heights.
    pub(crate) adjust_cliff_textures: bool,
    /// `Use3WayTerrainBlends`: a cell draws its third blend.
    pub(crate) three_way_blends: bool,
}

impl Default for GameDataIni {
    /// The game's defaults.
    fn default() -> Self {
        Self {
            terrain: TerrainDraw {
                adjust_cliff_textures: false,
                three_way_blends: true,
            },
            camera_pitch: 0.0,
            camera_yaw: 0.0,
            camera_height: 0.0,
            min_camera_height: 100.0,
            max_camera_height: 300.0,
            horizontal_scroll: 1.0,
            vertical_scroll: 1.0,
            default_scroll: 0.5,
            rotate_speed: 0.1,
            global_lights: 3,
            box_value: NonZeroU32::new(100).expect("100 is no zero"),
            damaged_threshold: 0.5,
            really_damaged_threshold: 0.1,
            max_particles: 0,
            body_systems: Default::default(),
            level_gain: LevelGain::default(),
            tunnel_capacity: 0,
            gravity: -(game_frames::PER_SECOND * game_frames::PER_SECOND),
            ground_stiffness: 0.5,
            track_marks: false,
            most_tracks: 0,
            sell_share: 1.0,
            shroud_color: [u8::MAX; 3],
            shroud_levels: [255, 127, 0],
            veterancy: [VeterancyBonus::NONE; 3],
            solo: SoloBonuses {
                person: [SoloBonus::NONE; 3],
                ai: [SoloBonus::NONE; 3],
            },
            garrison: GarrisonBonus {
                range: 1.0,
                damage: 1.0,
            },
            enthusiastic_rate: 1.0,
            subliminal_rate: 1.0,
            faerie_fire_rate: 1.0,
            frenzy_damage: [1.0; 3],
            morale_rates: MoraleRates {
                horde: 1.0,
                nationalism: 1.0,
                fanaticism: 1.0,
            },
            plan_bonuses: [PlanBonus::NONE; BattlePlan::ALL.len()],
            base_regen_share: 0.0,
            base_regen_ms: 0.0,
            minefield_distance: 40.0,
            low_energy: LowEnergy {
                min: 0.0,
                max: 0.0,
                penalty: 0.0,
            },
            power_bar: IniPowerBar {
                base: 7,
                intervals: 3.0,
                yellow_range: 5,
            },
            shakes: IniShakes {
                intensities: [0.5, 1.0, 2.5, 5.0, 8.0, 12.0],
                most: 10.0,
                range: 150.0,
            },
            selection_flash: IniSelectionFlash {
                saturation: 0.5,
                house_color: false,
            },
        }
    }
}

impl IniShakes {
    /// The intensity of a shake of `kind`.
    pub(crate) const fn intensity(&self, kind: ShakeKind) -> f32 {
        let at = match kind {
            ShakeKind::Subtle => 0,
            ShakeKind::Normal => 1,
            ShakeKind::Strong => 2,
            ShakeKind::Severe => 3,
            ShakeKind::CineExtreme => 4,
            ShakeKind::CineInsane => 5,
        };
        self.intensities[at]
    }
}

impl GameDataIni {
    /// The most lights the game draws a map in (`MAX_GLOBAL_LIGHTS`).
    const MOST_LIGHTS: usize = 3;

    /// Reads one INI file of `GameData` blocks.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes)
            .lines()
            .blocks(BlockKinds::One("gamedata"))
        {
            for line in &block?.fields {
                match line.word() {
                    "adjustclifftextures" => self.terrain.adjust_cliff_textures = line.yes()?,
                    // Any count but 0 draws the third blend, as the game tests it.
                    "use3wayterrainblends" => self.terrain.three_way_blends = line.int()? != 0,
                    "numbergloballights" => {
                        // The game keeps three lights a map, and draws past none it keeps.
                        let lights = line.int()?;
                        self.global_lights = usize::try_from(lights)
                            .ok()
                            .filter(|&lights| lights <= Self::MOST_LIGHTS)
                            .ok_or(IniError::Range { line: line.number })?;
                    }
                    // A box of no money, or of less, is a dock that pays nothing, which no known
                    // install ships.
                    "valuepersupplybox" => {
                        let value = u32::try_from(line.int()?).ok().and_then(NonZeroU32::new);
                        self.box_value = value.ok_or(IniError::Range { line: line.number })?;
                    }
                    "maketrackmarks" => self.track_marks = line.yes()?,
                    // The game's own note bounds the factor from 0 to 4.
                    "selectionflashsaturationfactor" => {
                        let factor = line.real()?;
                        self.selection_flash.saturation = Some(factor)
                            .filter(|factor| (0.0..=4.0).contains(factor))
                            .ok_or(IniError::Range { line: line.number })?;
                    }
                    "selectionflashhousecolor" => {
                        self.selection_flash.house_color = line.yes()?;
                    }
                    "powerbarbase" => self.power_bar.base = line.int()?,
                    "powerbaryellowrange" => self.power_bar.yellow_range = line.int()?,
                    "maxterraintracks" => {
                        let count = u16::try_from(line.int()?).ok();
                        self.most_tracks = count.ok_or(IniError::Range { line: line.number })?;
                    }
                    "maxtunnelcapacity" => {
                        let count = u32::try_from(line.int()?).ok();
                        self.tunnel_capacity =
                            count.ok_or(IniError::Range { line: line.number })?;
                    }
                    "maxparticlecount" => {
                        let count = u32::try_from(line.int()?).ok();
                        self.max_particles = count.ok_or(IniError::Range { line: line.number })?;
                    }
                    "sellpercentage" => self.sell_share = line.real()? / 100.0,
                    "levelgainanimationname" => {
                        line.value()?.clone_into(&mut self.level_gain.animation);
                    }
                    "levelgainanimationtime" => self.level_gain.seconds = line.real()?,
                    "levelgainanimationzrise" => self.level_gain.rise = line.real()?,
                    "baseregenhealthpercentpersecond" => {
                        self.base_regen_share = line.real()? / 100.0;
                    }
                    "shroudcolor" => {
                        let channels = line.int_coord(["R", "G", "B"])?;
                        for (channel, value) in self.shroud_color.iter_mut().zip(channels) {
                            *channel = u8::try_from(value)
                                .map_err(|_| IniError::Range { line: line.number })?;
                        }
                    }
                    "weaponbonus" => {
                        let WeaponBonusLine {
                            condition,
                            field,
                            value,
                        } = WeaponBonusLine::read(line)?;
                        let mut planned = BattlePlan::ALL.into_iter();
                        if let Some(plan) = planned.find(|plan| plan.condition() == condition) {
                            let bonus = &mut self.plan_bonuses[plan.index()];
                            match field {
                                BonusField::Damage => bonus.damage = value,
                                BonusField::Range => bonus.range = value,
                                BonusField::RateOfFire => bonus.rate_of_fire = value,
                                BonusField::Radius | BonusField::PreAttack => {}
                            }
                        }
                        if let (Some(solo), BonusField::RateOfFire) =
                            (self.solo.of_condition(condition), field)
                        {
                            solo.rate_of_fire = value;
                        }
                        let level = match condition {
                            BonusCondition::Veteran => Some(0),
                            BonusCondition::Elite => Some(1),
                            BonusCondition::Hero => Some(2),
                            _ => None,
                        };
                        match (level, condition, field) {
                            (Some(level), _, BonusField::Damage) => {
                                self.veterancy[level].damage = value;
                            }
                            (Some(level), _, BonusField::RateOfFire) => {
                                self.veterancy[level].rate_of_fire = value;
                            }
                            (_, BonusCondition::Enthusiastic, BonusField::RateOfFire) => {
                                self.enthusiastic_rate = value;
                            }
                            (_, BonusCondition::Subliminal, BonusField::RateOfFire) => {
                                self.subliminal_rate = value;
                            }
                            (_, BonusCondition::TargetFaerieFire, BonusField::RateOfFire) => {
                                self.faerie_fire_rate = value;
                            }
                            (_, BonusCondition::Horde, BonusField::RateOfFire) => {
                                self.morale_rates.horde = value;
                            }
                            (_, BonusCondition::Nationalism, BonusField::RateOfFire) => {
                                self.morale_rates.nationalism = value;
                            }
                            (_, BonusCondition::Fanaticism, BonusField::RateOfFire) => {
                                self.morale_rates.fanaticism = value;
                            }
                            (_, BonusCondition::FrenzyOne, BonusField::Damage) => {
                                self.frenzy_damage[0] = value;
                            }
                            (_, BonusCondition::FrenzyTwo, BonusField::Damage) => {
                                self.frenzy_damage[1] = value;
                            }
                            (_, BonusCondition::FrenzyThree, BonusField::Damage) => {
                                self.frenzy_damage[2] = value;
                            }
                            (_, BonusCondition::Garrisoned, BonusField::Damage) => {
                                self.garrison.damage = value;
                            }
                            (_, BonusCondition::Garrisoned, BonusField::Range) => {
                                self.garrison.range = value;
                            }
                            _ => {}
                        }
                    }
                    health @ ("healthbonus_veteran"
                    | "healthbonus_elite"
                    | "healthbonus_heroic") => {
                        let at = [
                            "healthbonus_veteran",
                            "healthbonus_elite",
                            "healthbonus_heroic",
                        ]
                        .iter()
                        .position(|&word| word == health)
                        .expect("one of the levels");
                        // `INI::parsePercentToReal`.
                        self.veterancy[at].health = line.real()? / 100.0;
                    }
                    word if let Some(solo) = self.solo.of_health(word) => {
                        // `INI::parsePercentToReal`.
                        solo.health = line.real()? / 100.0;
                    }
                    word if word.starts_with("auto")
                        && BodySystem::WORDS.iter().any(|head| word.starts_with(head)) =>
                    {
                        let (at, field) = (0..)
                            .zip(BodySystem::WORDS)
                            .find_map(|(at, head)| Some((at, word.strip_prefix(head)?)))
                            .expect("one of the systems");
                        let system = &mut self.body_systems[at];
                        match field {
                            "prefix" => line.value()?.clone_into(&mut system.prefix),
                            "system" => line.value()?.clone_into(&mut system.system),
                            "max" => system.most = line.int()?,
                            _ => {}
                        }
                    }
                    level @ ("clearalpha" | "fogalpha" | "shroudalpha") => {
                        let at = ["clearalpha", "fogalpha", "shroudalpha"]
                            .iter()
                            .position(|&word| word == level)
                            .expect("one of the levels");
                        self.shroud_levels[at] = u8::try_from(line.int()?)
                            .map_err(|_| IniError::Range { line: line.number })?;
                    }
                    word => {
                        let field = match word {
                            "camerapitch" => &mut self.camera_pitch,
                            "camerayaw" => &mut self.camera_yaw,
                            "cameraheight" => &mut self.camera_height,
                            "mincameraheight" => &mut self.min_camera_height,
                            "maxcameraheight" => &mut self.max_camera_height,
                            "horizontalscrollspeedfactor" => &mut self.horizontal_scroll,
                            "verticalscrollspeedfactor" => &mut self.vertical_scroll,
                            "keyboarddefaultscrollspeedfactor" => &mut self.default_scroll,
                            "keyboardcamerarotatespeed" => &mut self.rotate_speed,
                            "unitdamagedthreshold" => &mut self.damaged_threshold,
                            "unitreallydamagedthreshold" => &mut self.really_damaged_threshold,
                            "gravity" => &mut self.gravity,
                            "groundstiffness" => &mut self.ground_stiffness,
                            "minlowenergyproductionspeed" => &mut self.low_energy.min,
                            "maxlowenergyproductionspeed" => &mut self.low_energy.max,
                            "lowenergypenaltymodifier" => &mut self.low_energy.penalty,
                            "powerbarintervals" => &mut self.power_bar.intervals,
                            "baseregendelay" => &mut self.base_regen_ms,
                            "standardminefielddistance" => &mut self.minefield_distance,
                            "shakesubtleintensity" => &mut self.shakes.intensities[0],
                            "shakenormalintensity" => &mut self.shakes.intensities[1],
                            "shakestrongintensity" => &mut self.shakes.intensities[2],
                            "shakesevereintensity" => &mut self.shakes.intensities[3],
                            "shakecineextremeintensity" => &mut self.shakes.intensities[4],
                            "shakecineinsaneintensity" => &mut self.shakes.intensities[5],
                            "maxshakeintensity" => &mut self.shakes.most,
                            "maxshakerange" => &mut self.shakes.range,
                            _ => continue,
                        };
                        *field = line.real()?;
                    }
                }
            }
        }
        Ok(())
    }

    /// How many of each map's terrain lights and object lights the terrain and the objects are drawn
    /// in.
    pub(crate) const fn global_lights(&self) -> usize {
        self.global_lights
    }
}

#[cfg(test)]
mod tests;
