use std::collections::BTreeMap;

use campfire_client_files::{
    AnimationMode, ClientModel, ClientUnit, ClipRounds, ConditionTest, FireBone, LookDraw,
    LookShown, LookState, LookTransition, LookVariant, LookVariation, MarkedClips, ModelScale,
    ModelTop, NodeUpgrade, ObjectLook, Ridden, SpeedRange, StartFrame, StateAnimation, StateBone,
    StateClip, StatePlay, StateSystem, SystemBones, Tire, TireLook,
};
use campfire_combat::BarrelData;
use campfire_common::DeclaredName;
use campfire_math::Num;

use crate::zero_hour::error::{NameSpace, ZeroHourError};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::draw_module::{
    DrawKind, DrawModule, DrawnState, HideShow, StateLook,
};
use crate::zero_hour::format::ini::object_ini::ini_animation::{
    AnimationFlag, IniAnimation, IniMode,
};
use crate::zero_hour::format::ini::object_ini::ini_contain::ContainClass;
use crate::zero_hour::format::ini::object_ini::ini_object::{IniObject, PlacedAs};
use crate::zero_hour::format::ini::object_ini::ini_recoil::IniRecoil;
use crate::zero_hour::format::ini::object_ini::ini_truck::TireBone;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::UpgradeEffect;
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::format::ini::particle_system_ini::ParticleSystemIni;
use crate::zero_hour::format::look_conditions::LookConditions;
use crate::zero_hour::install::game_path;
use crate::zero_hour::looks::barrel_recoil::BarrelRecoil;
use crate::zero_hour::looks::breeze::Breeze;
use crate::zero_hour::looks::carried_structure::CarriedStructure;
use crate::zero_hour::looks::damage_import::{DamageBones, DamageImport};
use crate::zero_hour::looks::draw_sets::DrawSets;
use crate::zero_hour::looks::look_flags::{FlagCondition, LookFlags};
use crate::zero_hour::looks::model_assets::ModelAssets;
use crate::zero_hour::looks::model_converter::{ConvertedFiles, NamedModel};
use crate::zero_hour::looks::model_nodes::{HostNode, NodeChanges};
use crate::zero_hour::looks::model_rests::{ModelRest, ModelRests, barrel_data};
use crate::zero_hour::looks::wreck_import::{WreckImport, WreckSources};
use crate::zero_hour::loss::bone_drop_cause::BoneDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::dropped_states::DroppedStates;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::part_error::PartError;
use crate::zero_hour::loss::state_drop_cause::StateDropCause;
use crate::zero_hour::rules::claimed_names::ClaimedNames;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::carried_look::{CarriedLook, CarriedParts};
use crate::zero_hour::types::exit_bones::ExitBones;
use crate::zero_hour::types::import_names::ImportNames;
use crate::zero_hour::types::model_bones::ModelBones;
use crate::zero_hour::types::stores::Stores;
use crate::zero_hour::types::upgrade_tag;

/// The models and the animations of an import and the client's looks of the objects, of
/// `client/units.toml`: each model converted once, at `client/models/<name>.glb`, and each
/// animation a unit's look names once, at `client/animations/<name>.glb`, held for the write once
/// a look or an effect names it; the nodes each model's looks read; and the stores of the import,
/// lent for the looks' stage, which take what each type reads of its model and what the looks
/// drop: the models the package lacks, the animations, the states and the bones.
#[derive(Debug)]
pub(crate) struct LooksImport<'i, 's> {
    models: ModelRests<'i>,
    conditions: BTreeMap<DeclaredName, ConditionTest>,
    stores: &'s mut Stores,
}

/// The looks of an import's `client/units.toml`, which later stages complete before the import
/// writes them, and the width of the track each look's treads lay, of the looks whose model names
/// its treads' bones.
#[derive(Debug)]
pub(crate) struct ImportedLooks {
    pub(crate) units: BTreeMap<DeclaredName, ClientUnit>,
    pub(crate) conditions: BTreeMap<DeclaredName, ConditionTest>,
    pub(crate) objects: BTreeMap<DeclaredName, ObjectLook>,
    pub(crate) track_widths: BTreeMap<DeclaredName, f32>,
}

impl<'i, 's> LooksImport<'i, 's> {
    /// The looks' import over the models of `assets`, which gives `stores` what the looks' stage
    /// gives.
    pub(crate) const fn new(assets: ModelAssets<'i>, stores: &'s mut Stores) -> Self {
        LooksImport {
            models: ModelRests::new(assets),
            conditions: BTreeMap::new(),
            stores,
        }
    }

    /// What the model `name`, in lowercase, gives its looks, which it converts and writes the
    /// first time it is named.
    pub(crate) fn model(&mut self, name: &str) -> Result<&NamedModel, ZeroHourError> {
        self.models.model(name, &mut self.stores.losses)
    }

    /// Names in `looks` the wrecks of the deaths of `sources`, each wreck's model converted as a
    /// look's (02-engine-core.md, A death names its wrecks by phase).
    pub(crate) fn name_wrecks(
        &mut self,
        sources: WreckSources<'_>,
        looks: &mut BTreeMap<DeclaredName, ClientUnit>,
    ) -> Result<(), ZeroHourError> {
        let converter = self.models.converter();
        let mut written = |model: &str, losses: &mut LossLog| {
            let written = converter.model(model, losses)?;
            Ok(matches!(written, NamedModel::Nodes { .. }))
        };
        WreckImport::new(sources, &mut written, &mut self.stores.losses)?.name(looks)
    }

    /// The models and the animations it converted, and the assets it read, its stage over.
    pub(crate) fn converted(self) -> ConvertedFiles<'i> {
        self.models.converted()
    }
}

/// What the models of a draw module's states take beside their states: their object's scale,
/// the nodes each of its upgrades shows and hides, the weapon slots whose clips' rounds they show,
/// the module's recoil, which times its barrels' flashes, the prefix of the bones of its dock's
/// boxes, and how far along its `x` each model moves, at its scale, which a fence's moves back
/// from the middle of its line where its unit stands (09-zero-hour.md, A fence is a line).
#[derive(Debug, Clone, Copy)]
struct ModuleModels<'a> {
    scale: ModelScale,
    upgrades: &'a [SubObjectsUpgrade],
    rounds_shown: [bool; 3],
    recoil: BarrelRecoil,
    stock: Option<&'a str>,
    moved: f32,
}

impl<'a> ModuleModels<'a> {
    /// What the models of `draw`'s states take, of their object `object` and its `upgrades`.
    fn of(draw: &'a DrawModule, object: &IniObject, upgrades: &'a [SubObjectsUpgrade]) -> Self {
        let scale = object.scale();
        Self {
            scale,
            upgrades,
            rounds_shown: draw.rounds_shown,
            recoil: BarrelRecoil::of(draw.recoil),
            stock: draw.stock.as_deref(),
            moved: object
                .fence()
                .map_or(0.0, |fence| -fence.ahead() / scale.get()),
        }
    }
}

/// The models a look draws on a map of some conditions, whether the package lacks a model it
/// names, the bones its weapon slots' fire effects play at, and the particle systems it runs on
/// its bones.
#[derive(Debug)]
struct LookModels {
    models: Vec<ClientModel>,
    skipped: bool,
    fire_bones: Vec<FireBone>,
    systems: Vec<StateSystem>,
}

/// An object's `SubObjectsUpgrade`: the tag its modifier gives, and the sub-objects it shows,
/// then those it hides, as `SubObjectsUpgrade::upgradeImplementation` changes them in order.
#[derive(Debug, Clone)]
struct SubObjectsUpgrade {
    tag: DeclaredName,
    changes: Vec<HideShow>,
}

impl LooksImport<'_, '_> {
    /// The looks of `client/units.toml` of `ini`'s objects: each object's look, its models, each at
    /// its object's asset scale, with the nodes its default look hides and the node its turret
    /// turns (02-engine-core.md, The client draws a projectile with its look), a look of no models
    /// for an object whose draw modules name none, as it draws nothing, and no look for one whose
    /// models the package lacks, which the client shows as the engine's shape; and the look of each
    /// object that maps place as client objects, as the client's tree or prop buffer draws it
    /// (09-zero-hour.md, The multiplayer rule for client objects): a tree's models of its tree draw
    /// modules, a prop's of its first draw module, when the `W3DModelDraw` family's, each created
    /// by its name, so only the meshes hidden by their own flag are hidden; and the look of each
    /// build variation of an object of them, its own, or its object's for a variation whose models
    /// the package lacks (02-engine-core.md, A look varies by its unit's variation).
    pub(crate) fn units<'r>(
        &mut self,
        rules: &'r ZeroHourRules,
        names: &mut ImportNames<'r>,
        flags: &LookFlags,
    ) -> Result<ImportedLooks, ZeroHourError> {
        let ini = &rules.objects;
        let damage = DamageImport {
            shares: flags.damage_shares(),
            body: &rules.game_data.body_systems,
            aflame: &rules.names.aflame,
        };
        let mut units = BTreeMap::new();
        let mut objects = BTreeMap::new();
        let mut track_widths = BTreeMap::new();
        let shown = StateLook::default();
        for object in ini.objects() {
            let scale = object.scale();
            let draws = object.draws();
            // A fault of one object's own drops its look, or what it reads of its bones, alone
            // (09-zero-hour.md, A fault of one object drops its part).
            let mut own = match self.unit_draws(object, flags) {
                Ok(own) => own,
                Err(PartError::Dropped(cause)) => {
                    self.drop_look(object, cause);
                    continue;
                }
                Err(PartError::Stopped(error)) => return Err(error),
            };
            let carried = self.carried_models(rules, object);
            let carried = self.bones_or_none(object, carried)?;
            if let Some(first) = own.first_mut() {
                for (model, _) in &carried {
                    first.add_model(model);
                }
            }
            let mut unit_look = ClientUnit::new(own);
            let mut bones = DamageBones::of(object, damage.body);
            if bones != DamageBones::default() {
                let mut models: Vec<&str> = draws.iter().flat_map(DrawModule::models).collect();
                models.sort_unstable();
                models.dedup();
                for model in models {
                    if let NamedModel::Nodes { nodes, .. } = self.model(model)? {
                        bones.add(nodes);
                    }
                }
            }
            unit_look.damage = damage.look(object, &bones, &mut self.stores.losses)?;
            // A preview of its build stands at the angle the original's cursor shows it at.
            unit_look.placement_angle = object.build().placement_angle;
            // Its steer holds each stage the frames of its `MinTransitionTime` (02-engine-core.md,
            // A look may steer).
            if let Some(steering) = object.steering() {
                let ms = game_time::of_duration(steering.transition_ms).ok();
                let ms = ms.and_then(|ms| u32::try_from(ms).ok());
                if ms.is_none() {
                    let lost = Dropped::of(&object.name, EffectDropCause::Number);
                    self.stores.losses.drop(lost);
                }
                unit_look.steer_ms = ms;
            }
            unit_look.turret = self.node(draws, |draw| draw.turret.as_deref())?;
            unit_look.turret_pitch = self.node(draws, |draw| draw.turret_pitch.as_deref())?;
            unit_look.tires = self.tires(object, &rules.particles)?;
            // A type of build variations is its first variation's, its bones and its crush too.
            let boned = rules.variations.fielded(ini, object);
            unit_look.ridden = Self::ridden(boned);
            unit_look.sway = object.sway().map(|frame| Breeze::START.sway(frame));
            let parking = object.build().parking;
            let rest = (self.models).bones(boned, parking, &mut self.stores.losses);
            let ModelRest {
                bones: of_model,
                track_width,
                helipad,
                airfield,
                dock,
                drive,
                waiting,
                exit_bones,
            } = self.bones_or_none(object, rest)?;
            let garrisoned = boned
                .contain()
                .filter(|contain| contain.class == ContainClass::Garrison && contain.enclosing)
                .map(|_| self.models.fire_points(boned, &mut self.stores.losses))
                .transpose()?
                .filter(|points| !points.is_empty());
            if let Some(of_parent) = rules.variations.objects_of(ini, object) {
                let mut looks = Vec::with_capacity(of_parent.len());
                for variation in of_parent {
                    looks.push(self.variation_look(variation, &unit_look, rules, flags)?);
                }
                unit_look.variations = looks;
            }
            let type_name = names.take(object)?;
            let declared = type_name.declared().clone();
            // A tree draws its module's model whatever the map; a prop the model of its first
            // module's best state, all of it shown, as `W3DTerrainVisual::addProp` draws it.
            let unhidden = |model| DrawnState {
                model,
                look: &shown,
            };
            let drawn = |conditions| match object.placed_as() {
                PlacedAs::Bridge | PlacedAs::Unit => Vec::new(),
                PlacedAs::Tree => draws
                    .iter()
                    .filter(|draw| draw.kind == DrawKind::Tree)
                    .map(|draw| unhidden(draw.model.as_deref()))
                    .collect(),
                PlacedAs::Prop => draws
                    .first()
                    .filter(|draw| draw.kind == DrawKind::Family)
                    .map(|draw| unhidden(draw.drawn(conditions).model))
                    .into_iter()
                    .collect(),
            };
            if let Some(mut object_look) = self.object_look(drawn, scale)?
                && !object_look.models.is_empty()
            {
                object_look.sway = object.sway().map(|frame| Breeze::START.sway(frame));
                objects.insert(declared.clone(), object_look);
            }
            if of_model != ModelBones::default() {
                self.stores.additions.type_mut(&type_name).bones = Some(of_model);
            }
            if let Some(width) = track_width {
                track_widths.insert(declared.clone(), width);
            }
            // A dock of `IGNORE_DOCKING_BONES` docks at its body and has no waiting places, as
            // `DockUpdate::loadDockPositions` skips its bones.
            let ignores_dock = object.kinds().holds(ObjectKind::IgnoreDockingBones);
            let dock = dock.filter(|_| !ignores_dock);
            let drive = drive.filter(|_| !ignores_dock);
            let waiting = if ignores_dock { Vec::new() } else { waiting };
            if helipad.is_some() || airfield.is_some() || dock.is_some() {
                let added = self.stores.additions.type_mut(&type_name);
                added.helipad = helipad;
                added.airfield_bones = airfield;
                added.dock = dock;
                added.dock_drive = drive;
            }
            if !waiting.is_empty() {
                self.stores.additions.type_mut(&type_name).waiting = waiting;
            }
            if exit_bones != ExitBones::default() {
                self.stores.additions.type_mut(&type_name).exit_bones = exit_bones;
            }
            if let Some(points) = garrisoned {
                self.stores.additions.type_mut(&type_name).fire_points = points;
            }
            if !carried.is_empty() {
                self.stores.additions.type_mut(&type_name).carried =
                    carried.into_iter().map(|(_, look)| look).collect();
            }
            units.insert(declared, unit_look);
        }
        Ok(ImportedLooks {
            units,
            conditions: std::mem::take(&mut self.conditions),
            objects,
            track_widths,
        })
    }

    /// The models of the portable structures `object` carries, of `rules`, each the model of the
    /// default state of a structure's draw of a bone of its container (`AttachToBoneInContainer`),
    /// drawn at that bone of its carrier's model, at the structure's scale, hidden from its root
    /// down but while its carrier holds its upgrade's tag, or shown always as its payload, as the
    /// structure stands on its carrier while it lives, and hiding what that state hides, its
    /// barrels' flashes among it (02-engine-core.md, A model may be drawn at another's bone);
    /// each with what of its look waits for the slots its structure's weapons take
    /// (02-engine-core.md, A carried model's barrels are its carrier's). None of a model the
    /// package lacks; dropped for a barrel past the engine's bound.
    fn carried_models(
        &mut self,
        rules: &ZeroHourRules,
        object: &IniObject,
    ) -> Result<Vec<(ClientModel, CarriedLook)>, PartError<BoneDropCause>> {
        let mut models = Vec::new();
        for CarriedStructure { structure, tag } in CarriedStructure::of(rules, object)? {
            let draws = structure.draws();
            let Some(draw) = draws.iter().find(|draw| draw.container_bone.is_some()) else {
                continue;
            };
            let default = draw
                .states()
                .next()
                .expect("a module has its default state");
            let Some(model) = default.drawn.model else {
                continue;
            };
            let NamedModel::Nodes { nodes, .. } = self.model(model)? else {
                continue;
            };
            let Some(root) = nodes.pivots.first().map(|pivot| pivot.name.clone()) else {
                continue;
            };
            let module = ModuleModels::of(draw, structure, &[]);
            // A structure's systems are not its carrier's (09-zero-hour.md, A state's systems are
            // its ParticleSysBone lines).
            let LookModels {
                models: looked,
                fire_bones,
                systems,
                ..
            } = self.look_models([default.drawn], module)?;
            if !systems.is_empty() {
                let dropped = Dropped::of(&structure.name, EffectDropCause::CarriedSystem);
                self.stores.losses.drop(dropped);
            }
            let [mut carried] = <[ClientModel; 1]>::try_from(looked)
                .expect("a state's one model the package holds");
            carried.top = None;
            if let Some(tag) = tag {
                let test = ConditionTest::Tag { tag: tag.clone() };
                self.conditions.entry(tag.clone()).or_insert(test);
                carried.hide.retain(|node| *node != root);
                carried.hide.insert(0, root.clone());
                carried.upgrades = vec![NodeUpgrade {
                    condition: tag,
                    show: vec![root],
                    hide: Vec::new(),
                }];
            }
            carried.bone.clone_from(&draw.container_bone);
            let boned = rules.variations.fielded(&rules.objects, object);
            let launches = self.carried_launches(boned, draw, structure)?;
            let parts = CarriedParts {
                fire_bones,
                rounds: std::mem::take(&mut carried.rounds),
                launches,
            };
            let structure_name = ImportName::latin(&structure.name).declared()?;
            let look = CarriedLook::new(structure_name, carried.model.clone(), parts);
            models.push((carried, look));
        }
        Ok(models)
    }

    /// The barrels each weapon slot of `structure`, drawn by `draw` at a bone of the model of
    /// `object`, its carrier, the object whose model gives its type's bones, launches from, in the
    /// carrier's unit's frame at its scale: those of the structure's state drawn as each slot
    /// fires, as `ModelRests::firing_launches` finds them, at the bone as the carrier's default
    /// model rests, at the
    /// structure's scale (02-engine-core.md, A carried model's barrels are its carrier's);
    /// none of a model the package lacks, or of a bone the carrier's model lacks; dropped for a
    /// barrel past the engine's bound.
    fn carried_launches(
        &mut self,
        object: &IniObject,
        draw: &DrawModule,
        structure: &IniObject,
    ) -> Result<[Vec<BarrelData>; 3], PartError<BoneDropCause>> {
        let mut launches: [Vec<BarrelData>; 3] = Default::default();
        let Some(bone) = draw.container_bone.as_deref() else {
            return Ok(launches);
        };
        let losses = &mut self.stores.losses;
        let Some(host) = self.models.rest_pose(object.draws(), bone, losses)? else {
            return Ok(launches);
        };
        let host = HostNode {
            pose: host,
            scale: structure.scale().get() / object.scale().get(),
        };
        let fired = self.models.firing_launches(draw, host, losses)?;
        for (of_slot, fired) in launches.iter_mut().zip(fired) {
            for barrel in fired {
                of_slot.push(barrel_data(barrel, object.scale())?);
            }
        }
        Ok(launches)
    }

    /// The look of `variation`, a build variation of the object of `parent` of `rules`: its draws,
    /// its turret's node and its tires, or `parent`'s own for one whose look drops, its states
    /// counted.
    fn variation_look(
        &mut self,
        variation: &IniObject,
        parent: &ClientUnit,
        rules: &ZeroHourRules,
        flags: &LookFlags,
    ) -> Result<LookVariation, ZeroHourError> {
        let draws = variation.draws();
        let own = match self.unit_draws(variation, flags) {
            Ok(own) => Some(own),
            Err(PartError::Dropped(cause)) => {
                self.drop_look(variation, cause);
                None
            }
            Err(PartError::Stopped(error)) => return Err(error),
        };
        let look = match own {
            Some(own) => LookVariation {
                draws: own,
                turret: self.node(draws, |draw| draw.turret.as_deref())?,
                turret_pitch: self.node(draws, |draw| draw.turret_pitch.as_deref())?,
                tires: self.tires(variation, &rules.particles)?,
            },
            None => LookVariation {
                draws: parent.draws.clone(),
                turret: parent.turret.clone(),
                turret_pitch: parent.turret_pitch.clone(),
                tires: parent.tires.clone(),
            },
        };
        Ok(look)
    }

    /// The draws of a unit of `object`, at its scale, each module's states, its default first, and
    /// the flags it ignores, as each draw module of a drawable picks its best state, a map's
    /// conditions among the unit's (02-engine-core.md, A look is states of conditions): each
    /// state's sets of flags its conditions, whose tests `flags` gives, its models of those the
    /// package holds, and, of `ADJUST_HEIGHT_BY_CONSTRUCTION_PERCENT`, its rise, the object's
    /// height at its scale, as `W3DModelDraw::adjustTransformMtx` sinks its scaled model by
    /// `getMaxHeightAbovePosition` (04-capabilities/production.md, A building rises with its site).
    /// A module none of whose states draws a model is dropped. Draws of no model are empty when no
    /// model they name draws anything. The look drops, which the client shows as the engine's
    /// shape, when the package lacks a model a default names, and when a state holds a stride, a
    /// speed or a rise the engine does not hold.
    fn unit_draws(
        &mut self,
        object: &IniObject,
        flags: &LookFlags,
    ) -> Result<Vec<LookDraw>, PartError<StateDropCause>> {
        let (draws, scale) = (object.draws(), object.scale());
        let height = object.geometry().height() * scale.get();
        let upgrades = SubObjectsUpgrade::of(object);
        let rise = |animation: &IniAnimation| {
            let rises = animation.flags.holds(AnimationFlag::AdjustHeight);
            let rise = rises.then(|| game_float::to_num(height));
            rise.transpose().map_err(|_| StateDropCause::Number)
        };
        // A look of no default model the package holds, but one it lacks, is none: it converts
        // none of its states' animations.
        let mut defaults = Vec::with_capacity(draws.len());
        for draw in draws {
            let default = draw
                .states()
                .next()
                .expect("a module has its default state");
            defaults.push(
                self.look_models([default.drawn], ModuleModels::of(draw, object, &upgrades))?,
            );
        }
        let skipped = defaults.iter().any(|looked| looked.skipped);
        let drawn = defaults.iter().any(|looked| !looked.models.is_empty());
        if skipped && !drawn {
            return Err(PartError::Dropped(StateDropCause::Missing));
        }
        let mut look_draws = Vec::new();
        // The states of the modules that draw nothing are one loss of their object, as two
        // modules of one count are no one loss.
        let mut undrawn = 0;
        for (at, (draw, default)) in draws.iter().zip(defaults).enumerate() {
            let module = ModuleModels::of(draw, object, &upgrades);
            // The default state's models are looked up once, above.
            let mut default = Some(default);
            // A state of no set left is never drawn, so its models and its animation convert not,
            // nor a wait for its key or a transition of it.
            let DrawSets {
                states: state_sets,
                tests,
            } = DrawSets::of(draw, flags)?;
            // The transition keys the module names, as `NAMEKEY` tells keys apart by their text.
            let mut keys = ClaimedNames::new(NameSpace::DrawKey);
            let mut kept = Vec::new();
            for (state, sets) in draw.states().zip(state_sets) {
                let looked = default.take();
                if !sets.is_empty() {
                    let key = state.animation.key.as_deref().map(|key| keys.claim(key));
                    kept.push((state, sets, key.transpose()?, looked));
                }
            }
            let kept_keys: Vec<DeclaredName> = (kept.iter())
                .filter_map(|(_, _, key, _)| key.clone())
                .collect();
            let mut states = Vec::with_capacity(kept.len());
            for (state, sets, key, looked) in kept {
                let looked = match looked {
                    Some(looked) => looked,
                    None => self.look_models([state.drawn], module)?,
                };
                let animation = state.animation;
                let waits_for = (animation.waits_for.as_deref())
                    .map(|key| keys.claim(key))
                    .transpose()?
                    .filter(|key| kept_keys.contains(key));
                states.push(LookState {
                    sets,
                    models: looked.models,
                    animation: self.state_animation(animation)?,
                    rise: rise(animation)?,
                    key,
                    waits_for,
                    fire_bones: looked.fire_bones,
                    systems: looked.systems,
                });
            }
            // A module of no model but of systems draws them, as the fire wall's segments draw
            // their fire alone.
            if (states.iter()).all(|state| state.models.is_empty() && state.systems.is_empty()) {
                undrawn += states.len();
                continue;
            }
            for (name, test) in tests {
                self.conditions.entry(name).or_insert(test);
            }
            // A flag no test says, which no unit holds, needs no ignoring.
            let mut ignore = Vec::with_capacity(draw.ignored().len());
            for flag in draw.ignored() {
                ignore.extend(self.condition(flag, flags)?);
            }
            let mut transitions = Vec::with_capacity(draw.transitions().len());
            for transition in draw.transitions() {
                let (from, to) = (keys.claim(&transition.from)?, keys.claim(&transition.to)?);
                if !(kept_keys.contains(&from) && kept_keys.contains(&to)) {
                    continue;
                }
                let looked = self.look_models([transition.drawn()], module)?;
                let shown = LookShown {
                    models: looked.models,
                    animation: self.state_animation(&transition.animation)?,
                    rise: rise(&transition.animation)?,
                    systems: looked.systems,
                };
                transitions.push(
                    LookTransition::new(from, to, shown)
                        .expect("a transition the reader took plays once between two keys"),
                );
            }
            // A module of `AnimationsRequirePower = No` animates while its object is disabled by
            // power (02-engine-core.md, A tag marks its unit).
            let marked = if draw.animations_require_power {
                MarkedClips::Stilled
            } else {
                MarkedClips::Played
            };
            // Its systems follow their bones under `ParticlesAttachedToAnimatedBones` or an
            // `AnimatedParticleSysBoneClientUpdate` (02-engine-core.md, A state runs systems at its
            // bones).
            let system_bones = if object.follows_bones(at) {
                SystemBones::Followed
            } else {
                SystemBones::Placed
            };
            look_draws.push(
                LookDraw::new(states, ignore, transitions)
                    .expect("a module's states each of a set, its transitions of a pair once")
                    .with_marked(marked)
                    .with_system_bones(system_bones),
            );
        }
        if undrawn > 0 {
            self.drop_states(object, StateDropCause::Undrawn, undrawn);
        }
        Ok(look_draws)
    }

    /// The animation of a state of `animation`, of each clip that converts, as `W3DModelDraw`
    /// plays it (02-engine-core.md, A state plays its animation by its mode); none for a state of
    /// no clip that converts. Its start is the first of its flags `adjustAnimation` reads, a
    /// random frame, the first, then the last. Dropped for a stride or a speed no number holds, or
    /// a speed range not above 0 and in order.
    fn state_animation(
        &mut self,
        animation: &IniAnimation,
    ) -> Result<Option<StateAnimation>, PartError<StateDropCause>> {
        let number = |value: f32| game_float::to_num(value).map_err(|_| StateDropCause::Number);
        let mut clips = Vec::with_capacity(animation.clips.len());
        for clip in &animation.clips {
            if !self.animation(&clip.name)? {
                continue;
            }
            let stride = (clip.distance > 0.0).then(|| number(clip.distance));
            clips.push(StateClip {
                animation: game_path::animation(&clip.name)?,
                stride: stride.transpose()?,
            });
        }
        if clips.is_empty() {
            return Ok(None);
        }
        let flags = animation.flags;
        let start = if flags.holds(AnimationFlag::RandomStart) {
            StartFrame::Random
        } else if flags.holds(AnimationFlag::StartFrameFirst) {
            StartFrame::First
        } else if flags.holds(AnimationFlag::StartFrameLast) {
            StartFrame::Last
        } else {
            StartFrame::Natural
        };
        let maintain = [
            AnimationFlag::MaintainFrame,
            AnimationFlag::MaintainFrame2,
            AnimationFlag::MaintainFrame3,
            AnimationFlag::MaintainFrame4,
        ]
        .iter()
        .enumerate()
        .filter(|&(_, &flag)| flags.holds(flag))
        .fold(0, |groups, (bit, _)| groups | (1 << bit));
        let [least, most] = animation.speed;
        let speed = SpeedRange::new(number(least)?, number(most)?).ok_or(StateDropCause::Number)?;
        let play = StatePlay {
            idle: animation.idle(),
            start,
            maintain,
            restart: flags.holds(AnimationFlag::RestartWhenComplete),
            speed,
        };
        let mode = match animation.mode {
            IniMode::Manual => AnimationMode::Manual,
            IniMode::Loop => AnimationMode::Loop,
            IniMode::Once => AnimationMode::Once,
            IniMode::PingPong => AnimationMode::PingPong,
            IniMode::LoopBackwards => AnimationMode::LoopBackwards,
            IniMode::OnceBackwards => AnimationMode::OnceBackwards,
        };
        Ok(StateAnimation::new(clips, mode, play))
    }

    /// Whether the animation `name` converts, which it converts and writes the first time a
    /// written state names it.
    pub(super) fn animation(&mut self, name: &str) -> Result<bool, ZeroHourError> {
        let ends = self.models.animation_ends(name, &mut self.stores.losses)?;
        Ok(ends.is_some())
    }

    /// Reports every state of `object`, whose look the import drops for `cause`.
    fn drop_look(&mut self, object: &IniObject, cause: StateDropCause) {
        let draws = object.draws();
        let states = draws.iter().map(|draw| draw.states().count()).sum();
        self.drop_states(object, cause, states);
    }

    /// What `part` gives of the bones of `object`, or none of it, counted, for one a bone of
    /// its own drops (09-zero-hour.md, A fault of one object drops its part).
    fn bones_or_none<T: Default>(
        &mut self,
        object: &IniObject,
        part: Result<T, PartError<BoneDropCause>>,
    ) -> Result<T, ZeroHourError> {
        match part {
            Ok(part) => Ok(part),
            Err(PartError::Dropped(cause)) => {
                (self.stores.losses).drop(Dropped::of(&object.name, cause));
                Ok(T::default())
            }
            Err(PartError::Stopped(error)) => Err(error),
        }
    }

    /// Reports `states` of `object` the import drops for `cause`.
    fn drop_states(&mut self, object: &IniObject, cause: StateDropCause, states: usize) {
        self.stores.losses.drop(DroppedStates {
            object: object.name.clone(),
            cause,
            states,
        });
    }

    /// The condition of `flag`, whose test `flags` gives, written to the conditions once; none for
    /// one no test says.
    fn condition(
        &mut self,
        flag: &str,
        flags: &LookFlags,
    ) -> Result<Option<DeclaredName>, ZeroHourError> {
        let FlagCondition { name, test } = flags.condition(flag)?;
        let Some(test) = test else {
            return Ok(None);
        };
        self.conditions.entry(name.clone()).or_insert(test);
        Ok(Some(name))
    }

    /// The tires of `object`'s first truck draw whose model has any (09-zero-hour.md, The import
    /// keeps the truck draw's tires): its model's pivots its bones name, of either case, as
    /// `W3DTruckDraw::updateBones` finds them, the front and the rear pair each when its left is
    /// found, its right when found too, and a mid pair when both are; its spin its
    /// `TireRotationMultiplier`, and its slide that times its `PowerslideRotationAddition` when its
    /// `PowerslideSpray` names a system of `systems`, as it powerslides only then, else none. None
    /// of no truck draw with a tire its model has, and of a number no `Num` holds, counted.
    fn tires(
        &mut self,
        object: &IniObject,
        systems: &ParticleSystemIni,
    ) -> Result<Option<TireLook>, ZeroHourError> {
        for draw in object.draws() {
            let (Some(model), Some(truck)) = (&draw.model, &draw.truck) else {
                continue;
            };
            let NamedModel::Nodes { nodes, .. } = self.model(model)? else {
                continue;
            };
            let found = |bone: TireBone| {
                let named = truck.bones[bone as usize].as_deref()?;
                nodes.pivot_name(named).map(str::to_owned)
            };
            let mut tires = Vec::new();
            for pair in TireBone::PAIRS {
                let [left, right] = pair.map(|bone| found(bone).map(|node| (bone, node)));
                let turned = match (left, right) {
                    (Some(left), right) if pair[0].outer() => [Some(left), right],
                    (Some(left), Some(right)) => [Some(left), Some(right)],
                    _ => [None, None],
                };
                tires.extend(turned.into_iter().flatten().map(|(bone, node)| Tire {
                    node,
                    axle: bone.axle(),
                    side: bone.side(),
                }));
            }
            if tires.is_empty() {
                continue;
            }
            let slides =
                (truck.spray.as_ref()).is_some_and(|spray| systems.systems().contains_key(spray));
            let slide = if slides {
                truck.rotation * truck.powerslide
            } else {
                0.0
            };
            let (Ok(spin), Ok(slide)) = (
                game_float::to_num(truck.rotation),
                game_float::to_num(slide),
            ) else {
                let lost = Dropped::of(&object.name, EffectDropCause::Number);
                self.stores.losses.drop(lost);
                return Ok(None);
            };
            return Ok(Some(TireLook {
                nodes: tires,
                spin,
                slide,
            }));
        }
        Ok(None)
    }

    /// How a chassis on treads rides over `object`, as `calcPhysicsXformTreads` rides the object
    /// its physics overlaps (09-zero-hour.md, The import says how each type is ridden): flat at
    /// `FLATTENED_OBJECT_HEIGHT` of infantry or of a low overlappable object, over any other; none
    /// of one no crusher drives over, of shrubbery, which it drives through, and of one that
    /// topples, which falls of its own.
    fn ridden(object: &IniObject) -> Option<Ridden> {
        let kinds = object.kinds();
        let driven = object.crush().crushed() && object.felled().is_none();
        if !driven || kinds.holds(ObjectKind::Shrubbery) {
            return None;
        }
        let flat = kinds.holds(ObjectKind::Infantry) || kinds.holds(ObjectKind::LowOverlappable);
        Some(if flat {
            Ridden::Flat(Num::HALF)
        } else {
            Ridden::Over
        })
    }

    /// The node of `draws` that `bone` names, as its turret turns or pitches it: the pivot of the
    /// first module's model that its default state's `Turret` or `TurretPitch` names, of either
    /// case, as `W3DModelDraw` finds the bone; none when no module names one its model has.
    fn node(
        &mut self,
        draws: &[DrawModule],
        bone: fn(&DrawModule) -> Option<&str>,
    ) -> Result<Option<String>, ZeroHourError> {
        for draw in draws {
            let (Some(model), Some(bone)) = (&draw.model, bone(draw)) else {
                continue;
            };
            if let NamedModel::Nodes { nodes, .. } = self.model(model)?
                && let Some(pivot) = nodes.pivot_name(bone)
            {
                return Ok(Some(pivot.to_owned()));
            }
        }
        Ok(None)
    }

    /// The look of a client object of what `drawn` draws on a map of each conditions, at `scale`:
    /// its models on a map of none, and, when a night map, a snowy map or both draw other models,
    /// a variant for each of the three, so the client's best match finds each one's own. A look
    /// that draws nothing is empty when no model it names draws anything, and none when the
    /// package lacks one.
    fn object_look<'d, I>(
        &mut self,
        drawn: impl Fn(LookConditions) -> I,
        scale: ModelScale,
    ) -> Result<Option<ObjectLook>, ZeroHourError>
    where
        I: IntoIterator<Item = DrawnState<'d>>,
    {
        // An object fires no weapon, so its models show no rounds and no flash.
        let module = ModuleModels {
            scale,
            upgrades: &[],
            rounds_shown: [false; 3],
            recoil: BarrelRecoil::of(IniRecoil::default()),
            stock: None,
            moved: 0.0,
        };
        let own = self.look_models(drawn(LookConditions::default()), module)?;
        let mut skipped = own.skipped;
        let mut variants = Vec::new();
        for conditions in LookConditions::VARIANTS {
            let looked = self.look_models(drawn(conditions), module)?;
            skipped |= looked.skipped;
            variants.push(LookVariant {
                conditions: conditions.names(),
                models: looked.models,
            });
        }
        if variants.iter().all(|variant| variant.models == own.models) {
            variants.clear();
        }
        if skipped && own.models.is_empty() && variants.is_empty() {
            return Ok(None);
        }
        Ok(Some(ObjectLook {
            variants,
            ..ObjectLook::new(own.models)
        }))
    }

    /// The models of `drawn`, each with the look whose hidden nodes it hides, of `module`'s scale,
    /// the nodes each of its upgrades shows and hides, and the rounds of each weapon slot it
    /// shows, of those that draw one the package holds; whether the package lacks one it names;
    /// and its weapon slots' barrels, where their fire effects play and their flashes show.
    fn look_models<'d>(
        &mut self,
        drawn: impl IntoIterator<Item = DrawnState<'d>>,
        module: ModuleModels<'_>,
    ) -> Result<LookModels, ZeroHourError> {
        let ModuleModels {
            scale,
            upgrades,
            rounds_shown,
            recoil,
            stock,
            moved,
        } = module;
        let mut looked = LookModels {
            models: Vec::new(),
            skipped: false,
            fire_bones: Vec::new(),
            systems: Vec::new(),
        };
        for DrawnState { model, look } in drawn {
            // A system of no bone, of no model or of a bone its model lacks stands at its unit, as
            // `recalcBonesForClientParticleSystems` places it at its object's origin.
            let mut bones = None;
            let named = match model {
                Some(model) => Some((model, self.model(model)?)),
                None => None,
            };
            if let Some((_, NamedModel::Nodes { nodes, .. })) = named {
                let place = u8::try_from(looked.models.len()).expect("a state's models fit a u8");
                bones = Some((place, nodes));
            }
            for system in &look.systems {
                let bone = system.bone.as_deref().and_then(|bone| {
                    let (model, nodes) = bones?;
                    Some(StateBone {
                        model,
                        node: nodes.pivot_name(bone)?.to_owned(),
                    })
                });
                looked.systems.push(StateSystem {
                    system: ImportName::latin(&system.system).declared()?,
                    bone,
                });
            }
            let Some((model, named)) = named else {
                continue;
            };
            match named {
                NamedModel::Nodes { nodes, bounds } => {
                    // A slot's fire effect plays at its barrels of the first model that holds any.
                    let place =
                        u8::try_from(looked.models.len()).expect("a state's models fit a u8");
                    for (slot, bones) in (0_u8..).zip(&look.weapons) {
                        if looked.fire_bones.iter().any(|bone| bone.slot == slot) {
                            continue;
                        }
                        let barrels = nodes.fire_barrels(bones, recoil);
                        if !barrels.is_empty() {
                            looked.fire_bones.push(FireBone {
                                slot,
                                model: place,
                                barrels,
                            });
                        }
                    }
                    let hide = nodes.hidden(look);
                    let top = bounds
                        .top(&hide)
                        .and_then(|top| ModelTop::new(top * scale.get()));
                    let mut node_upgrades = Vec::new();
                    for SubObjectsUpgrade { tag, changes } in upgrades {
                        let NodeChanges { show, hide } = nodes.changes(changes, look);
                        if show.is_empty() && hide.is_empty() {
                            continue;
                        }
                        node_upgrades.push(NodeUpgrade {
                            condition: tag.clone(),
                            show,
                            hide,
                        });
                    }
                    let shown = (0_u8..).zip(&look.weapons).zip(rounds_shown);
                    let rounds = shown
                        .filter(|&(_, shown)| shown)
                        .map(|((slot, bones), _)| ClipRounds {
                            slot,
                            rounds: nodes.rounds(bones, look),
                        })
                        .filter(|clip| !clip.rounds.is_empty())
                        .collect();
                    let stock = stock.map_or_else(Vec::new, |prefix| nodes.stock(prefix, look));
                    looked.models.push(ClientModel {
                        rounds,
                        stock,
                        model: self.models.converter().moved(model, moved)?,
                        scale,
                        hide,
                        top,
                        upgrades: node_upgrades,
                        bone: None,
                    });
                }
                NamedModel::Nothing => {}
                NamedModel::Skipped => looked.skipped = true,
            }
        }
        let upgrades = looked.models.iter().flat_map(|model| &model.upgrades);
        for NodeUpgrade { condition, .. } in upgrades {
            let test = ConditionTest::Tag {
                tag: condition.clone(),
            };
            self.conditions.entry(condition.clone()).or_insert(test);
        }
        Ok(looked)
    }
}

impl SubObjectsUpgrade {
    /// The `SubObjectsUpgrade`s of `object` whose tag has a name, as the upgrades' import keeps
    /// them (09-zero-hour.md, An upgrade's look is a tag).
    pub(super) fn of(object: &IniObject) -> Vec<Self> {
        let mut upgrades = Vec::new();
        for module in object.upgrades() {
            let UpgradeEffect::SubObjects { show, hide } = &module.effect else {
                continue;
            };
            let Ok(Some(tag)) = upgrade_tag::of(module) else {
                continue;
            };
            let change = |hide| {
                move |name: &String| HideShow {
                    name: name.clone(),
                    hide,
                }
            };
            let changes = show.iter().map(change(false));
            let changes = changes.chain(hide.iter().map(change(true))).collect();
            upgrades.push(Self { tag, changes });
        }
        upgrades
    }
}
