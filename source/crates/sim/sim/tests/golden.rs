//! The reference that every platform must reproduce bit for bit. Each section hashes a fixed
//! workload; a mismatch names the section, which points at the first divergence. The digests
//! change only when a release changes results on purpose.

use std::fmt::Write;
use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::system::{Commands, Query, Res, ResMut};
use bevy_ecs::world::World;
use blake3::Hasher;
use campfire_common::{SegmentSeed, Tick};
use campfire_log::internals::LogCheck;
use campfire_math::{Num, Rng, RngStream, Rounding, Vec3};
use campfire_sim::{
    EntityIndex, IdAllocator, MatchRate, OnAny, SimComponent, SimRng, SimSystems, SimTick,
    SimUpdate, SimWorld, SimWorldBuilder, StableId, StateRegistry,
};
use serde::{Deserialize, Serialize};

/// 30 ticks a second: the rate these tests run at, which no game sets.
const RATE: MatchRate = MatchRate::new(NonZeroU32::new(30).unwrap());

const CASES: usize = 4000;

/// `SplitMix64`: the same inputs on every platform, from a fixed seed. It is a copy of its own,
/// so that no other change can move the golden inputs.
#[derive(Debug)]
struct Inputs(u64);

impl Inputs {
    const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Any raw value, a value within ±2⁴⁰ raw, or a small one, as the word chooses, so edges and
    /// common magnitudes both appear.
    const fn num(&mut self) -> Num {
        let word = self.next().cast_signed();
        Num::from_bits(match word.rem_euclid(3) {
            0 => word,
            1 => word % (1 << 40),
            _ => word % 4096,
        })
    }

    const fn within(&mut self, span: i64) -> Num {
        Num::from_bits(self.next().cast_signed() % span)
    }

    const fn vec3(&mut self, span: i64) -> Vec3 {
        Vec3::new(self.within(span), self.within(span), self.within(span))
    }
}

fn put_num(hasher: &mut Hasher, value: Num) {
    hasher.update(&value.to_bits().to_le_bytes());
}

fn put_option(hasher: &mut Hasher, value: Option<Num>) {
    match value {
        Some(value) => {
            hasher.update(&[1]);
            put_num(hasher, value);
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

fn put_vec3(hasher: &mut Hasher, value: Option<Vec3>) {
    for part in value.map_or([None; 3], |v| [Some(v.x), Some(v.y), Some(v.z)]) {
        put_option(hasher, part);
    }
}

fn num_section(hasher: &mut Hasher) {
    let mut inputs = Inputs(1);
    for constant in [Num::PI, Num::TAU, Num::FRAC_PI_2] {
        put_num(hasher, constant);
    }
    for _ in 0..CASES {
        let (a, b) = (inputs.num(), inputs.num());
        let k = inputs.next().cast_signed() % 1000;
        for result in [
            a.checked_add(b),
            a.checked_sub(b),
            a.checked_mul(b, Rounding::NearestEven),
            a.checked_div(b, Rounding::NearestEven),
            a.checked_mul_int(k),
            a.checked_div_int(k, Rounding::NearestEven),
            a.checked_sqrt(),
            a.to_string().parse().ok(),
        ] {
            put_option(hasher, result);
        }
        for integer in [a.floor(), a.ceil(), a.round()] {
            hasher.update(&integer.to_le_bytes());
        }
        hasher.update(a.to_string().as_bytes());
    }
}

fn trig_section(hasher: &mut Hasher) {
    let mut inputs = Inputs(2);
    let one = Num::ONE.to_bits();
    for _ in 0..CASES {
        for angle in [inputs.within(8 * one), inputs.num()] {
            let turn = angle.sin_cos();
            put_num(hasher, turn.sin);
            put_num(hasher, turn.cos);
        }
        put_num(hasher, inputs.num().atan2(inputs.num()));
        put_num(
            hasher,
            inputs.within(one / 64).atan2(inputs.within(1000 * one)),
        );
    }
}

fn vec3_section(hasher: &mut Hasher) {
    let mut inputs = Inputs(3);
    let span = 1000 << Num::FRAC_BITS;
    for _ in 0..CASES {
        let (a, b) = (inputs.vec3(span), inputs.vec3(span));
        put_option(hasher, a.checked_length());
        put_option(hasher, a.checked_distance(b));
        put_option(hasher, a.checked_dot(b));
        put_vec3(hasher, a.normalized());
        put_vec3(hasher, a.direction_to(b));
        put_vec3(hasher, a.checked_rotated_y(inputs.num().sin_cos()));
        hasher.update(&[u8::from(a.within(b, inputs.within(span)))]);
    }
}

fn rng_section(hasher: &mut Hasher) {
    const THOUSAND: NonZeroU64 = NonZeroU64::new(1000).unwrap();
    const SEVEN: NonZeroUsize = NonZeroUsize::new(7).unwrap();
    let seed = SegmentSeed::new(*b"campfire golden test seed, 32 by");
    for tick in 0..50 {
        for entity in 0..8 {
            let mut rng = Rng::new(&seed, RngStream::new("golden"), entity, Tick::new(tick));
            let draws = [
                rng.next_u64(),
                rng.below(THOUSAND),
                rng.below(NonZeroU64::MAX),
                u64::from(rng.chance(Num::ONE / 3)),
                rng.pick(SEVEN) as u64,
            ];
            for draw in draws {
                hasher.update(&draw.to_le_bytes());
            }
        }
    }
}

#[derive(Component, Debug, Serialize, Deserialize)]
struct Place(Vec3);

impl SimComponent for Place {
    const NAME: &'static str = "golden.place";
    type Host = OnAny;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

#[derive(Component, Debug, Serialize, Deserialize)]
struct Life(Num);

impl SimComponent for Life {
    const NAME: &'static str = "golden.life";
    type Host = OnAny;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

fn state_section(hasher: &mut Hasher) {
    let mut inputs = Inputs(4);
    let mut world = World::new();
    world.init_resource::<EntityIndex>();
    world.init_resource::<IdAllocator>();
    world.init_resource::<SimTick>();
    let mut entities = Vec::new();
    for i in 0..300 {
        let id = world.resource_mut::<IdAllocator>().allocate();
        let mut entity = world.spawn((id, Place(inputs.vec3(1000 << Num::FRAC_BITS))));
        if i % 3 == 0 {
            entity.insert(Life(inputs.num()));
        }
        entities.push(entity.id());
    }
    for entity in entities.into_iter().step_by(7) {
        world.despawn(entity);
    }
    let mut state = StateRegistry::builder();
    state.register_component::<Place>();
    state.register_component::<Life>();
    let state = state.build();
    let mut per_type = Vec::new();
    let state_hash = state.hash_by_type(&world, &mut per_type);
    hasher.update(state_hash.as_bytes());
    // The snapshot's own bytes, so its format is pinned: a change of it moves this digest alone,
    // and raises `StateRegistry::DATA_VERSION`.
    let mut snapshot = Vec::new();
    state.snapshot(&world, &mut snapshot);
    hasher.update(&snapshot);
    let mut restored = World::new();
    state.restore(&snapshot, &mut restored).unwrap();
    assert_eq!(state.hash(&restored), state_hash);
    for type_hash in &per_type {
        hasher
            .update(type_hash.name.as_bytes())
            .update(type_hash.hash.as_bytes());
    }
}

/// Ticks in which one unit arrives, so units of every age move together.
const ARRIVAL_TICKS: u64 = 20;
const TICKS: usize = 100;

fn arrive(
    tick: Res<'_, SimTick>,
    mut ids: ResMut<'_, IdAllocator>,
    mut commands: Commands<'_, '_>,
) {
    if tick.start().get() < ARRIVAL_TICKS {
        commands.spawn((ids.allocate(), Place(Vec3::ZERO), Life(Num::ONE)));
    }
}

fn drift(rng: Res<'_, SimRng>, mut units: Query<'_, '_, (&StableId, &mut Place)>) {
    /// A draw's bits: a number below 2, which less 1 is a step from -1 up to 1.
    const TWO_UNITS: NonZeroU64 = NonZeroU64::new(1 << 25).unwrap();
    for (&id, mut place) in &mut units {
        let mut rng = rng.open(RngStream::new("golden.drift"), id);
        let mut axis = || Num::from_bits(rng.below(TWO_UNITS).cast_signed()) - Num::ONE;
        place.0 += Vec3::new(axis(), axis(), axis());
    }
}

fn wear(rng: Res<'_, SimRng>, mut units: Query<'_, '_, (&StableId, &mut Life)>) {
    for (&id, mut life) in &mut units {
        if rng
            .open(RngStream::new("golden.wear"), id)
            .chance(Num::ONE / 3)
        {
            life.0 -= Num::ONE / 10;
        }
    }
}

/// The sim schedule over many ticks: the tick keys every draw, so a wrong tick number or a
/// missed tick start changes the digest.
fn tick_section(hasher: &mut Hasher) {
    let mut inputs = Inputs(5);
    let mut seed = [0; 32];
    for chunk in seed.as_chunks_mut::<8>().0 {
        *chunk = inputs.next().to_le_bytes();
    }
    let mut world = World::new();
    let mut built = SimWorldBuilder::new(&mut world, SegmentSeed::new(seed), RATE);
    let registry = built.fields().registry;
    registry.register_component::<Place>();
    registry.register_component::<Life>();
    built.build();
    world.resource_mut::<Schedules>().add_systems(
        SimUpdate,
        (
            arrive.in_set(SimSystems::Inputs),
            drift.in_set(SimSystems::Act),
            wear.in_set(SimSystems::Resolve),
        ),
    );
    for _ in 0..TICKS {
        world.run_schedule(SimUpdate);
        hasher.update(world.state_hash().as_bytes());
    }
}

/// A named workload and the digest every platform must reproduce.
#[derive(Debug)]
struct Section {
    name: &'static str,
    run: fn(&mut Hasher),
    digest: &'static str,
}

#[test]
fn golden_digests() {
    let _log = LogCheck::start();
    let sections = [
        Section {
            name: "num",
            run: num_section,
            digest: "db5de1ca295a6ef195f5a5f20d76c8ab0b111c0c90fe41a74e5c6d9522980c65",
        },
        Section {
            name: "trig",
            run: trig_section,
            digest: "d948c09fa43afd37f9529608a1af1748d23c3e8f530940daf3122ff5d3540176",
        },
        Section {
            name: "vec3",
            run: vec3_section,
            digest: "3803eb8a70a5fd6a9454bd416ae6cf675fdfb477643c29bef4c5a3952c3318cd",
        },
        Section {
            name: "rng",
            run: rng_section,
            digest: "94519a896996492a01b994ebd04ef1b1ed01a3e7a8307b2cd6a39809ab2312fc",
        },
        Section {
            name: "state",
            run: state_section,
            digest: "c59ff6c6b744573ac63af97596ccf16db3f9efd2c71b37ed517f4ea7988ccebd",
        },
        Section {
            name: "tick",
            run: tick_section,
            digest: "ff2bfefabce82ea33e5cf975aa2bb528ca959ad702eb40d23faaff29230724f4",
        },
    ];
    let mut mismatches = String::new();
    for section in sections {
        let mut hasher = Hasher::new();
        (section.run)(&mut hasher);
        let actual = hasher.finalize().to_hex();
        if actual.as_str() != section.digest {
            write!(mismatches, "\n    {}: {actual}", section.name).unwrap();
        }
    }
    assert!(
        mismatches.is_empty(),
        "sections differ from the golden digests:{mismatches}"
    );
}
