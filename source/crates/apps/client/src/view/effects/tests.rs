use std::f32::consts::PI;
use std::sync::Arc;
use std::time::Duration;

use bevy::animation::AnimationClip;
use bevy::animation::graph::AnimationGraph;
use bevy::asset::AssetApp;
use bevy::camera::Camera3d;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::With;
use bevy::math::{Affine3A, Quat, Vec2, Vec3};
use bevy::mesh::{Mesh, Mesh3d};
use bevy::pbr::MeshMaterial3d;
use bevy::render::storage::ShaderBuffer;
use bevy::time::{Fixed, Time, TimeUpdateStrategy};
use bevy::transform::components::GlobalTransform;
use bevy::world_serialization::WorldAsset;
use campfire_actions::{
    ActionProgress, ActionSlots, Cooldowns, ShotDamage, SlotCommit, SlotKind, SlotTimes,
};
use campfire_client_files::{ClientUnits, EffectsFile};
use campfire_codec::Toml;
use campfire_combat::{
    DeathWayId, Decay, Defense, DefenseShot, DefenseShots, Demise, Pulse, PulseAim, Pulses, Swell,
    Swelling, TakenWay,
};
use campfire_common::{Tick, Ticks};
use campfire_declarations::ByIdBuilder;
use campfire_host::ReceivedTick;
use campfire_math::{Distance, Num};
use campfire_names::{Filters, TagNames};
use campfire_navigation::{DrivenOver, Toppled};
use campfire_projectiles::{Flight, Payload, Projectile};
use campfire_sim::{IdAllocator, Position, Unpredicted};
use campfire_units::{Body, BodyUnit, Dead, Facing, Life, Meter, MoveStep, TypeOrigin};
use campfire_values::{
    ActionId, DamageKind, DeathKind, NameId, Names, PackageIndex, Rank, Tag, TagSet, Team,
    UnitTags, UnitType,
};

use super::*;
use crate::test_app;
use crate::view::ViewPlugin;
use crate::view::camera_rig::CameraRig;
use crate::view::drawing::Drawing;
use crate::view::dying::DyingDrawing;
use crate::view::effects::topple_plays::TopplePlaysPlugin;
use crate::view::fire_seen::{DrawnShot, ShotFrom, ShotSeen};
use crate::view::look_states::LookStatesPlugin;
use crate::view::scene_lights::EXPOSURE;
use crate::view::unit_looks::look_model::LookNodes;
use crate::view::unit_looks::look_scenes::LookScenes;
use crate::view::unit_looks::{LookTypes, UnitLooks};
use crate::view::unit_models::dressed::Dressed;

/// A system of one particle a step, each alive `lifetime` steps, for `system_lifetime` steps, or
/// for ever at 0, drawn of the texture `texture`.
fn system(texture: &str, lifetime: u32, system_lifetime: u32) -> String {
    format!(
        r#"
        draw = {{ kind = "painted", texture = "client/textures/{texture}.ktx2", blend = {{ mode = "alpha" }}, shape = {{ kind = "square", facing = "camera", layers = 1 }} }}
        up_towards_emitter = false
        above_ground_only = false
        angle = [0.0, 0.0]
        angular_rate = [0.0, 0.0]
        angular_damping = [1.0, 1.0]
        velocity_damping = [1.0, 1.0]
        gravity = 0.0
        drift = [0.0, 0.0, 0.0]
        lifetime = [{lifetime}.0, {lifetime}.0]
        system_lifetime = {system_lifetime}
        size = [1.0, 1.0]
        start_size_rate = [0.0, 0.0]
        size_rate = [0.0, 0.0]
        size_rate_damping = [1.0, 1.0]
        alpha = [{{ alpha = [1.0, 1.0], at = 0 }}]
        color = [{{ color = [1.0, 1.0, 1.0], at = 0 }}]
        color_scale = [0.0, 0.0]
        burst_delay = [0.0, 0.0]
        burst_count = [1.0, 1.0]
        initial_delay = [0.0, 0.0]
        velocity = {{ kind = "still" }}
        volume = {{ kind = "point" }}
        hollow = false
        "#
    )
}

/// A list's entry of one of the system `system` at its source, on its object or not.
fn listed(list: &str, system: &str, attached: bool) -> String {
    format!(
        r#"
        [[lists.{list}.systems]]
        system = "{system}"
        count = 1
        offset = [0.0, 0.0, 0.0]
        radius = [0.0, 0.0]
        height = [0.0, 0.0]
        rotation = [0.0, 0.0, 0.0, 1.0]
        orient_to_object = false
        attach_to_object = {attached}
        at_ground = false
        callers_radius = false
        ricochet = false
        "#
    )
}

/// Effects of steps of 1/32 s: the smoke, which emits for ever; the puff, which emits for 2
/// steps particles of one step, so it is gone after its second; and the flare, which emits one
/// particle of 100 steps. A burst is a puff on its object and a flare; a zing shoots a white
/// tracer 2 m long and 0.5 m wide at 32 m/s, a metre a step, toward its target; a blast is a
/// flare, which
/// shakes the view by 2.5, pulses a white light of 30 that falls over 2 steps and scorches the
/// ground 5 round, of shakes that reach 150, of one pulse at once and of scorches of one cell; a
/// chassis rides as Zero Hour's does.
fn effects() -> EffectsFile {
    let text = [
        "step_s = 0.03125\ncap = 100\npulses = 1".to_owned(),
        "shakes = { range = 150.0, most = 10.0, keep = 0.75, still = 0.01 }".to_owned(),
        concat!(
            "rides = { overlap_share = 0.8, rough = 5.0, rough_most = 0.5, ramp_end = 0.5, ",
            "ramp_rise = 0.2, leave_kick = 0.024543693, lift_fall = 0.2, still_climb = 0.001, ",
            "wheel_spring = 0.9, wheel_steer = 0.1 }"
        )
        .to_owned(),
        concat!(
            r#"scorches = { texture = "client/textures/scorch.ktx2", "#,
            "cells = [{ low = [0.0, 0.25], high = [0.25, 0.0] }], ",
            "most = 500, vertices = 32768, lift = 0.0625 }"
        )
        .to_owned(),
        "[lists.zing]".to_owned(),
        concat!(
            "tracers = [{ length = 2.0, width = 0.5, color = [1.0, 1.0, 1.0], speed = 32.0, ",
            "decay = 1.0, chance = 1.0 }]"
        )
        .to_owned(),
        "[lists.blast]\nshake = 2.5".to_owned(),
        "pulses = [{ color = [1.0, 1.0, 1.0], radius = 30.0, rise = 0, fall = 2 }]".to_owned(),
        "scorches = [{ radius = 5.0, first = 0, last = 0 }]".to_owned(),
        "[systems.smoke]".to_owned(),
        system("smoke", 100, 0),
        "[systems.puff]".to_owned(),
        system("puff", 1, 2),
        "[systems.flare]".to_owned(),
        system("flare", 100, 1),
        listed("burst", "puff", true),
        listed("burst", "flare", false),
        listed("blast", "flare", false),
    ]
    .join("\n");
    Toml::parse(&text).unwrap()
}

/// A tank whose cannon fires from its muzzle and shows its flash for 100 ms, a burst, and whose
/// defense's zap plays a zing and draws a beam of a strip 2 m wide for 100 ms, whose death
/// plays a blast as it starts and as it ends and sinks it 2 m/s at once, and which falls once
/// felled at 0.0625 rad/s² for each m/s of its feller's speed to lie at 1 rad; and a shell that
/// trails the smoke and ends in a blast, and draws a beam of the zap's texture from 100 m above it
/// as it swells; and a depot that smokes from its chimney and its root, and flares once fallen,
/// and smokes from its chimney again by a draw whose systems follow their nodes; a roller on
/// treads, which rides over a tank its body's height; and a bunker which, as its life falls below
/// half, blasts at its vent and smokes 1 m above its root, and flares at its first fire every
/// 62 ms, and which smokes from its fires while it is not burning.
const UNITS: &str = r#"
    [units.tank]
    weapons = [["cannon"]]
    draws = [{ states = [
        { sets = [[]], models = [{ model = "tank.glb" }], fire_bones = [{ slot = 0, model = 0, barrels = [{ bone = "muzzle", flash = { node = "flash", ms = 100 } }] }] },
    ] }]
    death = { ways = [{ start = ["blast"], end = ["blast"], motion = { sink = { delay = ["0", "0"], rate = "2" } } }] }
    topple = { velocity = "0", acceleration = "0.0625", bounce = 0, rest = "0", angle = "1" }
    ridden = "over"
    [units.shell]
    draws = []
    end = "blast"
    trail = "smoke"
    orbit = { strips = { texture = "beam.png", layers = [{ width = "4", color = ["1", "1", "1"] }], tiles = { along = "1" }, scroll = "0" }, height = "100" }
    [units.depot]
    draws = [
        { states = [
            { sets = [[]], models = [{ model = "depot.glb" }], systems = [{ system = "smoke", bone = { model = 0, node = "chimney" } }, { system = "smoke" }] },
            { sets = [["fallen"]], models = [], systems = [{ system = "flare" }] },
        ] },
        { states = [{ sets = [[]], models = [{ model = "depot.glb" }], systems = [{ system = "smoke", bone = { model = 0, node = "chimney" } }] }], system_bones = "followed" },
    ]
    [units.roller]
    draws = [{ states = [{ sets = [[]], models = [{ model = "tank.glb" }] }] }]
    chassis = { sprung = { pitch_stiffness = "0.5", roll_stiffness = "0.5", pitch_damping = "0.5", roll_damping = "0.5", axial_damping = "1", forward_pitch = "0", lateral_roll = "0", accelerating = "0", braking = "0", ride = "treads" } }
    [units.bunker]
    draws = [{ states = [{ sets = [[]], models = [{ model = "bunker.glb" }] }] }]
    damage = { stages = [
        { above = "0.5" },
        { above = "0", effects = [
            { play = { list = "blast" }, at = { node = "vent" }, when = { kind = "falls" } },
            { play = { system = "smoke" }, at = { unit = ["0", "1", "0"] }, when = { kind = "falls" } },
            { play = { system = "flare" }, at = { any_of = ["fire01", "fire03"] }, when = { kind = "every", delay_ms = [62, 62] } },
        ] },
        {},
    ], spreads = [
        { system = "smoke", nodes = ["fire01", "fire02", "fire03"], most = 3, tag = { lacks = "burning" } },
    ] }
    [conditions]
    fallen = { test = "dead" }
    [actions.cannon]
    fire = "burst"
    [actions.zap]
    fire = "zing"
    beam = { strips = { texture = "beam.png", layers = [{ width = "2", color = ["1", "0", "0"] }], tiles = { along = "0" }, scroll = "0" }, ms = 100 }
"#;

/// A frame of one step of the effects.
const FRAME: Duration = Duration::from_micros(31_250);

/// A view that plays the effects `effects`, or of a mode of none, with the looks of `UNITS`: its
/// app, its tank's and its shell's types, and its cannon.
struct Stage {
    app: App,
    tank: UnitType,
    shell: UnitType,
    depot: UnitType,
    roller: UnitType,
    bunker: UnitType,
    burning: Tag,
    cannon: ActionId,
    zap: ActionId,
    ids: IdAllocator,
}

/// A death of the match's first kind by its type's first way, whose middle the tank's way lacks.
fn demise() -> Demise {
    Demise {
        kind: DeathKind::at(0),
        way: Some(TakenWay {
            id: DeathWayId::new(0),
            middle: Tick::new(25),
        }),
        by_itself: false,
    }
}

impl Stage {
    fn new(effects: Option<EffectsFile>) -> Self {
        let mut app = test_app::view();
        // What the file material's fog reads, which a window's plugins bring.
        app.init_asset::<Image>();
        app.init_asset::<ShaderBuffer>();
        app.init_asset::<WorldAsset>();
        app.init_asset::<AnimationClip>();
        app.init_asset::<AnimationGraph>();
        app.add_plugins((
            ViewPlugin,
            LookStatesPlugin,
            EffectsPlugin,
            TopplePlaysPlugin,
        ));
        let mut data = ClientLoad::of_looks([Toml::parse::<ClientUnits>(UNITS).unwrap()]);
        data.effects = effects;
        let origins: TypeOriginBook = ["tank", "shell", "depot", "roller", "bunker"]
            .map(|name| TypeOrigin {
                package: PackageIndex::MODE,
                name: name.into(),
            })
            .into_iter()
            .collect();
        let [tank, shell, depot, roller, bunker] =
            [0, 1, 2, 3, 4].map(|at| origins.iter().nth(at).unwrap().0);
        let mut actions = Names::<ActionId>::default();
        let cannon = actions.add((PackageIndex::MODE, "cannon"));
        let zap = actions.add((PackageIndex::MODE, "zap"));
        let mut names = MatchNames::default();
        names.set_table(Arc::new(actions));
        let mut tags = TagNames::default();
        let burning = tags.names_mut().add("burning");
        names.set_tags(tags);
        let types = LookTypes {
            origins: &origins,
            variations: None,
            names: &names,
        };
        let mut scenes = LookScenes::default();
        app.insert_resource(UnitLooks::of(types, &data, &mut scenes));
        app.insert_resource(scenes);
        app.insert_resource(data);
        app.insert_resource(origins);
        app.insert_resource(names);
        test_app::at_rate(&mut app, 32);
        // The tank defends with its zap.
        let defense = Pulse {
            action: zap,
            delay: Ticks::ZERO,
            swell: None,
            spread: None,
            aim: PulseAim::Defense(Defense {
                targets: Box::new([Filters::from([])]),
                scan: Ticks::new(1),
                scan_range: Distance::new(Num::ZERO).unwrap(),
            }),
        };
        // The shell's cannon swells over 4 ticks.
        let swelling = Pulse {
            action: cannon,
            delay: Ticks::ZERO,
            swell: Some(Swell {
                grow: Ticks::new(4),
                shrink: Ticks::ZERO,
            }),
            spread: None,
            aim: PulseAim::Place,
        };
        let mut pulses = ByIdBuilder::default();
        pulses.set(tank, Pulses::from([defense]));
        pulses.set(shell, Pulses::from([swelling]));
        app.insert_resource(pulses.build());
        app.world_mut().spawn(Camera3d::default());
        app.insert_resource(CameraRig::new(CameraRig::DEFAULT, Vec2::ZERO, None));
        let mut stage = Self {
            app,
            tank,
            shell,
            depot,
            roller,
            bunker,
            burning,
            cannon,
            zap,
            ids: IdAllocator::default(),
        };
        stage.frame();
        stage
    }

    fn frame(&mut self) {
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME));
        self.app.update();
    }

    /// Spawns a tank the client only receives, of one slot of its cannon and its defense, and runs
    /// a frame, which draws it; then dresses its model as its scene would: a `muzzle` at (5, 1, 0)
    /// and a hidden `flash`. The unit, its drawing's root, and the two nodes.
    fn tank(&mut self) -> [Entity; 4] {
        let slots = ActionSlots::new([(self.cannon, SlotKind::new(0), Some(Rank::FIRST))]);
        let times = SlotTimes::ready(&slots);
        let parts = (BodyUnit, Position::from((0, 0, 0)), Team::new(0));
        let armed = (
            self.tank,
            slots,
            times,
            DefenseShots::new(1),
            ActionProgress::default(),
            Unpredicted,
        );
        let id = self.ids.allocate();
        let unit = self.app.world_mut().spawn((id, parts, armed)).id();
        self.frame();
        let world = self.app.world_mut();
        let root = world.get::<Drawing>(unit).unwrap().root();
        let model = world.get::<Children>(root).unwrap()[0];
        let scene = world.get::<LookNodes>(model).unwrap().scene;
        let muzzle = GlobalTransform::from_translation(Vec3::new(5.0, 1.0, 0.0));
        let muzzle = world.spawn(muzzle).id();
        let flash = world.spawn(Visibility::Hidden).id();
        let scenes = world.resource::<LookScenes>();
        let place = |name| scenes.place(scene, name).unwrap();
        let mut placed = [(place("muzzle"), muzzle), (place("flash"), flash)];
        let dressed = Dressed::naming(scenes.names(scene).len(), &mut placed);
        world.entity_mut(model).insert(dressed);
        [unit, root, muzzle, flash]
    }

    /// Fires the slot of `unit`, ready again at `ready`, and runs a frame, which sees its shot.
    fn fire(&mut self, unit: Entity, ready: u64) {
        let mut times = self.app.world_mut().get_mut::<SlotTimes>(unit).unwrap();
        Cooldowns::of(&mut times, None).commit(SlotCommit::cooling(
            0,
            Tick::ZERO,
            Tick::new(ready),
        ));
        self.frame();
    }

    /// Where each particle alive stands, in the order of their slots.
    fn particles(&self) -> Vec<Vec3> {
        let run = self.app.world().resource::<ParticleRun>();
        run.particles().map(|particle| particle.position).collect()
    }

    /// Where each system a state runs stands, in the order of its drawings and their draws.
    fn states(&self) -> Vec<Affine3A> {
        let world = self.app.world();
        world
            .resource::<StateRun>()
            .placed(world.resource::<ParticleRun>())
    }

    /// Where each particle alive stands, from the least `x`, then `y`, then `z`, past the first
    /// `from`.
    fn particles_from(&self, from: usize) -> Vec<Vec3> {
        let mut particles = self.particles().split_off(from);
        particles.sort_unstable_by(|a, b| a.to_array().partial_cmp(&b.to_array()).unwrap());
        particles
    }

    /// The drawings whose states run systems.
    fn state_drawings(&self) -> usize {
        self.app.world().resource::<StateRun>().drawings()
    }

    /// The strength of each pulse's light shown, and how many lights are hidden.
    fn lights(&mut self) -> (Vec<f32>, usize) {
        let world = self.app.world_mut();
        let mut lights = world.query::<(&PointLight, &Visibility)>();
        let shown = lights
            .iter(world)
            .filter(|&(_, &shown)| shown != Visibility::Hidden);
        let strengths = shown.map(|(light, _)| light.intensity).collect();
        let hidden = lights
            .iter(world)
            .filter(|&(_, &shown)| shown == Visibility::Hidden);
        (strengths, hidden.count())
    }

    /// The systems that follow a drawing on its object, and the projectiles in flight.
    fn follows(&self) -> [usize; 2] {
        self.app.world().resource::<DrawingFollows>().counts()
    }

    /// The draw groups' meshes hidden, as each holds no quad.
    fn hidden(&mut self) -> usize {
        let world = self.app.world_mut();
        let mut drawn = world.query_filtered::<&Visibility, With<MeshMaterial3d<FileMaterial>>>();
        let hidden = drawn
            .iter(world)
            .filter(|&&shown| shown == Visibility::Hidden);
        hidden.count()
    }

    /// The vertices and the indices of each draw group's mesh, from the fewest.
    fn meshes(&mut self) -> Vec<[usize; 2]> {
        let world = self.app.world_mut();
        let mut drawn = world.query_filtered::<&Mesh3d, With<MeshMaterial3d<FileMaterial>>>();
        let meshes = world.resource::<Assets<Mesh>>();
        let mut sizes: Vec<[usize; 2]> = drawn
            .iter(world)
            .map(|mesh| {
                let mesh = meshes.get(&mesh.0).unwrap();
                [mesh.count_vertices(), mesh.indices().unwrap().len()]
            })
            .collect();
        sizes.sort_unstable();
        sizes
    }
}

#[test]
fn a_shot_and_a_death_play_their_lists_and_a_group_draws_its_particles() {
    let mut stage = Stage::new(Some(effects()));
    let [unit, root, muzzle, flash] = stage.tank();
    assert_eq!(stage.particles(), []);
    // Its shot fires from its muzzle, and shows its flash: its burst plays there, its flare's
    // particle of the frame's step at the muzzle, and its puff follows the tank's drawing.
    stage.fire(unit, 20);
    let world = stage.app.world();
    let shot = ShotSeen {
        unit,
        from: ShotFrom::Slot(0),
        action: stage.cannon,
        tick: Tick::default(),
    };
    let fired = DrawnShot {
        shot,
        root,
        at: muzzle,
    };
    assert_eq!(world.resource::<SeenShots>().fired(), [fired]);
    assert_eq!(world.get::<Visibility>(flash), Some(&Visibility::Inherited));
    assert_eq!(stage.particles(), [Vec3::new(5.0, 1.0, 0.0)]);
    assert_eq!(stage.follows(), [1, 0]);
    // The puff follows the drawing at the muzzle it started at, in the drawing's frame, not at
    // the drawing's root, at the origin.
    let world = stage.app.world();
    let placed = (world.resource::<DrawingFollows>()).placed(world.resource::<ParticleRun>());
    assert_eq!(placed, [Vec3::new(5.0, 1.0, 0.0)]);
    // The next frame holds no shot. The puff ends with its second step, and the frame after
    // finds it gone and lets it go: the followers are those of the systems alive.
    stage.frame();
    assert_eq!(stage.app.world().resource::<SeenShots>().fired(), []);
    assert_eq!(stage.follows(), [1, 0]);
    stage.frame();
    assert_eq!(stage.follows(), [0, 0]);
    // Its death plays its start where its drawing stood, its flare's particle in the slot the
    // puff's left, and waits for its end.
    let decay = Decay { at: Tick::new(50) };
    stage
        .app
        .world_mut()
        .entity_mut(unit)
        .insert((Dead, demise(), decay));
    stage.frame();
    let at_muzzle = Vec3::new(5.0, 1.0, 0.0);
    assert_eq!(stage.particles(), [Vec3::ZERO, at_muzzle]);
    assert_eq!(stage.app.world().resource::<DeathsUnderWay>().len(), 1);
    // Its blast scorches the ground where it played, shakes the view by its 2.5 at the camera's
    // pivot, and pulses its light, half way down its fall of 2 at the step it played in; the
    // burst of the shot did none of them.
    let scorched = stage.app.world().resource::<ScorchRun>().places();
    assert_eq!(scorched, [Vec2::ZERO]);
    let shaken = stage.app.world().resource::<ViewShake>().offset();
    assert!((shaken.length() - 2.5).abs() < 1e-6);
    // Of range 1 + 30, a light's strength is π² × 31² × (1/2) / (15/16)² over the exposure
    // (12-client.md, A light pulse is a Bevy point light), at half of it.
    let full = PI * PI * 961.0 * 0.5 / (225.0 / 256.0) / EXPOSURE.exposure();
    let (strengths, hidden) = stage.lights();
    assert_eq!(hidden, 0);
    assert_eq!(strengths.len(), 1);
    assert!((strengths[0] - full / 2.0).abs() <= full * 1e-6);
    // Its drawing starts to sink as its death starts, and its glide sets it a frame's 2 m/s
    // down the next frame: 2 × 0.03125 = 0.0625 m.
    stage.frame();
    let sunk = stage
        .app
        .world()
        .get::<Transform>(root)
        .unwrap()
        .translation;
    assert_eq!(sunk, Vec3::new(0.0, -0.0625, 0.0));
    // That step its pulse's fall ends, and its light goes.
    assert_eq!(stage.lights(), (Vec::new(), 1));
    // Its unit gone with the state of a tick past its decay: its end plays, and its death is
    // done.
    stage
        .app
        .insert_resource(ReceivedTick::new(Some(Tick::new(51))));
    stage.app.world_mut().entity_mut(unit).despawn();
    stage.frame();
    assert_eq!(stage.particles(), [Vec3::ZERO, at_muzzle, Vec3::ZERO]);
    assert_eq!(stage.app.world().resource::<DeathsUnderWay>().len(), 0);
    // Its end scorches the ground again. The scorches draw their two marks on level ground,
    // their squares' corners and two triangles each; the flares' group its 3 particles, a quad
    // each: 4 vertices and 2 triangles. The puffs' group, whose particles each lived one step,
    // never held one, so it has no mesh.
    let scorched = stage.app.world().resource::<ScorchRun>().places();
    assert_eq!(scorched, [Vec2::ZERO; 2]);
    assert_eq!(stage.meshes(), [[8, 12], [12, 18]]);
}

#[test]
fn a_death_sinks_its_drawing_by_the_matchs_clock() {
    // At twice the match's speed, its ticks of 1/32 s run one each 1/64 s, so a frame of 1/32 s is
    // 1/16 s of the match: 2 m/s from its start sinks it 2 / 16 = 0.125 m a frame.
    let mut stage = Stage::new(Some(effects()));
    let mut fixed = stage.app.world_mut().resource_mut::<Time<Fixed>>();
    fixed.set_timestep(FRAME / 2);
    let [unit, root, ..] = stage.tank();
    let decay = Decay { at: Tick::new(50) };
    let dies = (Dead, demise(), decay);
    stage.app.world_mut().entity_mut(unit).insert(dies);
    stage.frame();
    for sunk in [0.125, 0.25] {
        stage.frame();
        let placed = stage.app.world().get::<Transform>(root).unwrap();
        assert_eq!(placed.translation, Vec3::new(0.0, -sunk, 0.0));
    }
}

#[test]
fn a_defenses_shot_draws_its_beam_to_the_unit_it_struck_for_its_time() {
    let mut stage = Stage::new(Some(effects()));
    let [tank, root, ..] = stage.tank();
    let target = stage.ids.allocate();
    let shell = (target, BodyUnit, Position::from((10, 0, 0)), Team::new(1));
    let struck = stage
        .app
        .world_mut()
        .spawn((shell, stage.shell, Unpredicted))
        .id();
    stage.frame();
    // Where its drawing stands in the world, as the app's transform propagation, which the stage
    // runs none of, gives it.
    let world = stage.app.world_mut();
    let drawn = world.get::<Drawing>(struck).unwrap().root();
    let place = GlobalTransform::from(*world.get::<Transform>(drawn).unwrap());
    world.entity_mut(drawn).insert(place);
    let meshes = stage.meshes();
    // The tank's defense fires at the shell: a shot of its zap, from the tank's drawing, as no
    // barrel of its look holds the zap.
    let mut shots = stage.app.world_mut().get_mut::<DefenseShots>(tank).unwrap();
    let shot = DefenseShot {
        tick: Tick::new(3),
        target,
    };
    shots.fire(0, shot);
    stage.frame();
    let world = stage.app.world();
    let seen = ShotSeen {
        unit: tank,
        action: stage.zap,
        tick: Tick::default(),
        from: ShotFrom::Defense(target),
    };
    let fired = DrawnShot {
        shot: seen,
        root,
        at: root,
    };
    assert_eq!(world.resource::<SeenShots>().fired(), [fired]);
    assert!(world.get::<Drawing>(struck).is_some());
    // Its zing shoots its tracer from the tank toward the shell, 10 m away: it lives the 8 steps
    // its far end takes to reach the shell, and ran the step of the frame it was shot in.
    assert_eq!(world.resource::<TracerRun>().lives(), [[1, 8]]);
    // Its beam's group draws its one strip, 4 vertices and 2 triangles, for its 100 ms, 3 frames
    // of 31.25 ms past the one it fired in; at 125 ms it draws none. The tracer's group draws
    // its strip all the while.
    let beam = [[4, 6], [4, 6]];
    assert_eq!(stage.meshes(), [beam.as_slice(), &meshes].concat());
    for _ in 0..3 {
        stage.frame();
        assert_eq!(stage.meshes(), [beam.as_slice(), &meshes].concat());
    }
    // Its group's mesh, holding none, is hidden; the tracer flies on, 3 steps from its end.
    assert_eq!(stage.hidden(), 0);
    stage.frame();
    assert_eq!(stage.hidden(), 1);
    let world = stage.app.world();
    assert_eq!(world.resource::<TracerRun>().lives(), [[5, 8]]);
}

#[test]
fn a_swelling_unit_draws_its_beam_from_orbit_from_its_swell_s_start() {
    let mut stage = Stage::new(Some(effects()));
    let id = stage.ids.allocate();
    let parts = (id, BodyUnit, Position::from((10, 0, 0)), Team::new(1));
    let later = Swelling::start(Tick::new(1000));
    let world = stage.app.world_mut();
    let beam = world.spawn((parts, stage.shell, Unpredicted, later)).id();
    stage.frame();
    let meshes = stage.meshes();
    // Before its swell starts it draws nothing; from its start, its one strip, 4 vertices and 2
    // triangles, each frame while it stands; once it is gone, none.
    let world = stage.app.world_mut();
    world.entity_mut(beam).insert(Swelling::start(Tick::ZERO));
    stage.frame();
    let strip = [[4, 6]];
    assert_eq!(stage.meshes(), [strip.as_slice(), &meshes].concat());
    stage.frame();
    assert_eq!(stage.meshes(), [strip.as_slice(), &meshes].concat());
    assert_eq!(stage.hidden(), 0);
    stage.app.world_mut().entity_mut(beam).despawn();
    stage.frame();
    assert_eq!(stage.hidden(), 1);
}

#[test]
fn a_projectile_trails_its_system_and_ends_in_its_list_where_it_stood() {
    let mut stage = Stage::new(Some(effects()));
    let source = stage.ids.allocate();
    let payload = Payload::Attack(ShotDamage {
        action: stage.cannon,
        amount: Num::ONE,
        outer: None,
        kind: DamageKind::new(0),
        rank: Rank::FIRST,
        roll: Num::ZERO,
    });
    let projectile = Projectile::new(source, Flight::Homing { target: source }, payload).unwrap();
    let at = Position::from((1, 3, 0));
    let id = stage.ids.allocate();
    let shell = (id, at, stage.shell, projectile);
    let shell = stage.app.world_mut().spawn(shell).id();
    // Drawn, it is in flight, and its trail emits a particle a step where it stands.
    stage.frame();
    let stood = Vec3::new(1.0, 3.0, 0.0);
    assert_eq!(stage.follows(), [0, 1]);
    assert_eq!(stage.particles(), [stood]);
    stage.frame();
    assert_eq!(stage.particles(), [stood; 2]);
    // Its drawing gone, its trail emits no more, and its end plays where it stood last.
    stage.app.world_mut().entity_mut(shell).despawn();
    stage.frame();
    assert_eq!(stage.follows(), [0, 0]);
    assert_eq!(stage.particles(), [stood; 3]);
    stage.frame();
    assert_eq!(stage.particles(), [stood; 3]);
    // The smoke's group draws 2 particles and the flare's 1, and the end's blast scorched the
    // ground where the shell stood, its square on level ground.
    let scorched = stage.app.world().resource::<ScorchRun>().places();
    assert_eq!(scorched, [Vec2::new(stood.x, stood.z)]);
    assert_eq!(stage.meshes(), [[4, 6], [4, 6], [8, 12]]);
}

#[test]
fn a_mode_of_no_effects_shows_a_shot_s_flash_and_drops_its_deaths() {
    let mut stage = Stage::new(None);
    assert!(!stage.app.world().contains_resource::<EffectBook>());
    assert!(!stage.app.world().contains_resource::<ParticleRun>());
    let [unit, root, _, flash] = stage.tank();
    // A shot and a death seen in one frame: the flash shows, the shot is fired for the frame,
    // and the death is dropped unplayed.
    stage
        .app
        .world_mut()
        .entity_mut(unit)
        .insert((Dead, demise()));
    assert_eq!(stage.app.world().resource::<SeenDeaths>().0.len(), 1);
    stage.fire(unit, 20);
    let world = stage.app.world();
    assert_eq!(world.get::<Visibility>(flash), Some(&Visibility::Inherited));
    assert_eq!(world.resource::<SeenShots>().fired().len(), 1);
    assert_eq!(world.resource::<SeenShots>().fired()[0].root, root);
    assert_eq!(world.resource::<SeenDeaths>().0, []);
}

#[test]
fn a_felled_drawing_falls_away_from_its_feller_and_stands_again_as_it_lives_again() {
    let mut stage = Stage::new(Some(effects()));
    let [unit, root, _, _] = stage.tank();
    // Felled toward yaw 0 by a unit of a meter's step at the match's 32 ticks a second, it
    // falls at 0.0625 × 32 = 2 rad/s² from upright: the frame after, it leans
    // 2 × 0.03125² / 2 = 2⁻¹⁰ rad about -z, its top toward x.
    let toppled = Toppled {
        away: Facing::of(Num::ZERO),
        step: MoveStep::new(Num::ONE).unwrap(),
        at: Tick::new(1),
    };
    stage.app.world_mut().entity_mut(unit).insert(toppled);
    stage.frame();
    assert!(stage.app.world().get::<DyingDrawing>(root).is_some());
    stage.frame();
    let turned = stage.app.world().get::<Transform>(root).unwrap().rotation;
    let lean = 2.0_f32.powi(-10);
    assert_eq!(turned, Quat::from_axis_angle(Vec3::NEG_Z, lean));
    // A rollback that takes its fall back stands it again.
    stage.app.world_mut().entity_mut(unit).remove::<Toppled>();
    stage.frame();
    stage.frame();
    assert_eq!(stage.app.world().get::<DyingDrawing>(root), None);
    assert_eq!(
        stage.app.world().get::<Transform>(root).unwrap().rotation,
        Quat::IDENTITY
    );
    // A death that sinks it ends as it lives again.
    stage
        .app
        .world_mut()
        .entity_mut(unit)
        .insert((Dead, demise()));
    stage.frame();
    assert!(stage.app.world().get::<DyingDrawing>(root).is_some());
    stage
        .app
        .world_mut()
        .entity_mut(unit)
        .remove::<(Dead, Demise)>();
    stage.frame();
    assert_eq!(stage.app.world().get::<DyingDrawing>(root), None);
}

#[test]
fn a_roller_rides_on_the_tank_it_drives_over_of_a_look_that_is_ridden() {
    let mut stage = Stage::new(Some(effects()));
    // A tank of a body 1 m round and 2 m tall at x = 1, and a depot alike at z = 20 and 41.
    let body = Body::new(Num::ONE).unwrap().raised(Num::int(2)).unwrap();
    let spawn = |stage: &mut Stage, unit_type, at: (i16, i16, i16), over| {
        let id = stage.ids.allocate();
        let parts = (id, BodyUnit, Position::from(at), Team::new(0), body);
        let world = stage.app.world_mut();
        let mut unit = world.spawn((parts, unit_type, Unpredicted));
        if let Some(over) = over {
            unit.insert(DrivenOver(Some(over)));
        }
        (unit.id(), id)
    };
    let (tank, depot) = (stage.tank, stage.depot);
    let (_, ridden) = spawn(&mut stage, tank, (1, 0, 0), None);
    let (_, driven) = spawn(&mut stage, depot, (1, 0, 20), None);
    // Rollers of the same body at the origin over the tank, at z = 20 over the depot, whose look
    // is not ridden, and at z = 40 over nothing.
    let roller = stage.roller;
    let (over, _) = spawn(&mut stage, roller, (0, 0, 0), Some(ridden));
    let (through, _) = spawn(&mut stage, roller, (0, 0, 20), Some(driven));
    let (alone, _) = spawn(&mut stage, roller, (0, 0, 40), None);
    for _ in 0..4 {
        stage.frame();
    }
    // The first's centers lie 1 m apart within 0.8 of the radii, 0.8 × 2 = 1.6: a share of
    // 1 − 1/1.6 = 0.375, a ramp up twice that of 2 m, 1.5, drawn at half its lift, which rises to
    // it again each step after its fall of 0.2: 0.75 over its glide's place, level with it. The
    // others stand on the ground.
    let height = |stage: &Stage, unit| {
        let world = stage.app.world();
        let root = world.get::<Drawing>(unit).unwrap().root();
        world.get::<Transform>(root).unwrap().translation.y
    };
    assert_eq!(height(&stage, over), 0.75);
    assert_eq!([height(&stage, through), height(&stage, alone)], [0.0; 2]);
    // Lifted, its springs come to rest on the ramp within 30 frames, and then its drawing's
    // transform stays unwritten, frame after frame: its glide places it with its chassis's lift
    // once.
    let changed = |stage: &Stage| {
        let world = stage.app.world();
        let root = world.get::<Drawing>(over).unwrap().root();
        world
            .entity(root)
            .get_ref::<Transform>()
            .unwrap()
            .last_changed()
    };
    for _ in 0..30 {
        stage.frame();
    }
    let written = changed(&stage);
    stage.frame();
    stage.frame();
    assert_eq!(changed(&stage), written);
    assert_eq!(height(&stage, over), 0.75);
}

#[test]
fn a_state_runs_its_systems_at_its_bones_while_it_is_shown_and_seen() {
    let mut stage = Stage::new(Some(effects()));
    let id = stage.ids.allocate();
    let parts = (id, BodyUnit, Position::from((0, 0, 0)), Team::new(0));
    let world = stage.app.world_mut();
    let unit = world.spawn((parts, stage.depot, Unpredicted)).id();
    stage.frame();
    let world = stage.app.world_mut();
    let root = world.get::<Drawing>(unit).unwrap().root();
    let models: Vec<Entity> = world.get::<Children>(root).unwrap().to_vec();
    assert_eq!(models.len(), 2);
    let scene = world.get::<LookNodes>(models[0]).unwrap().scene;
    // Until their models are dressed, none of their states' systems starts.
    stage.frame();
    assert_eq!(stage.particles(), []);
    assert_eq!(stage.state_drawings(), 1);
    // Dressed, the chimney at (0, 3, 1), turned a quarter about y, tilted about its x and scaled:
    // the first draw's smoke starts there, turned by the quarter alone, as a bone's heading turns
    // its system, and its other at its root; the second's at the chimney as it stands, unscaled.
    // Each emits a particle a step.
    let world = stage.app.world_mut();
    let turned = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let tilted = turned * Quat::from_rotation_x(0.5);
    let chimney = Vec3::new(0.0, 3.0, 1.0);
    let node = GlobalTransform::from(Transform {
        translation: chimney,
        rotation: tilted,
        scale: Vec3::splat(2.0),
    });
    let node = world.spawn(node).id();
    let scenes = world.resource::<LookScenes>();
    let names = scenes.names(scene).len();
    let place = scenes.place(scene, "chimney").unwrap();
    for &model in &models {
        let dressed = Dressed::naming(names, &mut [(place, node)]);
        world.entity_mut(model).insert(dressed);
    }
    stage.frame();
    assert_eq!(stage.particles(), [chimney, Vec3::ZERO, chimney]);
    let placements = stage.states();
    assert_eq!(placements.len(), 3);
    assert!(
        placements[0]
            .matrix3
            .abs_diff_eq(Affine3A::from_quat(turned).matrix3, 1e-6)
    );
    assert_eq!(Vec3::from(placements[0].translation), chimney);
    assert_eq!(placements[1], Affine3A::IDENTITY);
    let followed = Affine3A::from_rotation_translation(tilted, chimney);
    assert!(placements[2].abs_diff_eq(followed, 1e-6));
    // Hidden, as a container's rider is, they stop; seen again, they go on.
    stage
        .app
        .world_mut()
        .entity_mut(root)
        .insert(Visibility::Hidden);
    stage.frame();
    assert_eq!(stage.particles().len(), 3);
    stage
        .app
        .world_mut()
        .entity_mut(root)
        .insert(Visibility::Inherited);
    stage.frame();
    assert_eq!(stage.particles().len(), 6);
    // Fallen, the first draw shows its other state: its smokes stop and its flare starts at its
    // root, its one particle beside the second draw's smoke's, of the system emitted first; the
    // second draw shows its state on.
    stage
        .app
        .world_mut()
        .entity_mut(unit)
        .insert((Dead, demise()));
    stage.frame();
    assert_eq!(stage.particles()[6..], [chimney, Vec3::ZERO]);
    let placements = stage.states();
    assert_eq!(placements[0], Affine3A::IDENTITY);
    assert!(placements[1].abs_diff_eq(followed, 1e-6));
    stage.frame();
    assert_eq!(stage.particles().len(), 9);
    // Its drawing gone, it is let go, and its systems with it.
    stage.app.world_mut().entity_mut(unit).despawn();
    stage.frame();
    stage.frame();
    assert_eq!(stage.state_drawings(), 0);
    assert_eq!(stage.states(), []);
    let count = stage.particles().len();
    stage.frame();
    assert_eq!(stage.particles().len(), count);
}

#[test]
fn a_look_plays_its_effects_by_its_units_damage_at_its_nodes() {
    let mut stage = Stage::new(Some(effects()));
    let id = stage.ids.allocate();
    let parts = (id, BodyUnit, Position::from((0, 0, 0)), Team::new(0));
    let life = Life::new(Meter::new(Num::int(8)).unwrap());
    let world = stage.app.world_mut();
    let unit = (parts, stage.bunker, life, UnitTags::default(), Unpredicted);
    let unit = world.spawn(unit).id();
    stage.frame();
    let world = stage.app.world_mut();
    let root = world.get::<Drawing>(unit).unwrap().root();
    let model = world.get::<Children>(root).unwrap()[0];
    let scene = world.get::<LookNodes>(model).unwrap().scene;
    // Until its model is dressed, its spreads wait.
    stage.frame();
    assert_eq!(stage.particles(), []);
    let counts = |stage: &Stage| stage.app.world().resource::<DamageRun>().counts();
    assert_eq!(counts(&stage), [1, 0, 0]);
    // Dressed of its vent and its first two fires, its third missing: whole, its smoke spreads
    // over the two fires it holds in a row, of the three it may.
    let vent = Vec3::new(2.0, 0.0, 0.0);
    let fires = [Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.0, 4.0, 0.0)];
    let world = stage.app.world_mut();
    let [vent_node, first, second] = [vent, fires[0], fires[1]]
        .map(|at| world.spawn(GlobalTransform::from_translation(at)).id());
    let scenes = world.resource::<LookScenes>();
    let place = |name| scenes.place(scene, name).unwrap();
    let mut placed = [
        (place("vent"), vent_node),
        (place("fire01"), first),
        (place("fire02"), second),
    ];
    let dressed = Dressed::naming(scenes.names(scene).len(), &mut placed);
    world.entity_mut(model).insert(dressed);
    stage.frame();
    assert_eq!(stage.particles_from(0), fires);
    assert_eq!(counts(&stage), [1, 0, 2]);
    // At 3 of 8, below half, its life falls into its second stage: the blast's flare at its vent,
    // the smoke 1 m above its root, and its spreads anew, each a particle of this step.
    let hurt = |stage: &mut Stage, by: i64| {
        let mut life = stage.app.world_mut().get_mut::<Life>(unit).unwrap();
        life.take(Num::int(by));
        stage.frame();
    };
    let count = stage.particles().len();
    hurt(&mut stage, 5);
    let above = Vec3::new(0.0, 1.0, 0.0);
    assert_eq!(
        stage.particles_from(count),
        [above, fires[0], fires[1], vent]
    );
    assert_eq!(counts(&stage), [1, 1, 2]);
    // A step on, its three smokes; at 62.5 ms, past its 62, the flare at its first fire, the
    // one of its two it holds, with them.
    let count = stage.particles().len();
    stage.frame();
    assert_eq!(stage.particles().len(), count + 3);
    let count = stage.particles().len();
    stage.frame();
    assert_eq!(
        stage.particles_from(count),
        [above, fires[0], fires[0], fires[1]]
    );
    // Hidden, its systems stop; seen again, at 125 ms, past 62.5 + 62, it flares again.
    stage
        .app
        .world_mut()
        .entity_mut(root)
        .insert(Visibility::Hidden);
    let count = stage.particles().len();
    stage.frame();
    assert_eq!(stage.particles().len(), count);
    stage
        .app
        .world_mut()
        .entity_mut(root)
        .insert(Visibility::Inherited);
    stage.frame();
    assert_eq!(
        stage.particles_from(count),
        [above, fires[0], fires[0], fires[1]]
    );
    // Burning, its spreads stop, its stage's smoke on, and its two flares, whose particles live.
    let burning = UnitTags {
        tags: TagSet::default().with(stage.burning),
        ..UnitTags::default()
    };
    stage.app.world_mut().entity_mut(unit).insert(burning);
    let count = stage.particles().len();
    stage.frame();
    assert_eq!(stage.particles_from(count), [above]);
    assert_eq!(counts(&stage), [1, 3, 0]);
    // At 0, rubble: its stage's systems end, and its flare with them, which would have played
    // at 187.5 ms, past 125 + 62.
    let count = stage.particles().len();
    hurt(&mut stage, 3);
    assert_eq!(stage.particles().len(), count);
    assert_eq!(counts(&stage), [1, 0, 0]);
    // Whole again, not burning, it rises to its first stage, which plays no fall: its spreads
    // start anew.
    let world = stage.app.world_mut();
    world.get_mut::<Life>(unit).unwrap().meter_mut().fill();
    world.entity_mut(unit).insert(UnitTags::default());
    stage.frame();
    assert_eq!(stage.particles_from(count), fires);
    // Its drawing gone, it is let go, and its systems with it.
    stage.app.world_mut().entity_mut(unit).despawn();
    stage.frame();
    stage.frame();
    assert_eq!(counts(&stage), [0, 0, 0]);
}
