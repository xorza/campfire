use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use bevy_math::Vec3;
use campfire_client_files::ModelScale;
use campfire_combat::{BarrelData, UnitOffset};
use campfire_math::Num;

use crate::pose::RigidPose;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::draw_module::{DrawKind, DrawModule};
use crate::zero_hour::format::ini::object_ini::ini_animation::{AnimationFlag, IniAnimation};
use crate::zero_hour::format::ini::object_ini::ini_build::IniParking;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::looks::animation_import::AnimationEnds;
use crate::zero_hour::looks::model_assets::ModelAssets;
use crate::zero_hour::looks::model_converter::{ConvertedFiles, Converter, NamedModel};
use crate::zero_hour::looks::model_nodes::{HostNode, ModelBarrel};
use crate::zero_hour::loss::bone_drop_cause::BoneDropCause;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::part_error::PartError;
use crate::zero_hour::types::airfield_bones::{AirfieldBones, PlaceBones};
use crate::zero_hour::types::exit_bones::ExitBones;
use crate::zero_hour::types::model_bones::ModelBones;

/// The models and the animations of the looks' stage as they rest: each model converted and
/// written once, each animation a written state names converted once, with its poses at its ends,
/// and what a unit reads of a model at rest, its bones and its garrison's fire points; what each
/// drops joins the losses it is given.
#[derive(Debug)]
pub(super) struct ModelRests<'i> {
    converter: Converter<'i>,
    /// Each animation a written state names, its poses at its ends when it converted.
    animations: BTreeMap<String, Option<AnimationEnds>>,
}

/// What a unit reads of its model at rest: its turret's and weapons' bones, the width of the
/// track its treads lay, when its model names their bones, its helipad, its `HeliPark01` bone's
/// point on the ground, the game's axes, when its model names it, an airfield's places and
/// runways, its dock, its `DockAction` bone's point, when its model names it, and its drive, its
/// `DockStart` and `DockEnd` bones' points, when it names both beside its dock, its dock's waiting
/// places, the points of its `DockWaiting` bones from `01` up to the first it lacks, and its exit
/// paths.
#[derive(Debug, Default)]
pub(super) struct ModelRest {
    pub(super) bones: ModelBones,
    pub(super) track_width: Option<f32>,
    pub(super) helipad: Option<[f32; 2]>,
    pub(super) airfield: Option<AirfieldBones>,
    pub(super) dock: Option<[f32; 2]>,
    pub(super) drive: Option<[[f32; 2]; 2]>,
    pub(super) waiting: Vec<[f32; 2]>,
    pub(super) exit_bones: ExitBones,
}

/// The bone an airfield makes a helicopter at (`ParkingPlaceBehavior::exitObjectViaDoor`).
const HELIPAD: &str = "HeliPark01";

/// The bones a container's rider comes out at and walks to, each numbered from `01` on for a
/// container of more than one exit path (`OpenContain::exitObjectViaDoor`).
const EXIT_START: &str = "ExitStart";
const EXIT_END: &str = "ExitEnd";

/// The bone a gatherer docks at (`DockUpdate`'s `DockAction`).
const DOCK_ACTION: &str = "DockAction";

/// The bones a gatherer enters a dock at and leaves it by (`DockUpdate`'s `DockStart` and
/// `DockEnd`).
const DOCK_DRIVE: [&str; 2] = ["DockStart", "DockEnd"];

/// The bones a dock's waiting gatherers stand at, each numbered from `01` on, as
/// `DockUpdate::loadDockPositions` reads its approach positions.
const DOCK_WAITING: &str = "DockWaiting";

/// The most numbered bones a model names, as a bone's number takes two digits.
const MOST_NUMBERED: u32 = 99;

/// The most fire points a garrison holds, `GarrisonContain`'s `MAX_GARRISON_POINTS`.
const MOST_FIRE_POINTS: usize = 40;

/// The width of one tread, which the game adds to the span of a model's tread bones for its
/// track's width (`W3DTerrainTracks.cpp`, `DEFAULT_TRACK_WIDTH`).
const TREAD_WIDTH: f32 = 4.0;

/// A model as it rests: the draw module that draws it, its name, and its pivots' poses as its
/// default state's first animation places them.
#[derive(Debug)]
struct AtRest<'d> {
    draw: &'d DrawModule,
    model: &'d str,
    pristine: Vec<RigidPose>,
}

impl<'i> ModelRests<'i> {
    /// The rests of the models of `assets`, none converted yet.
    pub(super) const fn new(assets: ModelAssets<'i>) -> Self {
        Self {
            converter: Converter::new(assets),
            animations: BTreeMap::new(),
        }
    }

    /// What the model `name`, in lowercase, gives its looks, which it converts and writes the
    /// first time it is named.
    pub(super) fn model(
        &mut self,
        name: &str,
        losses: &mut LossLog,
    ) -> Result<&NamedModel, ZeroHourError> {
        self.converter.model(name, losses)
    }

    /// Its converter, which a wreck's model converts by as a look's.
    pub(super) const fn converter(&mut self) -> &mut Converter<'i> {
        &mut self.converter
    }

    /// The models and the animations it converted, and the assets it read, its stage over.
    pub(super) fn converted(self) -> ConvertedFiles<'i> {
        self.converter.into_converted()
    }

    /// The pose at rest, on W3D's axes, of the node `bone` of the model `at_rest` gives of
    /// `draws`, where a model drawn at that bone stands; none of a model the package lacks or a
    /// bone it lacks.
    pub(super) fn rest_pose(
        &mut self,
        draws: &[DrawModule],
        bone: &str,
        losses: &mut LossLog,
    ) -> Result<Option<RigidPose>, ZeroHourError> {
        let Some(rest) = self.at_rest(draws, losses)? else {
            return Ok(None);
        };
        let NamedModel::Nodes { nodes, .. } = self.model(rest.model, losses)? else {
            return Ok(None);
        };
        Ok(nodes.pivot_rest(bone, &rest.pristine))
    }

    /// `draws`' first module of the `W3DModelDraw` family, its default state's model, and that
    /// model's pivots' poses as the state's first animation places them; none of a module of no
    /// model, or of a model the package lacks.
    fn at_rest<'d>(
        &mut self,
        draws: &'d [DrawModule],
        losses: &mut LossLog,
    ) -> Result<Option<AtRest<'d>>, ZeroHourError> {
        let drawn = draws.iter().find(|draw| draw.kind == DrawKind::Family);
        let Some((draw, model)) = drawn.and_then(|draw| Some((draw, draw.model.as_deref()?)))
        else {
            return Ok(None);
        };
        let default = draw
            .states()
            .next()
            .expect("a module has its default state");
        let animated = self.rested(default.animation, losses)?;
        let NamedModel::Nodes { nodes, .. } = self.model(model, losses)? else {
            return Ok(None);
        };
        let pristine = nodes.pristine(animated.as_deref());
        Ok(Some(AtRest {
            draw,
            model,
            pristine,
        }))
    }

    /// The poses at its ends of the animation `name`, which it converts and writes the first time
    /// a written state names it; none when it does not convert.
    pub(super) fn animation_ends(
        &mut self,
        name: &str,
        losses: &mut LossLog,
    ) -> Result<Option<&AnimationEnds>, ZeroHourError> {
        let ends = match self.animations.entry(name.to_owned()) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => new.insert(self.converter.animation(name, losses)?),
        };
        Ok(ends.as_ref())
    }

    /// What a unit of `boned`'s draws, at its scale, reads of its model, `parking` its airfield's: of its first module of the
    /// `W3DModelDraw` family, its default state's model as its first animation places it, its
    /// turret's and its pitch's pivots, each weapon slot's barrels of the launch bones of its
    /// state drawn as the slot fires, as `firing_launches` finds them, and its
    /// track's width, the span of its `TREADFX01` and `TREADFX02` bones and one tread's, as
    /// `computeTrackSpacing` measures it; none of a model the package lacks. Dropped for a bone
    /// past the engine's bound.
    pub(super) fn bones(
        &mut self,
        boned: &IniObject,
        parking: Option<IniParking>,
        losses: &mut LossLog,
    ) -> Result<ModelRest, PartError<BoneDropCause>> {
        let scale = boned.scale();
        let Some(AtRest {
            draw,
            model,
            pristine,
        }) = self.at_rest(boned.draws(), losses)?
        else {
            return Ok(ModelRest::default());
        };
        let NamedModel::Nodes { nodes, .. } = self.model(model, losses)? else {
            return Ok(ModelRest::default());
        };
        let pivot = |bone: Option<&String>| {
            let at = bone.and_then(|bone| nodes.pivot_point(bone, &pristine));
            at.map(|at| unit_offset(at * scale.get())).transpose()
        };
        let pivots = ModelBones {
            pivot: pivot(draw.turret.as_ref())?,
            pitch_pivot: pivot(draw.turret_pitch.as_ref())?,
            barrels: Default::default(),
        };
        let track_width =
            (nodes.tread_span(&pristine)).map(|span| span * scale.get() + TREAD_WIDTH);
        // A pivot's point is on the engine's axes, its `z` the game's `−y`.
        let ground = |at: Vec3| [at.x * scale.get(), -at.z * scale.get()];
        let helipad = (nodes.pivot_point(HELIPAD, &pristine)).map(ground);
        let dock = (nodes.pivot_point(DOCK_ACTION, &pristine)).map(ground);
        let [start, end] = DOCK_DRIVE.map(|bone| nodes.pivot_point(bone, &pristine).map(ground));
        let drive = dock
            .and_then(|_| start.zip(end))
            .map(|(start, end)| [start, end]);
        let waiting = (1..=MOST_NUMBERED)
            .map_while(|number| {
                let bone = format!("{DOCK_WAITING}{number:02}");
                nodes.pivot_point(&bone, &pristine).map(ground)
            })
            .collect();
        let path = |suffix: &str| {
            let [start, end] = [EXIT_START, EXIT_END].map(|bone| {
                nodes
                    .pivot_point(&format!("{bone}{suffix}"), &pristine)
                    .map(ground)
            });
            Some([start?, end?])
        };
        let exit_bones = ExitBones {
            single: path(""),
            numbered: (1..=MOST_NUMBERED)
                .map_while(|number| path(&format!("{number:02}")))
                .collect(),
        };
        let airfield = parking.and_then(|parking| {
            let point = |name: String| nodes.pivot_point(&name, &pristine).map(ground);
            let mut places = Vec::new();
            for row in 1..=parking.rows {
                for col in 1..=parking.cols {
                    let hangar = format!("Runway{col}Park{row}Han");
                    let (parked, hangar) = if parking.hangars {
                        (hangar, None)
                    } else {
                        (format!("Runway{col}Parking{row}"), point(hangar))
                    };
                    let [at, way] = nodes.pivot_pose(&parked, &pristine)?;
                    places.push(PlaceBones {
                        at: ground(at),
                        angle: libm::atan2f(-way.z, way.x).to_degrees(),
                        hangar,
                        prep: point(format!("Runway{col}Prep{row}"))?,
                        runway: col - 1,
                    });
                }
            }
            let runways = (1..=parking.cols).map(|col| {
                Some([
                    point(format!("RunwayStart{col}"))?,
                    point(format!("RunwayEnd{col}"))?,
                ])
            });
            Some(AirfieldBones {
                places,
                runways: runways.collect::<Option<_>>()?,
            })
        });
        let launches = self.firing_launches(draw, HostNode::OWN, losses)?;
        let mut barrels: [Vec<BarrelData>; 3] = Default::default();
        for (of_slot, launches) in barrels.iter_mut().zip(launches) {
            for barrel in launches {
                of_slot.push(barrel_data(barrel, scale)?);
            }
        }
        Ok(ModelRest {
            bones: ModelBones { barrels, ..pivots },
            track_width,
            helipad,
            waiting,
            airfield,
            dock,
            drive,
            exit_bones,
        })
    }

    /// The launches of each weapon slot of `draw`, of the model drawn at `host`: of its state
    /// drawn as the slot fires, its `FIRING_` and its `USING_WEAPON_` set, as its bones stand at
    /// rest, as `getProjectileLaunchOffset` takes the pristine bones of the state its logic's
    /// flags find, which `setFiringConditionForCurrentWeapon` sets before each shot; none of a
    /// slot whose state draws no model, or a model the package lacks.
    pub(super) fn firing_launches(
        &mut self,
        draw: &DrawModule,
        host: HostNode,
        losses: &mut LossLog,
    ) -> Result<[Vec<ModelBarrel>; 3], ZeroHourError> {
        let mut launches: [Vec<ModelBarrel>; 3] = Default::default();
        for (of_slot, slot) in launches.iter_mut().zip(WeaponSlot::ALL) {
            let firing = slot.firing();
            let state = draw.best_state(|flag| firing.contains(&flag));
            let Some(model) = state.drawn.model else {
                continue;
            };
            let animated = self.rested(state.animation, losses)?;
            let NamedModel::Nodes { nodes, .. } = self.model(model, losses)? else {
                continue;
            };
            let pristine = nodes.pristine(animated.as_deref());
            *of_slot = nodes.launches(&state.drawn.look.weapons[slot.index()], &pristine, host);
        }
        Ok(launches)
    }

    /// The poses of a state of `animation` as its bones stand at rest: its first animation's at
    /// its first frame, or its last of `PRISTINE_BONE_POS_IN_FINAL_FRAME`, as
    /// `validateCachedBones` sets them; none for a state of no animation the package holds.
    pub(super) fn rested(
        &mut self,
        animation: &IniAnimation,
        losses: &mut LossLog,
    ) -> Result<Option<Vec<RigidPose>>, ZeroHourError> {
        let ends = match animation.clips.first() {
            Some(clip) => self.animation_ends(&clip.name, losses)?,
            None => None,
        };
        let last = animation.flags.holds(AnimationFlag::PristineFinal);
        Ok(ends.map(|ends| {
            let end = if last { &ends.last } else { &ends.first };
            end.clone()
        }))
    }

    /// The fire points of a garrison of `boned`'s draws, at its scale, on the ground in its object's frame,
    /// the game's axes, as `loadGarrisonPoints` reads its points while garrisoned and undamaged:
    /// of each module of the `W3DModelDraw` family in turn, the bones `FIREPOINT01` on of the model
    /// of its state drawn while garrisoned, up to the first it lacks, as that state's bones stand
    /// at rest, `MOST_FIRE_POINTS` at most (`Drawable::getPristineBonePositions`); none of a model
    /// the package lacks.
    pub(super) fn fire_points(
        &mut self,
        boned: &IniObject,
        losses: &mut LossLog,
    ) -> Result<Vec<[f32; 2]>, ZeroHourError> {
        let (draws, scale) = (boned.draws(), boned.scale());
        let mut points = Vec::new();
        for draw in draws.iter().filter(|draw| draw.kind == DrawKind::Family) {
            let state = draw.best_state(|flag| flag == "garrisoned");
            let Some(model) = state.drawn.model else {
                continue;
            };
            let animated = self.rested(state.animation, losses)?;
            let NamedModel::Nodes { nodes, .. } = self.model(model, losses)? else {
                continue;
            };
            let pristine = nodes.pristine(animated.as_deref());
            for number in 1.. {
                if points.len() == MOST_FIRE_POINTS {
                    return Ok(points);
                }
                let bone = format!("FIREPOINT{number:02}");
                let Some(at) = nodes.pivot_point(&bone, &pristine) else {
                    break;
                };
                points.push([at.x * scale.get(), -at.z * scale.get()]);
            }
        }
        Ok(points)
    }
}

/// `values` in the engine's numbers; a bone past its bound for one no number holds.
pub(super) fn numbers(values: Vec3) -> Result<[Num; 3], BoneDropCause> {
    let number = |value: f32| game_float::to_num(value).map_err(|_| BoneDropCause::Bound);
    let [x, y, z] = values.to_array().map(number);
    Ok([x?, y?, z?])
}

/// The point `at` of a unit's frame, in the game's units; a bone past the engine's bound for one
/// its frame does not hold.
pub(super) fn unit_offset(at: Vec3) -> Result<UnitOffset, BoneDropCause> {
    UnitOffset::new(numbers(at)?).ok_or(BoneDropCause::Bound)
}

/// `barrel` of its unit's frame at `scale`; a bone past the engine's bound for a point its frame
/// does not hold, or a way that is no direction.
pub(super) fn barrel_data(
    barrel: ModelBarrel,
    scale: ModelScale,
) -> Result<BarrelData, BoneDropCause> {
    let at = unit_offset(barrel.at * scale.get())?;
    BarrelData::new(at, numbers(barrel.way)?).ok_or(BoneDropCause::Bound)
}
