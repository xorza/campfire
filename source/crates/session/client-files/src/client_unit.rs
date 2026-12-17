use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::PackagePath;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::action_door::ActionDoor;
use crate::chassis::Chassis;
use crate::client_model::{ClientModel, ModelTop};
use crate::damage_look::DamageLook;
use crate::death_fall::DeathFall;
use crate::death_motion::DeathMotion;
use crate::orbit_look::OrbitLook;
use crate::panel_icon::PanelIcon;
use crate::panel_place::{PanelPlaces, PanelUpgrade};
use crate::ridden::Ridden;
use crate::set_match::SetMatch;
use crate::state_animation::{AnimationMode, StateAnimation};
use crate::state_set::StateSet;
use crate::state_system::{StateSystem, SystemBones};
use crate::stream_look::StreamLook;
use crate::tire_look::TireLook;
use crate::topple_look::ToppleLook;
use crate::tread_look::TreadLook;
use crate::wreck::{Wreck, WreckList};

/// A unit type's look: its draws, each of which draws its own state at its unit's place, all of
/// them; the look of each of its type's variations; the angle in degrees a client's preview of a
/// build places it at, 0 when it gives none; and the nodes its models turn by its unit's turret
/// angle and pitch and as its unit drives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientUnit {
    pub draws: Vec<LookDraw>,
    /// By its type's variations' order, what a unit of each draws in place of the look's own;
    /// none for a look that does not vary, whose own a unit of any variation draws, as a build
    /// preview and a client object do (02-engine-core.md, A look varies by its unit's variation).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variations: Vec<LookVariation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement_angle: Option<Num>,
    /// The name of the node its models turn by the unit's turret angle
    /// (04-capabilities/combat.md, A unit type may have a turret).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turret: Option<String>,
    /// The name of the node its models pitch by the unit's turret pitch
    /// (04-capabilities/combat.md, A turret may pitch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turret_pitch: Option<String>,
    /// The tires its models turn as its unit drives, of a look of a chassis (02-engine-core.md, A
    /// look's tires turn as its unit drives).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tires: Option<TireLook>,
    /// The groups of its type's weapons, by their actions' names, each of which an attack's
    /// condition tests by its place, as Zero Hour's `FIRING_A` tests the weapon of its object's
    /// slot A in each of its sets (09-zero-hour.md, A condition is the game's name for a test).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapons: Vec<Vec<DeclaredName>>,
    /// The effects a unit of its type plays as it dies (02-engine-core.md, A death plays its
    /// phases).
    #[serde(default, skip_serializing_if = "DeathLook::is_empty")]
    pub death: DeathLook,
    /// The effects its unit plays by its damage, none for a type of none (effects-left.md, A look
    /// plays effects by its unit's damage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage: Option<DamageLook>,
    /// How its unit's drawing falls once felled, of a type that topples (02-engine-core.md, A
    /// dying look may sink, collapse or fall).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topple: Option<ToppleLook>,
    /// The effect a projectile of its type plays where it ends, and the particle system it
    /// carries as it flies, each by its name in the effects file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trail: Option<DeclaredName>,
    /// The strip a projectile of its type draws with its fellow shots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<StreamLook>,
    /// The beam it draws from orbit down to it, of a type of a swelling pulse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orbit: Option<OrbitLook>,
    #[serde(default, skip_serializing_if = "TreadLook::is_empty")]
    pub tread: TreadLook,
    /// How its drawing pitches and rolls, of a type that rides treads, wheels or the air, or
    /// thrusts as it wobbles or spins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chassis: Option<Chassis>,
    /// How a chassis on treads rides over its unit, of a type a crusher drives over; none for one
    /// driven through (02-engine-core.md, A type says how it is ridden).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridden: Option<Ridden>,
    /// The least milliseconds its drawing holds each stage of a steer, of a type whose look steers;
    /// none for one that does not, whose steer never leaves the center (02-engine-core.md, A look
    /// may steer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steer_ms: Option<u32>,
    /// The door its unit's action drives, of a type whose first door its producing does not
    /// (02-engine-core.md, A door may follow its action's cooldown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<ActionDoor>,
    /// The buttons its unit's command panel places, none for a panel that lays its actions in
    /// slot order (02-engine-core.md, A look places its buttons).
    #[serde(default, skip_serializing_if = "PanelPlaces::is_empty")]
    pub panel: PanelPlaces,
    /// The panels its unit's upgrades put in place of `panel`, each while its unit holds its tag,
    /// the last in this order of those it holds winning, as Zero Hour's `CommandSetUpgrade`
    /// overrides its object's command set (02-engine-core.md, An upgrade swaps a look's panel).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panel_upgrades: Vec<PanelUpgrade>,
    /// The icon a button that stands for its unit shows, as a container's exit shows its rider,
    /// none for a type of none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<PanelIcon>,
    #[serde(default, skip_serializing_if = "UnitVoices::is_empty")]
    pub voices: UnitVoices,
    /// Who sees its unit on the minimap (02-engine-core.md, The minimap is drawn from the terrain
    /// at load).
    #[serde(default, skip_serializing_if = "RadarShown::is_everyone")]
    pub radar: RadarShown,
}

/// Who sees a unit on the minimap: every player whose team sees it; its owner alone, as Zero
/// Hour's `RADAR_PRIORITY_LOCAL_UNIT_ONLY`; or no one, as its `NOT_ON_RADAR`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RadarShown {
    #[default]
    Everyone,
    Owner,
    Never,
}

impl RadarShown {
    pub const fn is_everyone(&self) -> bool {
        matches!(self, Self::Everyone)
    }
}

/// The voices a unit of a type answers with, each by its sound's name in the effects file, none
/// where it gives none (02-engine-core.md, A look names its voices): as a selection takes it, as it
/// is ordered to move and to attack, and as its player trains it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitVoices {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub select: Option<DeclaredName>,
    #[serde(default, rename = "move", skip_serializing_if = "Option::is_none")]
    pub walk: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<DeclaredName>,
}

impl UnitVoices {
    /// No voice.
    pub const NONE: Self = Self {
        select: None,
        walk: None,
        attack: None,
        created: None,
    };

    pub fn is_empty(&self) -> bool {
        *self == Self::NONE
    }
}

/// What a unit of a type plays as it dies, each effect by its name in the effects file: as it dies,
/// at the middle of the time its type keeps it dead, and as it goes, as Zero Hour's slow death
/// plays an FX list in its `INITIAL`, `MIDPOINT` and `FINAL` phases (02-engine-core.md, A death
/// plays its phases); the wrecks each phase throws; an aircraft's fall (02-engine-core.md, A
/// death names its wrecks by phase; 02-engine-core.md, An aircraft's death falls as a wreck); and
/// how its drawing moves while its death keeps it (02-engine-core.md, A dying look may sink,
/// collapse or fall).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathLook {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub middle: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub end: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "DeathWrecks::is_empty")]
    pub wrecks: DeathWrecks,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fall: Option<DeathFall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<DeathMotion>,
}

/// The wrecks each phase of a death throws, of each a list drawn at random.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathWrecks {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start: Vec<WreckList>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub middle: Vec<WreckList>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub end: Vec<WreckList>,
}

impl DeathLook {
    /// The death of no effect.
    pub const NONE: Self = Self {
        start: Vec::new(),
        middle: Vec::new(),
        end: Vec::new(),
        wrecks: DeathWrecks::NONE,
        fall: None,
        motion: None,
    };

    /// Whether it plays nothing.
    pub const fn is_empty(&self) -> bool {
        self.start.is_empty()
            && self.middle.is_empty()
            && self.end.is_empty()
            && self.wrecks.is_empty()
            && self.fall.is_none()
            && self.motion.is_none()
    }
}

impl DeathWrecks {
    /// No wreck.
    pub const NONE: Self = Self {
        start: Vec::new(),
        middle: Vec::new(),
        end: Vec::new(),
    };

    pub const fn is_empty(&self) -> bool {
        self.start.is_empty() && self.middle.is_empty() && self.end.is_empty()
    }
}

/// The look of one of a type's variations: its draws, the names of the nodes its models turn by
/// the unit's turret angle and pitch, and its tires, as each variation's models name their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookVariation {
    pub draws: Vec<LookDraw>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turret: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turret_pitch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tires: Option<TireLook>,
}

/// One of a look's draws, as a Zero Hour object draws each of its draw modules: its states, of
/// which a unit draws the one whose conditions best match its own, and the conditions it ignores
/// as it matches them, as no unit held them (02-engine-core.md, A look is states of conditions).
/// The first state is the draw's default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LookDraw {
    states: Vec<LookState>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ignore: Vec<DeclaredName>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    transitions: Vec<LookTransition>,
    #[serde(skip_serializing_if = "MarkedClips::is_stilled")]
    marked: MarkedClips,
    #[serde(skip_serializing_if = "SystemBones::is_placed")]
    system_bones: SystemBones,
}

/// What a draw's clips do while its unit holds a tag whose mark stills them: stop, or play on, as
/// a Zero Hour draw module of `AnimationsRequirePower = No` animates disabled by power
/// (02-engine-core.md, A tag marks its unit).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkedClips {
    #[default]
    Stilled,
    Played,
}

impl MarkedClips {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes a reference"
    )]
    const fn is_stilled(&self) -> bool {
        matches!(self, Self::Stilled)
    }
}

/// A state of a draw: the sets of conditions it is drawn for, each a set its unit may hold;
/// its models, its animation, and the meters its models rise by as its unit's site is built; its
/// key, which names it to a transition; the key of the state it lets finish its animation before
/// it is drawn; and the particle systems it runs while it is drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookState {
    pub sets: Vec<StateSet>,
    pub models: Vec<ClientModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<StateAnimation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rise: Option<Num>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<DeclaredName>,
    /// The barrels of its models' weapon slots, where a shot's fire effect plays and which flash
    /// it shows, by the slot's place among the look's weapons, none for a slot of no barrel,
    /// whose effect plays at its unit's place (02-engine-core.md, A shot's effect at its barrel;
    /// 02-engine-core.md, A shot shows its barrel's flash).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fire_bones: Vec<FireBone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<StateSystem>,
}

/// The barrels of the weapon slot `slot` of the state's model at the place `model` among its
/// models, in the order its shots take them, where each shot's fire effect plays and which muzzle
/// flash it shows, each node of that model's (02-engine-core.md, A carried model's barrels
/// are its carrier's).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireBone {
    pub slot: u8,
    pub model: u8,
    pub barrels: Vec<FireBarrel>,
}

/// A barrel of a weapon slot: the node its shot's fire effect plays at, none for a barrel whose
/// shot plays it at its unit; and its muzzle flash, none for a barrel of none.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireBarrel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flash: Option<BarrelFlash>,
}

/// A barrel's muzzle flash: the nodes of the name `node`, which its state hides, and which each
/// shot of the barrel shows for `ms` milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarrelFlash {
    pub node: String,
    pub ms: u32,
}

/// What a draw draws between a state of the key `from` and one of the key `to`, as Zero Hour's
/// `TransitionState` (02-engine-core.md, A state plays its animation by its mode).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LookTransition {
    from: DeclaredName,
    to: DeclaredName,
    #[serde(flatten)]
    shown: LookShown,
}

/// What a transition shows: its models, its animation, played once, the meters its models rise by
/// as its unit's site is built, and the particle systems it runs while it is drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LookShown {
    pub models: Vec<ClientModel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animation: Option<StateAnimation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rise: Option<Num>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<StateSystem>,
}

impl ClientUnit {
    /// The look of `draws`, of no variation.
    pub const fn new(draws: Vec<LookDraw>) -> Self {
        Self {
            draws,
            variations: Vec::new(),
            placement_angle: None,
            turret: None,
            turret_pitch: None,
            tires: None,
            weapons: Vec::new(),
            death: DeathLook::NONE,
            damage: None,
            topple: None,
            end: None,
            trail: None,
            stream: None,
            orbit: None,
            tread: TreadLook {
                systems: Vec::new(),
                track: None,
            },
            chassis: None,
            ridden: None,
            steer_ms: None,
            door: None,
            panel: PanelPlaces::EMPTY,
            panel_upgrades: Vec::new(),
            icon: None,
            voices: UnitVoices::NONE,
            radar: RadarShown::Everyone,
        }
    }

    /// A look of `models` alone, drawn whatever its unit holds: one draw of one state, drawn for
    /// no condition; no draw for no model.
    pub fn still(models: Vec<ClientModel>) -> Self {
        let draws = (!models.is_empty()).then(|| LookDraw::still(models));
        Self::new(draws.into_iter().collect())
    }

    /// Adds to `files` each file its draws, its variations' and its death's wrecks draw a model
    /// of.
    pub(crate) fn model_files<'a>(&'a self, files: &mut Vec<&'a PackagePath>) {
        let Self {
            draws,
            variations,
            placement_angle: _,
            turret: _,
            turret_pitch: _,
            tires: _,
            weapons: _,
            death,
            damage: _,
            topple: _,
            end: _,
            trail: _,
            stream: _,
            orbit: _,
            tread: _,
            chassis: _,
            ridden: _,
            steer_ms: _,
            door: _,
            panel: _,
            panel_upgrades: _,
            icon: _,
            voices: _,
            radar: _,
        } = self;
        let varied = variations.iter().flat_map(|variation| {
            let LookVariation {
                draws,
                turret: _,
                turret_pitch: _,
                tires: _,
            } = variation;
            draws
        });
        for draw in draws.iter().chain(varied) {
            draw.model_files(files);
        }
        let DeathLook {
            start: _,
            middle: _,
            end: _,
            wrecks: DeathWrecks { start, middle, end },
            fall: _,
            motion: _,
        } = death;
        for WreckList(wrecks) in start.iter().chain(middle).chain(end) {
            for wreck in wrecks {
                let Wreck {
                    models,
                    count: _,
                    offset: _,
                    launch: _,
                    spin: _,
                    sink: _,
                } = wreck;
                files.extend(models);
            }
        }
    }

    /// Each draw of it and of each of its variations.
    pub fn every_draw(&self) -> impl Iterator<Item = &LookDraw> {
        let variations = self
            .variations
            .iter()
            .flat_map(|variation| &variation.draws);
        self.draws.iter().chain(variations)
    }
}

impl LookDraw {
    /// The draw of `states`, its default first, that ignores `ignore`, of `transitions`, each
    /// of a pair of keys once; none for no state, for a state of no set of conditions, which no
    /// unit draws, for a state that rises by less than 0, or for two transitions of one pair.
    pub fn new(
        states: Vec<LookState>,
        ignore: Vec<DeclaredName>,
        transitions: Vec<LookTransition>,
    ) -> Option<Self> {
        let drawn = !states.is_empty()
            && (states.iter()).all(|state| !state.sets.is_empty() && rises(state.rise));
        let mut pairs: Vec<[&DeclaredName; 2]> = transitions
            .iter()
            .map(|transition| [&transition.from, &transition.to])
            .collect();
        pairs.sort_unstable();
        let once = pairs.windows(2).all(|pair| pair[0] != pair[1]);
        (drawn && once).then_some(Self {
            states,
            ignore,
            transitions,
            marked: MarkedClips::Stilled,
            system_bones: SystemBones::Placed,
        })
    }

    /// Adds to `files` each file its states and its transitions draw a model of.
    fn model_files<'a>(&'a self, files: &mut Vec<&'a PackagePath>) {
        let Self {
            states,
            ignore: _,
            transitions,
            marked: _,
            system_bones: _,
        } = self;
        let states = states.iter().map(|state| {
            let LookState {
                sets: _,
                models,
                animation,
                rise: _,
                key: _,
                waits_for: _,
                fire_bones: _,
                systems: _,
            } = state;
            (models, animation)
        });
        let transitions = transitions.iter().map(|transition| {
            let LookTransition {
                from: _,
                to: _,
                shown:
                    LookShown {
                        models,
                        animation,
                        rise: _,
                        systems: _,
                    },
            } = transition;
            (models, animation)
        });
        for (models, animation) in states.chain(transitions) {
            files.extend(models.iter().map(ClientModel::file));
            if let Some(animation) = animation {
                animation.model_files(files);
            }
        }
    }

    /// Adds `model` to the models of each of its states, as a portable structure is drawn at its
    /// container in every state (02-engine-core.md, A model may be drawn at another's bone).
    pub fn add_model(&mut self, model: &ClientModel) {
        for state in &mut self.states {
            state.models.push(model.clone());
        }
    }

    /// The draw of `models` alone, drawn for no condition.
    pub fn still(models: Vec<ClientModel>) -> Self {
        Self {
            states: vec![LookState::new(vec![StateSet::default()], models)],
            ignore: Vec::new(),
            transitions: Vec::new(),
            marked: MarkedClips::Stilled,
            system_bones: SystemBones::Placed,
        }
    }

    /// What its clips do under a mark that stills them.
    pub const fn marked(&self) -> MarkedClips {
        self.marked
    }

    /// The draw whose clips do `marked` under a mark that stills them.
    #[must_use]
    pub const fn with_marked(mut self, marked: MarkedClips) -> Self {
        self.marked = marked;
        self
    }

    pub fn states(&self) -> &[LookState] {
        &self.states
    }

    pub fn states_mut(&mut self) -> &mut [LookState] {
        &mut self.states
    }

    /// Where its systems stand as its models move.
    pub const fn system_bones(&self) -> SystemBones {
        self.system_bones
    }

    /// The draw whose systems stand as `system_bones` says.
    #[must_use]
    pub const fn with_system_bones(mut self, system_bones: SystemBones) -> Self {
        self.system_bones = system_bones;
        self
    }

    /// The systems of each of its states, then of each of its transitions.
    pub fn systems_mut(&mut self) -> impl Iterator<Item = &mut Vec<StateSystem>> {
        let states = self.states.iter_mut().map(|state| &mut state.systems);
        let transitions =
            (self.transitions.iter_mut()).map(|transition| &mut transition.shown.systems);
        states.chain(transitions)
    }

    pub fn ignore(&self) -> &[DeclaredName] {
        &self.ignore
    }

    pub fn transitions(&self) -> &[LookTransition] {
        &self.transitions
    }

    /// The state a unit draws that holds each condition `held` says it holds, a condition the
    /// draw ignores, and each untested one, never held, as `SetMatch::best` finds it.
    pub fn best_state(&self, held: impl Fn(&DeclaredName) -> bool) -> usize {
        let holds = |name: &DeclaredName| !self.ignore.contains(name) && held(name);
        SetMatch::best(self.states.iter().map(|state| {
            state.sets.iter().map(|set| {
                let names = set.names();
                let common = names.iter().filter(|name| holds(name)).count();
                let common = u32::try_from(common).expect("a set's conditions count in a u32");
                let all = u32::try_from(names.len()).expect("a set's conditions count in a u32");
                SetMatch {
                    common,
                    lacked: all - common + set.untested(),
                }
            })
        }))
    }

    /// Each condition its states, its ignore and its models' upgrades name.
    pub fn conditions(&self) -> impl Iterator<Item = &DeclaredName> {
        let sets = self
            .states
            .iter()
            .flat_map(|state| state.sets.iter().flat_map(StateSet::names));
        let models = self.states.iter().flat_map(|state| &state.models);
        let models = models.chain(
            self.transitions
                .iter()
                .flat_map(|transition| &transition.shown.models),
        );
        let upgrades = models.flat_map(|model| &model.upgrades);
        sets.chain(&self.ignore)
            .chain(upgrades.map(|upgrade| &upgrade.condition))
    }
}

impl LookState {
    /// The state of `sets` and `models`, of no animation and no key.
    pub const fn new(sets: Vec<StateSet>, models: Vec<ClientModel>) -> Self {
        Self {
            sets,
            models,
            animation: None,
            rise: None,
            key: None,
            waits_for: None,
            fire_bones: Vec::new(),
            systems: Vec::new(),
        }
    }

    /// The top of the highest of its models, of those whose top is known; none when none is.
    pub fn top(&self) -> Option<ModelTop> {
        let tops = self.models.iter().filter_map(|model| model.top);
        tops.reduce(|top, other| if other.get() > top.get() { other } else { top })
    }
}

impl LookTransition {
    /// The transition from the key `from` to the key `to` that shows `shown`, whose animation
    /// plays once; none for a transition from a key to itself, or of an animation of a mode
    /// other than once, as no transition of them ever ends, or one that rises by less than 0.
    pub fn new(from: DeclaredName, to: DeclaredName, shown: LookShown) -> Option<Self> {
        let once = shown.animation.as_ref().is_none_or(|animation| {
            matches!(
                animation.mode(),
                AnimationMode::Once | AnimationMode::OnceBackwards
            )
        });
        (from != to && once && rises(shown.rise)).then_some(Self { from, to, shown })
    }

    pub const fn from(&self) -> &DeclaredName {
        &self.from
    }

    pub const fn to(&self) -> &DeclaredName {
        &self.to
    }

    pub const fn shown(&self) -> &LookShown {
        &self.shown
    }
}

/// Whether a state's rise, `rise`, is none or at least 0.
fn rises(rise: Option<Num>) -> bool {
    rise.is_none_or(|rise| rise >= Num::ZERO)
}

/// A package's file is untrusted, so a transition from a key to itself, of an animation that plays
/// other than once, or that rises by less than 0, fails to read.
impl<'de> Deserialize<'de> for LookTransition {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            from: DeclaredName,
            to: DeclaredName,
            models: Vec<ClientModel>,
            #[serde(default)]
            animation: Option<StateAnimation>,
            #[serde(default)]
            rise: Option<Num>,
            #[serde(default)]
            systems: Vec<StateSystem>,
        }
        let Fields {
            from,
            to,
            models,
            animation,
            rise,
            systems,
        } = Fields::deserialize(deserializer)?;
        let shown = LookShown {
            models,
            animation,
            rise,
            systems,
        };
        Self::new(from, to, shown).ok_or_else(|| {
            D::Error::custom(
                "a transition is from its key to itself, plays other than once, or sinks",
            )
        })
    }
}

/// A package's file is untrusted, so a draw of no state, of a state of no set of conditions or
/// that rises by less than 0, or of two transitions of one pair of keys fails to read.
impl<'de> Deserialize<'de> for LookDraw {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            states: Vec<LookState>,
            #[serde(default)]
            ignore: Vec<DeclaredName>,
            #[serde(default)]
            transitions: Vec<LookTransition>,
            #[serde(default)]
            marked: MarkedClips,
            #[serde(default)]
            system_bones: SystemBones,
        }
        let Fields {
            states,
            ignore,
            transitions,
            marked,
            system_bones,
        } = Fields::deserialize(deserializer)?;
        let draw = Self::new(states, ignore, transitions)
            .map(|draw| draw.with_marked(marked).with_system_bones(system_bones));
        draw.ok_or_else(|| {
            D::Error::custom(
                "a draw has no state, a state of no set or that sinks, or a pair's transition twice",
            )
        })
    }
}
