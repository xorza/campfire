use std::collections::BTreeMap;
use std::time::Duration;

use bevy::asset::AssetPath;
use bevy::ecs::resource::Resource;
use campfire_client_files::{
    AnimationMode, AttackPhase, ClientModel, ConditionTest, DamageLook, DoorStage, LifeShare,
    LookDraw, LookShown, MarkedClips, ModelTop, SetMatch, SiteStage, StartFrame, StateAnimation,
    StateSet, StateSystem, SteerStage, SwayLook, SystemBones,
};
use campfire_common::DeclaredName;
use campfire_declarations::ById;
use campfire_math::Num;
use campfire_names::MatchNames;
use campfire_units::{TypeOriginBook, Variation, Variations};
use campfire_values::{ActionId, NameId, PackageIndex, Tag, TagSet, UnitType};
use tracing::error;

use crate::view::client_data::ClientLoad;
use crate::view::float_num::FloatNum;
use crate::view::package_source::PackageAssets;
use crate::view::system_id::SystemId;
use crate::view::unit_looks::condition_bits::ConditionBits;
use crate::view::unit_looks::look_door::LookDoor;
use crate::view::unit_looks::look_model::{LookModel, ModelSource, TurretNames};
use crate::view::unit_looks::look_scenes::LookScenes;
use crate::view::unit_looks::state_barrels::StateBarrels;
use crate::view::unit_looks::system_at::SystemAt;

pub(crate) mod condition_bits;
pub(crate) mod look_door;
pub(crate) mod look_model;
pub(crate) mod look_scenes;
pub(crate) mod state_barrels;
pub(crate) mod system_at;

/// Each unit type's look, as its package's client data gives it, by type: none for a type of no
/// look, drawn as the engine's own shapes are; and what each package's conditions test of a
/// unit, by the package's place.
#[derive(Resource, Debug, Default)]
pub(crate) struct UnitLooks {
    looks: Vec<Option<TypeLook>>,
    tests: Vec<UnitTests>,
}

/// The match's unit types, whose looks load: the origin of each, its variations, none in a match
/// that holds no book of them, and the match's names, of which a condition's tag is one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LookTypes<'a> {
    pub(crate) origins: &'a TypeOriginBook,
    pub(crate) variations: Option<&'a ById<UnitType, Variations>>,
    pub(crate) names: &'a MatchNames,
}

/// A type's look: its package, its own draws, those of each of its variations, none for a look
/// that does not vary, the angle in degrees a build preview places it at, the groups of its
/// type's weapons its attack conditions test, and the door its action drives.
#[derive(Debug)]
struct TypeLook {
    package: PackageIndex,
    own: LookDraws,
    variations: Box<[LookDraws]>,
    placement_angle: Num,
    weapons: Box<[Box<[ActionId]>]>,
    door: Option<LookDoor>,
    steer: Option<Duration>,
    sway: Option<SwayLook>,
}

/// The draws a unit of a look draws, each of its states: none for a look drawn as nothing; the
/// models of each draw's rest state, the one of no condition the unit itself holds, which a build
/// preview and a projectile draw; and the top in meters of the highest of those, none when the
/// file says no model's.
#[derive(Debug)]
pub(crate) struct LookDraws {
    draws: Box<[DrawStates]>,
    rest: Vec<LookModel>,
    top: Option<f32>,
}

/// A draw's states, each its sets of conditions against its package's tests and the map; the one
/// it draws for a unit of no condition of its own; its transitions; what its clips do under a
/// mark that stills them; and where its systems stand as its models move.
#[derive(Debug)]
pub(crate) struct DrawStates {
    states: Box<[StateModels]>,
    rest: usize,
    transitions: Box<[TransitionModels]>,
    marked: MarkedClips,
    system_bones: SystemBones,
}

/// A state of a draw: its sets of conditions, what it shows, its key, which names it to a
/// transition, the key of the state it lets finish before it is shown, and the barrels each
/// weapon slot fires from.
#[derive(Debug)]
pub(crate) struct StateModels {
    sets: Box<[SetMask]>,
    pub(crate) shown: Shown,
    pub(crate) key: Option<StateKey>,
    pub(crate) waits_for: Option<StateKey>,
    pub(crate) barrels: Box<[StateBarrels]>,
}

/// A key a draw's states and transitions name, by its place among the draw's keys, resolved as
/// the look loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StateKey(usize);

/// What a draw shows between a state of the key `from` and one of the key `to`.
#[derive(Debug)]
pub(crate) struct TransitionModels {
    from: StateKey,
    to: StateKey,
    pub(crate) shown: Shown,
}

/// What a state or a transition shows: its models, its animation, the meters its models rise by
/// as its unit's site is built, and the particle systems it runs.
#[derive(Debug)]
pub(crate) struct Shown {
    pub(crate) models: Vec<LookModel>,
    pub(crate) animation: Option<StateClips>,
    pub(crate) rise: Option<f32>,
    pub(crate) systems: Box<[SystemAt]>,
}

/// What a draw shows of its states and transitions: a state, or a transition, by its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Showing {
    State(usize),
    Transition(usize),
}

/// How a state plays its animation, as its file says it, its clips by their files' paths
/// (02-engine-core.md, A state plays its animation by its mode).
#[derive(Debug)]
pub(crate) struct StateClips {
    pub(crate) clips: Vec<ClipFile>,
    pub(crate) idle: bool,
    pub(crate) mode: AnimationMode,
    pub(crate) start: StartFrame,
    pub(crate) maintain: u8,
    pub(crate) restart: bool,
    pub(crate) speed: [f32; 2],
}

/// A clip's animation file, and the meters its unit walks in one run of it, none for one played
/// at its own rate whatever its unit's speed.
#[derive(Debug)]
pub(crate) struct ClipFile {
    pub(crate) path: AssetPath<'static>,
    pub(crate) stride: Option<f32>,
}

/// A set of conditions as a unit's are matched against it: the tested conditions it holds, by
/// their bits, and how many of the others a unit always holds, as the map's, and never holds, as
/// an untested condition the set counts, a map's condition the map lacks, or one its draw
/// ignores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SetMask {
    tested: ConditionBits,
    held: u32,
    lacked: u32,
}

/// What a package's conditions test of a unit, each by its bit: the tests that tell one unit from
/// another, the map's held for the whole match apart.
#[derive(Debug, Default)]
pub(crate) struct UnitTests {
    tests: Vec<UnitTest>,
}

/// What a tested condition reads of a unit (09-zero-hour.md, A condition is the game's name for
/// a test).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitTest {
    Tag(Tag),
    /// A map's condition the map holds or not, `map`, which the unit holds whatever the map holds
    /// while it holds `held`, and lacks while it holds `lacked` and not `held`.
    Map {
        map: bool,
        held: Tag,
        lacked: Tag,
    },
    /// Its unit walks and moved within this long.
    Moving(Duration),
    Life(LifeShare),
    Site(SiteStage),
    Dead,
    Owned,
    Attacking,
    /// A weapon of its look's group at a place is at a phase, or at any, by their bits in
    /// `UnitFacts::attacks`.
    Attack(u64),
    /// A door of its producer at a stage, by its bit in `UnitFacts::doors`.
    Door(u32),
    /// Its deploy at a stage.
    Deploy(DoorStage),
    /// Its steer at a stage.
    Steer(SteerStage),
}

/// A package's tests, and what each of its conditions is to a look.
#[derive(Debug)]
struct PackageTests {
    tests: UnitTests,
    known: BTreeMap<DeclaredName, Known>,
}

/// What a package's condition is to a look: a tested one, by its bit, or one every unit holds,
/// or one none holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    Tested(usize),
    Held,
    Lacked,
}

/// What a unit holds that its look's tests read: its tags, whether it walks to a destination, how
/// long since it last moved, its life and its most life, none for a unit of no life, its site's
/// stage, none for a unit that is no site, whether it is dead, whether it has an owner, whether it
/// has an attack target,
/// the phases of its look's weapon groups, by their bits, as `attack_bit` places them, the
/// stages of its doors, by their bits, as `door_bit` places them, and its deploy's stage, none
/// while it is packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UnitFacts {
    pub(crate) tags: TagSet,
    pub(crate) walks: bool,
    pub(crate) still_for: Duration,
    pub(crate) life: Option<[Num; 2]>,
    pub(crate) site: Option<SiteStage>,
    pub(crate) dead: bool,
    pub(crate) owned: bool,
    pub(crate) attacking: bool,
    pub(crate) attacks: u64,
    pub(crate) doors: u32,
    pub(crate) deploy: Option<DoorStage>,
    pub(crate) steer: Option<SteerStage>,
}

impl UnitLooks {
    /// The looks of every type of `types`: the draws of the type's key in its package's units,
    /// and of each of its look's variations, each state's sets against its package's tests and
    /// the map's conditions, each state's systems by their ids in the mode's own effects; a look
    /// whose variations are not as many as its type's is logged, and each of its units draws its
    /// own (02-engine-core.md, A look varies by its unit's variation).
    pub(crate) fn of(types: LookTypes<'_>, data: &ClientLoad, scenes: &mut LookScenes) -> Self {
        let mut known = Vec::with_capacity(data.packages.len());
        let mut tests = Vec::with_capacity(data.packages.len());
        for package in &data.packages {
            let PackageTests {
                tests: package_tests,
                known: package_known,
            } = UnitTests::of(
                package.units.conditions(),
                &data.map_conditions,
                types.names,
            );
            tests.push(package_tests);
            known.push(package_known);
        }
        let mode_systems = data.effects.as_ref().map(SystemId::of_file);
        let looks = types
            .origins
            .iter()
            .map(|(unit_type, origin)| {
                let package = origin.package;
                let unit = data.of(package).units.units().get(&*origin.name)?;
                let known = &known[usize::from(package.get())];
                // A look's systems are of its mode's own effects alone, as its effects' plays.
                let systems = mode_systems
                    .as_ref()
                    .filter(|_| package == PackageIndex::MODE);
                let damage = unit.damage.as_ref().map(DamageLook::nodes);
                let damage = damage.as_deref().unwrap_or_default();
                let mut load = |draws: &[LookDraw], turret: TurretNames<'_>, tires| {
                    let source = ModelSource {
                        package,
                        turret,
                        tires,
                        known: Some(known),
                        damage,
                    };
                    LookDraws::load(source, draws, known, systems, scenes)
                };
                let of_type = types.variations.and_then(|book| book.get(unit_type));
                let count = of_type.map_or(0, Variations::len);
                let fits = unit.variations.is_empty() || unit.variations.len() == count;
                if !fits {
                    let (look, looks) = (&*origin.name, unit.variations.len());
                    error!(look, looks, count, "a look's variations are not its type's");
                }
                let variations = unit.variations.iter().filter(|_| fits);
                Some(TypeLook {
                    package,
                    own: load(
                        &unit.draws,
                        TurretNames::of(unit.turret.as_deref(), unit.turret_pitch.as_deref()),
                        unit.tires.as_ref(),
                    ),
                    variations: variations
                        .map(|variation| {
                            let turret = TurretNames::of(
                                variation.turret.as_deref(),
                                variation.turret_pitch.as_deref(),
                            );
                            load(&variation.draws, turret, variation.tires.as_ref())
                        })
                        .collect(),
                    placement_angle: unit.placement_angle.unwrap_or(Num::ZERO),
                    weapons: unit
                        .weapons
                        .iter()
                        .map(|group| {
                            let named = group.iter().filter_map(|weapon| {
                                let found =
                                    types.names.named::<ActionId>((package, weapon.as_str()));
                                if found.is_none() {
                                    let (look, weapon) = (&*origin.name, weapon.as_str());
                                    error!(look, weapon, "a look's weapon names no action");
                                }
                                found
                            });
                            named.collect()
                        })
                        .collect(),
                    door: unit.door.as_ref().and_then(|door| {
                        let found = types
                            .names
                            .named::<ActionId>((package, door.action.as_str()));
                        if found.is_none() {
                            let (look, action) = (&*origin.name, door.action.as_str());
                            error!(look, action, "a look's door names no action");
                        }
                        Some(LookDoor {
                            action: found?,
                            drives: door.drives,
                            lead_ms: door.lead_ms,
                            opening_ms: door.opening_ms,
                            open_ms: door.open_ms,
                            closing_ms: door.closing_ms,
                        })
                    }),
                    steer: unit.steer_ms.map(|ms| Duration::from_millis(u64::from(ms))),
                    sway: unit.sway,
                })
            })
            .collect();
        Self { looks, tests }
    }

    /// The draws a unit of `unit_type` and `variation` draws: its variation's, or its look's own
    /// for a unit of none, of a look that does not vary, or of a place past the look's; `None`
    /// for a type of no look in the client data.
    pub(crate) fn draws(
        &self,
        unit_type: UnitType,
        variation: Option<Variation>,
    ) -> Option<&LookDraws> {
        let look = self.looks.get(unit_type.index())?.as_ref()?;
        let place = variation.map(|variation| usize::from(variation.get()));
        Some(
            place
                .and_then(|place| look.variations.get(place))
                .unwrap_or(&look.own),
        )
    }

    /// The models a unit of `unit_type` and `variation` draws at rest, as a build preview and a
    /// projectile draw them; `None` for a type of no look in the client data.
    pub(crate) fn look(
        &self,
        unit_type: UnitType,
        variation: Option<Variation>,
    ) -> Option<&[LookModel]> {
        Some(&self.draws(unit_type, variation)?.rest)
    }

    /// The models each look draws at rest, of each of its types and variations, which load as
    /// the match starts.
    pub(crate) fn rest_models(&self) -> impl Iterator<Item = &LookModel> {
        let looks = self.looks.iter().flatten();
        let draws = looks.flat_map(|look| std::iter::once(&look.own).chain(&*look.variations));
        draws.flat_map(|draws| &draws.rest)
    }

    /// What the conditions of `unit_type`'s package test of a unit; none for a type of no look.
    pub(crate) fn tests(&self, unit_type: UnitType) -> Option<&UnitTests> {
        let look = self.looks.get(unit_type.index())?.as_ref()?;
        self.tests.get(usize::from(look.package.get()))
    }

    /// The groups of `unit_type`'s weapons its look's attack conditions test, each by its place;
    /// none for a type of no look.
    pub(crate) fn weapons(&self, unit_type: UnitType) -> &[Box<[ActionId]>] {
        let look = self.looks.get(unit_type.index()).and_then(Option::as_ref);
        look.map_or(&[], |look| &look.weapons)
    }

    /// The door `unit_type`'s action drives; none for a type of none or of no look.
    pub(crate) fn door(&self, unit_type: UnitType) -> Option<LookDoor> {
        self.looks.get(unit_type.index())?.as_ref()?.door
    }

    /// The least time `unit_type`'s look holds each stage of a steer; none for a type of a look
    /// that does not steer, or of no look (02-engine-core.md, A look may steer).
    pub(crate) fn steer(&self, unit_type: UnitType) -> Option<Duration> {
        self.looks.get(unit_type.index())?.as_ref()?.steer
    }

    /// How `unit_type`'s look sways in the breeze; none for a type of a look that does not sway,
    /// or of no look (02-engine-core.md, A drawing sways in the breeze).
    pub(crate) fn sway(&self, unit_type: UnitType) -> Option<&SwayLook> {
        self.looks.get(unit_type.index())?.as_ref()?.sway.as_ref()
    }

    /// The angle in degrees a build preview places `unit_type` at: its look's, 0 for a look that
    /// gives none or a type of no look.
    pub(crate) fn placement_angle(&self, unit_type: UnitType) -> Num {
        let look = self.looks.get(unit_type.index()).and_then(Option::as_ref);
        look.map_or(Num::ZERO, |look| look.placement_angle)
    }
}

impl LookDraws {
    /// The draws of `draws`, a look of the package at `package` whose models turn the nodes of
    /// `turret` by their unit's turret, each set against the package's conditions `known`, each
    /// state's systems by their ids in `systems`, the mode's effects, and none for a look of none.
    fn load(
        source: ModelSource<'_>,
        draws: &[LookDraw],
        known: &BTreeMap<DeclaredName, Known>,
        systems: Option<&BTreeMap<DeclaredName, SystemId>>,
        scenes: &mut LookScenes,
    ) -> Self {
        let mut top: Option<ModelTop> = None;
        let mut loaded = Vec::with_capacity(draws.len());
        for draw in draws {
            let states = DrawStates::load(source, draw, known, systems, scenes);
            if let Some(rest) = draw.states()[states.rest].top()
                && top.is_none_or(|top| rest.get() > top.get())
            {
                top = Some(rest);
            }
            loaded.push(states);
        }
        let rest = loaded
            .iter()
            .flat_map(|draw| draw.states[draw.rest].shown.models.iter().cloned())
            .collect();
        Self {
            draws: loaded.into_boxed_slice(),
            rest,
            top: top.map(ModelTop::get),
        }
    }

    pub(crate) fn draws(&self) -> &[DrawStates] {
        &self.draws
    }

    /// The top in meters of the highest model it draws at rest; none when the file says no
    /// model's.
    pub(crate) const fn top(&self) -> Option<f32> {
        self.top
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.draws.is_empty()
    }
}

impl DrawStates {
    fn load(
        source: ModelSource<'_>,
        draw: &LookDraw,
        known: &BTreeMap<DeclaredName, Known>,
        ids: Option<&BTreeMap<DeclaredName, SystemId>>,
        scenes: &mut LookScenes,
    ) -> Self {
        let package = source.package;
        let ignored = |name: &DeclaredName| draw.ignore().contains(name);
        let shown = |scenes: &mut LookScenes,
                     models: &[ClientModel],
                     animation: Option<&StateAnimation>,
                     rise: Option<Num>,
                     systems: &[StateSystem]| {
            let models = LookModel::all(source, models, scenes);
            Shown {
                systems: ids.map_or_else(Box::default, |ids| {
                    SystemAt::all(systems, &models, ids, scenes)
                }),
                models,
                animation: animation.map(|animation| StateClips::of(package, animation)),
                rise: rise.map(FloatNum::float),
            }
        };
        let mut keys: Vec<DeclaredName> = Vec::new();
        let mut key = |name: &DeclaredName| {
            let at = keys
                .iter()
                .position(|known| known == name)
                .unwrap_or_else(|| {
                    keys.push(name.clone());
                    keys.len() - 1
                });
            StateKey(at)
        };
        let states: Box<[StateModels]> = draw
            .states()
            .iter()
            .map(|state| {
                let shown = shown(
                    scenes,
                    &state.models,
                    state.animation.as_ref(),
                    state.rise,
                    &state.systems,
                );
                StateModels {
                    sets: state
                        .sets
                        .iter()
                        .map(|set| SetMask::of(set, known, ignored))
                        .collect(),
                    barrels: StateBarrels::all(&state.fire_bones, &shown.models, scenes),
                    shown,
                    key: state.key.as_ref().map(&mut key),
                    waits_for: state.waits_for.as_ref().map(&mut key),
                }
            })
            .collect();
        let transitions = draw
            .transitions()
            .iter()
            .map(|transition| TransitionModels {
                from: key(transition.from()),
                to: key(transition.to()),
                shown: {
                    let LookShown {
                        models,
                        animation,
                        rise,
                        systems,
                    } = transition.shown();
                    shown(scenes, models, animation.as_ref(), *rise, systems)
                },
            })
            .collect();
        let rest = Self::best_of(&states, ConditionBits::NONE);
        Self {
            states,
            rest,
            transitions,
            marked: draw.marked(),
            system_bones: draw.system_bones(),
        }
    }

    /// Where its systems stand as its models move.
    pub(crate) const fn system_bones(&self) -> SystemBones {
        self.system_bones
    }

    /// Whether any of its states or transitions runs a system.
    pub(crate) fn runs_systems(&self) -> bool {
        let states = self.states.iter().map(|state| &state.shown);
        let transitions = self.transitions.iter().map(|transition| &transition.shown);
        states
            .chain(transitions)
            .any(|shown| !shown.systems.is_empty())
    }

    pub(crate) fn states(&self) -> &[StateModels] {
        &self.states
    }

    /// Whether its clips stand still while its unit is `stilled` by a mark: unless it plays on
    /// under one (02-engine-core.md, A tag marks its unit).
    pub(crate) const fn stands(&self, stilled: bool) -> bool {
        stilled && matches!(self.marked, MarkedClips::Stilled)
    }

    /// What it shows at `showing`.
    pub(crate) fn shown(&self, showing: Showing) -> &Shown {
        match showing {
            Showing::State(at) => &self.states[at].shown,
            Showing::Transition(at) => &self.transitions[at].shown,
        }
    }

    /// The transition it shows from a state of the key `from` to one of the key `to`, as
    /// `findTransitionForSig` finds it; none for a pair of no transition.
    pub(crate) fn transition(&self, from: StateKey, to: StateKey) -> Option<usize> {
        self.transitions
            .iter()
            .position(|transition| transition.from == from && transition.to == to)
    }

    /// The state a unit that holds the tested conditions `held` draws, as `SetMatch::best` finds
    /// it.
    pub(crate) fn best(&self, held: ConditionBits) -> usize {
        Self::best_of(&self.states, held)
    }

    fn best_of(states: &[StateModels], held: ConditionBits) -> usize {
        SetMatch::best(states.iter().map(|state| {
            state.sets.iter().map(|set| SetMatch {
                common: (set.tested & held).count() + set.held,
                lacked: (set.tested & !held).count() + set.lacked,
            })
        }))
    }
}

impl StateClips {
    /// The clips of `animation`, a state's of the package at `package`.
    fn of(package: PackageIndex, animation: &StateAnimation) -> Self {
        let speed = animation.speed();
        Self {
            clips: animation
                .clips()
                .iter()
                .map(|clip| ClipFile {
                    path: AssetPath::from(PackageAssets::asset_path(package, &clip.animation)),
                    stride: clip.stride.map(FloatNum::float),
                })
                .collect(),
            idle: animation.idle(),
            mode: animation.mode(),
            start: animation.start(),
            maintain: animation.maintain(),
            restart: animation.restart(),
            speed: [speed.least(), speed.most()].map(FloatNum::float),
        }
    }
}

impl SetMask {
    /// The mask of `set`, of conditions `known` by their package, those `ignored` and its untested
    /// ones never held (02-engine-core.md, A set counts the conditions no test says).
    fn of(
        set: &StateSet,
        known: &BTreeMap<DeclaredName, Known>,
        ignored: impl Fn(&DeclaredName) -> bool,
    ) -> Self {
        let mut mask = Self {
            tested: ConditionBits::NONE,
            held: 0,
            lacked: set.untested(),
        };
        for name in set.names() {
            let known = *known
                .get(name)
                .expect("a read units file names no condition of no test");
            match known {
                _ if ignored(name) => mask.lacked += 1,
                Known::Tested(bit) => mask.tested |= ConditionBits::bit(bit),
                Known::Held => mask.held += 1,
                Known::Lacked => mask.lacked += 1,
            }
        }
        mask
    }
}

impl UnitTests {
    /// The tests of `conditions`, a package's, on a map of `map`, and what each condition is to a
    /// look: a map's condition held or lacked for the whole match, and each other tested, by its
    /// bit. A tag the match does not name, and a test past `ConditionBits::MOST`, are logged, and
    /// lacked.
    fn of(
        conditions: &BTreeMap<DeclaredName, ConditionTest>,
        map: &[DeclaredName],
        names: &MatchNames,
    ) -> PackageTests {
        let mut tests = Self::default();
        let mut known = BTreeMap::new();
        for (name, test) in conditions {
            let tag = |tag: &DeclaredName| {
                let found = names.named::<Tag>(tag.as_str());
                if found.is_none() {
                    let (condition, tag) = (name.as_str(), tag.as_str());
                    error!(condition, tag, "a look's condition names a tag of no name");
                }
                found
            };
            let tested = match test {
                ConditionTest::Map { own } => {
                    let held = map.contains(name);
                    let own = own
                        .as_ref()
                        .and_then(|own| Some([tag(&own.held)?, tag(&own.lacked)?]));
                    let Some([own_held, lacked]) = own else {
                        known.insert(name.clone(), if held { Known::Held } else { Known::Lacked });
                        continue;
                    };
                    Some(UnitTest::Map {
                        map: held,
                        held: own_held,
                        lacked,
                    })
                }
                ConditionTest::Tag { tag: named } => tag(named).map(UnitTest::Tag),
                ConditionTest::Moving { still_ms } => Some(UnitTest::Moving(
                    Duration::from_millis(u64::from(*still_ms)),
                )),
                ConditionTest::Life(share) => Some(UnitTest::Life(*share)),
                ConditionTest::Site { stage } => Some(UnitTest::Site(*stage)),
                ConditionTest::Dead => Some(UnitTest::Dead),
                ConditionTest::Owned => Some(UnitTest::Owned),
                ConditionTest::Door { door, stage } => {
                    let bit = UnitFacts::door_bit(*door, *stage);
                    if bit.is_none() {
                        let (condition, door) = (name.as_str(), *door);
                        error!(
                            condition,
                            door, "a look's condition tests a door past the last"
                        );
                    }
                    bit.map(UnitTest::Door)
                }
                ConditionTest::Deploy { stage } => Some(UnitTest::Deploy(*stage)),
                ConditionTest::Attacking => Some(UnitTest::Attacking),
                ConditionTest::Steer { stage } => Some(UnitTest::Steer(*stage)),
                ConditionTest::Attack { group, phase } => {
                    let bits = match phase {
                        Some(phase) => UnitFacts::attack_bit(*group, *phase),
                        None => UnitFacts::attack_bits(*group),
                    };
                    if bits.is_none() {
                        let (condition, group) = (name.as_str(), *group);
                        error!(
                            condition,
                            group, "a look's condition tests a weapon group past the last"
                        );
                    }
                    bits.map(UnitTest::Attack)
                }
            };
            let bit = tested.and_then(|test| {
                if tests.tests.len() >= ConditionBits::MOST {
                    error!(
                        condition = name.as_str(),
                        "a package's looks test too many conditions"
                    );
                    return None;
                }
                tests.tests.push(test);
                Some(tests.tests.len() - 1)
            });
            known.insert(name.clone(), bit.map_or(Known::Lacked, Known::Tested));
        }
        PackageTests { tests, known }
    }

    /// The tested conditions a unit of `facts` holds, by their bits.
    pub(crate) fn held(&self, facts: UnitFacts) -> ConditionBits {
        let mut held = ConditionBits::NONE;
        for (bit, test) in self.tests.iter().enumerate() {
            let holds = match *test {
                UnitTest::Tag(tag) => facts.tags.contains(tag),
                UnitTest::Map { map, held, lacked } => {
                    facts.tags.contains(held) || (map && !facts.tags.contains(lacked))
                }
                UnitTest::Moving(still) => facts.walks && facts.still_for <= still,
                UnitTest::Life(share) => facts
                    .life
                    .is_some_and(|[current, max]| share.holds(current, max)),
                UnitTest::Site(stage) => facts.site == Some(stage),
                UnitTest::Dead => facts.dead,
                UnitTest::Owned => facts.owned,
                UnitTest::Attacking => facts.attacking,
                UnitTest::Attack(bit) => facts.attacks & bit != 0,
                UnitTest::Door(bit) => facts.doors & bit != 0,
                UnitTest::Deploy(stage) => facts.deploy == Some(stage),
                UnitTest::Steer(stage) => facts.steer == Some(stage),
            };
            if holds {
                held |= ConditionBits::bit(bit);
            }
        }
        held
    }

    /// The bits of its tests that time ends while nothing else of the unit changes: a walk's, as
    /// it stands still, and an attack's, as each phase ends; a door's stage is timed by its pick.
    pub(crate) fn timed(&self) -> ConditionBits {
        let mut timed = ConditionBits::NONE;
        for (bit, test) in self.tests.iter().enumerate() {
            if matches!(test, UnitTest::Moving(_) | UnitTest::Attack(_)) {
                timed |= ConditionBits::bit(bit);
            }
        }
        timed
    }
}

impl Known {
    /// Whether a unit that holds the tested conditions `held` holds it.
    const fn holds(self, held: ConditionBits) -> bool {
        match self {
            Self::Tested(bit) => held.holds(bit),
            Self::Held => true,
            Self::Lacked => false,
        }
    }
}

impl UnitFacts {
    /// The bit of `doors` of the door at `door` at `stage`, three for each door; none for a door
    /// past the ten it holds.
    pub(crate) fn door_bit(door: u8, stage: DoorStage) -> Option<u32> {
        let stage = match stage {
            DoorStage::Opening => 0,
            DoorStage::Open => 1,
            DoorStage::Closing => 2,
        };
        let at = u32::from(door) * 3 + stage;
        (at < 30).then(|| 1 << at)
    }

    /// The bit of `attacks` of the weapon group at `group` at `phase`, four for each group; none
    /// for a group past the sixteen it holds.
    pub(crate) fn attack_bit(group: u8, phase: AttackPhase) -> Option<u64> {
        let phase = match phase {
            AttackPhase::PreAttack => 0,
            AttackPhase::Firing => 1,
            AttackPhase::Between => 2,
            AttackPhase::Reloading => 3,
        };
        let first = Self::attack_bits(group)?.trailing_zeros();
        Some(1 << (first + phase))
    }

    /// The bits of `attacks` of the weapon group at `group`, at any of its four phases; none for a
    /// group past the sixteen it holds.
    pub(crate) fn attack_bits(group: u8) -> Option<u64> {
        let at = u32::from(group) * 4;
        (at < u64::BITS).then(|| 0b1111 << at)
    }
}

#[cfg(test)]
mod tests;
