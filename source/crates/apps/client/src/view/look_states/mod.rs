use std::time::Duration;

use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle};
use bevy::animation::{AnimationClip, AnimationPlayer};
use bevy::app::{App, Plugin, Update};
use bevy::asset::{AssetApp, AssetServer, Assets};
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Allow, Changed, Has, Or};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Local, ParamSet, Query, Res, ResMut};
use bevy::time::Time;
use bevy::transform::components::Transform;
use campfire_actions::{ActionProgress, ActionSlots, SlotTimes};
use campfire_client_files::{DoorDrive, DoorStage, SiteStage};
use campfire_combat::ClipShots;
use campfire_common::{Tick, Ticks};
use campfire_declarations::ById;
use campfire_math::Num;
use campfire_production::{DoorPhase, DoorTimes, Doors, Node, Site, SiteProgress, Sold};
use campfire_sim::{MatchRate, Position, SimTick, Unpredicted};
use campfire_units::{Dead, Destination, Facing, Life, Owner, Variation};
use campfire_values::{ActionId, UnitTags, UnitType};

use crate::view::drawing::{Drawing, DrawingOf};
use crate::view::fire_seen::{FireSeen, SightSystems};
use crate::view::float_num::FloatNum;
use crate::view::glide::{FrameClocks, Glide};
use crate::view::look_clips::{ClipHidden, ClipPivot, ClipTiming, LookClips};
use crate::view::look_states::draw_show::{
    Change, ClipPose, ClipRun, ClipStep, DrawShow, Renode, ShowCx,
};
use crate::view::look_states::drawn_steer::DrawnSteer;
use crate::view::look_states::slot_attack::{AttackParts, ClipLack};
use crate::view::match_colors::Paint;
use crate::view::model_scenes::ModelScenes;
use crate::view::producer_doors::ProducerDoors;
use crate::view::tag_marks::TagMarks;
use crate::view::unit_looks::condition_bits::ConditionBits;
use crate::view::unit_looks::look_model::{ModelSpawn, NodeStock};
use crate::view::unit_looks::look_scenes::LookScenes;
use crate::view::unit_looks::state_barrels::BarrelAt;
use crate::view::unit_looks::{DrawStates, LookDraws, UnitFacts, UnitLooks};
use crate::view::unit_models::DressSystems;
use crate::view::unit_models::Replaces;
use crate::view::unit_models::at_bone::AtBone;
use crate::view::unit_models::dressed::Dressed;
use crate::view::view_clock::ViewClock;
use crate::view::view_dice::ViewDice;
use crate::view::view_systems::{DrawSystems, ViewSystems};
use crate::view::weapon_clips::WeaponClips;
use crate::view::worn::Worn;

pub(crate) mod draw_show;
mod drawn_steer;
pub(crate) mod slot_attack;

/// Draws each unit of a look of states in the state of each of its draws whose conditions best
/// match its own, which it picks again as what its conditions test changes: its life, its tags, its
/// destination, its site, its attack, and whether it moved of late (02-engine-core.md, A look is
/// states of conditions); and plays each state's clip by its mode, through a transition between two
/// states of one, and its idle clips one after another (02-engine-core.md, A state plays its
/// animation by its mode). A state of other models than the last spawns them hidden, and they
/// replace the last as they are dressed, so the unit is never drawn of none.
#[derive(Debug)]
pub(crate) struct LookStatesPlugin;

/// On the root of a unit's drawing of a look of draws: its type and variation, whose draws it
/// draws; the tested conditions its unit held when its states were last picked, none before the
/// first; the rounds its weapon groups' clips lacked then, by the groups' places, and what its
/// node held then; when its unit last moved; its steer, of a look that steers, from when its unit
/// is first seen; whether its unit held a site or a sale when its clips last played, either of
/// which sinks the models of a state that rises; the tick its states were last picked at; its
/// dice; and how it shows each of its draws.
#[derive(Component, Debug)]
pub(crate) struct LookStates {
    unit_type: UnitType,
    variation: Option<Variation>,
    held: Option<ConditionBits>,
    lacks: Vec<u16>,
    stock: Option<NodeStock>,
    moved: Duration,
    steering: Option<DrawnSteer>,
    rising: bool,
    /// The tick its states were last picked at, since which a shot of a slot strikes.
    picked: Tick,
    /// What the drawing draws its clips, their starts and their speeds of, as Zero Hour's client
    /// draws them of `GameClientRandomValue`, of a seed of its unit, which no sim reads.
    dice: ViewDice,
    draws: Vec<DrawShow>,
}

/// The barrels a weapon slot fires from in the state shown, and the spawned model whose nodes
/// their bones and flashes name by place, none during a transition, whose shots play at their
/// unit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SlotBarrels<'l> {
    pub(crate) barrels: &'l [BarrelAt],
    pub(crate) model: Option<Entity>,
}

/// The units whose conditions' parts changed: their life, their tags, their destination, and
/// what shows their models' nodes, as their clips and their node.
type Retested<'w, 's> = Query<
    'w,
    's,
    &'static Drawing,
    (
        Or<(
            Changed<Life>,
            Changed<UnitTags>,
            Changed<Destination>,
            Changed<SiteProgress>,
            Changed<ActionProgress>,
            Changed<SlotTimes>,
            Changed<ClipShots>,
            Changed<Doors>,
            Changed<Owner>,
            Changed<Node>,
            Added<Dead>,
        )>,
        Allow<Unpredicted>,
    ),
>;

/// The new drawings of look states, and every drawing of them.
type Roots<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, Entity, Added<LookStates>>,
        Query<
            'static,
            'static,
            (
                &'static DrawingOf,
                &'static mut LookStates,
                Option<&'static FireSeen>,
            ),
        >,
    ),
>;

/// What the pick keeps between its runs: the drawings a condition time ends visits again, the
/// drawings it visits, and what a unit's clips lack.
type PickScratch<'s> = (
    Local<'s, Vec<Entity>>,
    Local<'s, Vec<Entity>>,
    Local<'s, Vec<ClipLack>>,
);

/// The units whose place changed, which moved.
type Moved<'w, 's> = Query<'w, 's, &'static Drawing, (Changed<Position>, Allow<Unpredicted>)>;

/// The units that turned, whose steer may move.
type Turned<'w, 's> = Query<'w, 's, &'static Drawing, (Changed<Facing>, Allow<Unpredicted>)>;

/// The units that moved, and those that turned.
type Moves<'w, 's> = (Moved<'w, 's>, Turned<'w, 's>);

/// The units that came back from their deaths, and those that lost their owners.
type Unheld<'w, 's> = (
    RemovedComponents<'w, 's, Dead>,
    RemovedComponents<'w, 's, Owner>,
);

/// What a unit holds that its look's tests read, its owner among them, its site, which raises a
/// state's models as it is built, and its team and its guise, whose team paints its models.
type UnitParts<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static Life>,
        &'static UnitTags,
        Option<&'static Destination>,
        Option<(&'static Site, &'static SiteProgress)>,
        Has<Dead>,
        Has<Owner>,
        Worn,
        (Option<&'static Node>, Option<&'static Facing>),
    ),
    Allow<Unpredicted>,
>;

/// What each unit type's node holds at most, where the match has nodes.
type Stocks<'w> = Option<Res<'w, ById<UnitType, Node>>>;

/// What a unit holds that its attack's phase reads: its progress and slots, and its slots' times
/// and its clips' shots, where its client holds them.
type AttackQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static ActionProgress,
        &'static ActionSlots,
        Option<&'static SlotTimes>,
        Option<&'static ClipShots>,
    ),
    Allow<Unpredicted>,
>;

/// What a pick reads beside the units: the match's clock, the looks, the sim's tick, which an
/// attack's phase and a door's stage read, and its rate, at which an action's door counts its
/// times, and the weapons' clips.
type PickReads<'w> = (
    Res<'w, Time<ViewClock>>,
    Res<'w, UnitLooks>,
    (Res<'w, SimTick>, Res<'w, MatchRate>),
    Res<'w, WeaponClips>,
);

/// What a play reads beside the units: the match's clock and the frame's clocks, the looks, the
/// sim's tick, and the tag marks, which still a unit's clips.
type PlayReads<'w> = (
    Res<'w, Time<ViewClock>>,
    FrameClocks<'w>,
    Res<'w, UnitLooks>,
    Res<'w, SimTick>,
    Option<Res<'w, TagMarks>>,
);

/// What a producer's doors read: each producer's doors, and its type's door times.
type DoorReads<'w, 's> = (
    Query<'w, 's, (&'static Doors, &'static UnitType), Allow<Unpredicted>>,
    Res<'w, ProducerDoors>,
);

/// The players of the models' clips, each with its graph.
type Players<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut AnimationPlayer,
        Option<&'static AnimationGraphHandle>,
    ),
>;

/// A drawing's root as its clips play: the root, its unit, its glide, which gives its walk, and
/// its states.
type PlayedRoot<'a> = (Entity, &'a DrawingOf, &'a Glide, &'a mut LookStates);

/// What gives a drawing at rest a frame's play again: the models dressed, or dressed again, since
/// the last, each under its drawing's root, and the units that took a site or a sale.
type Woken<'w, 's> = (
    Query<'w, 's, &'static ChildOf, Changed<Dressed>>,
    Query<'w, 's, &'static Drawing, (Or<(Added<Site>, Added<Sold>)>, Allow<Unpredicted>)>,
);

/// What a draw's models hold that its clip and its rise pose: their dressing and the meshes their
/// clip hides, their clips' players, their nodes' visibilities, and their places.
type ModelParts<'w, 's> = (
    Query<'w, 's, (&'static Dressed, &'static mut ClipHidden)>,
    Players<'w, 's>,
    Query<'w, 's, &'static mut Visibility>,
    Query<'w, 's, &'static mut Transform>,
);

/// The loaded scenes, the looks' scenes, the clips, their timings, animations and graphs, and the
/// asset server.
type ShowAssets<'w> = (
    ResMut<'w, ModelScenes>,
    Res<'w, LookScenes>,
    ResMut<'w, LookClips>,
    (Res<'w, Assets<ClipTiming>>, Res<'w, Assets<AnimationClip>>),
    ResMut<'w, Assets<AnimationGraph>>,
    Res<'w, AssetServer>,
);

impl Plugin for LookStatesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LookClips>();
        app.init_resource::<WeaponClips>();
        app.init_resource::<ProducerDoors>();
        app.init_asset::<ClipTiming>();
        app.add_systems(
            Update,
            (Self::pick, Self::play)
                .chain()
                .after(DrawSystems)
                .after(SightSystems)
                .before(DressSystems)
                .in_set(ViewSystems),
        );
    }
}

impl LookStates {
    /// The barrels the weapon slot `slot` fires from, of the first of its draws whose shown state,
    /// or the state its transition goes to, names them, of its look in `looks`, and the model
    /// whose nodes they are, none during a transition; none when no draw names them
    /// (02-engine-core.md, A carried model's barrels are its carrier's).
    pub(crate) fn barrels<'l>(&self, looks: &'l UnitLooks, slot: u8) -> Option<SlotBarrels<'l>> {
        let draws = looks.draws(self.unit_type, self.variation)?.draws();
        self.draws.iter().zip(draws).find_map(|(show, draw)| {
            let state = &draw.states()[show.state()?];
            let bones = state.barrels.iter().find(|bones| bones.slot == slot)?;
            Some(SlotBarrels {
                barrels: &bones.barrels,
                model: show.state_model(bones.model),
            })
        })
    }

    pub(crate) const fn unit_type(&self) -> UnitType {
        self.unit_type
    }

    /// Each of its draws, of its look in `looks`, with how it shows it; none for a type of no
    /// look.
    pub(crate) fn shows<'l>(
        &'l self,
        looks: &'l UnitLooks,
    ) -> Option<impl Iterator<Item = (&'l DrawStates, &'l DrawShow)>> {
        let draws = looks.draws(self.unit_type, self.variation)?.draws();
        Some(draws.iter().zip(&self.draws))
    }

    /// The states of a unit of `unit_type` and `variation` that draws `draws`, none picked yet,
    /// its dice of `seed`.
    pub(crate) fn new(
        unit_type: UnitType,
        variation: Option<Variation>,
        draws: &LookDraws,
        seed: u64,
    ) -> Self {
        Self {
            unit_type,
            variation,
            held: None,
            lacks: Vec::new(),
            stock: None,
            moved: Duration::ZERO,
            steering: None,
            rising: true,
            picked: Tick::default(),
            dice: ViewDice::new(seed),
            draws: vec![DrawShow::default(); draws.draws().len()],
        }
    }

    /// Whether a frame's play has work of it: a draw whose clip is not held, or a site or a sale
    /// of its unit, which may sink its models.
    fn plays(&self) -> bool {
        self.rising || self.draws.iter().any(DrawShow::moves)
    }
}

impl LookStatesPlugin {
    /// Picks the states of each new drawing, of each unit whose conditions' parts changed, that
    /// moved, that turned, that came back from its death or lost its owner, and of each that held
    /// a condition time ends, of its walk, its attack or its steer, as it may hold another now; and
    /// asks each draw to show its state anew.
    fn pick(
        (time, looks, (tick, rate), weapons): PickReads<'_>,
        (mut loaded, scenes, mut clips, (timings, animations), mut graphs, assets): ShowAssets<'_>,
        (retested, (moved, turned), (mut revived, mut unowned), drawn): (
            Retested<'_, '_>,
            Moves<'_, '_>,
            Unheld<'_, '_>,
            Query<'_, '_, &'static Drawing, Allow<Unpredicted>>,
        ),
        (units, armed, (doors, producers), stocks): (
            UnitParts<'_, '_>,
            AttackQuery<'_, '_>,
            DoorReads<'_, '_>,
            Stocks<'_>,
        ),
        (replacing, at_bones, mut roots): (
            Query<'_, '_, &'static Replaces>,
            Query<'_, '_, &'static AtBone>,
            Roots<'_, '_>,
        ),
        (mut timed, mut visits, mut lacks): PickScratch<'_>,
        mut commands: Commands<'_, '_>,
    ) {
        let now = time.elapsed();
        visits.clear();
        visits.extend(roots.p0().iter());
        visits.extend(retested.iter().map(Drawing::root));
        let revived = revived.read().chain(unowned.read());
        let revived = revived.filter_map(|unit| drawn.get(unit).ok());
        visits.extend(revived.map(Drawing::root));
        let mut roots = roots.p1();
        for drawing in &moved {
            if let Ok((_, mut states, _)) = roots.get_mut(drawing.root()) {
                states.moved = now;
                visits.push(drawing.root());
            }
        }
        // A turn moves the steer of a look that steers alone.
        for drawing in &turned {
            if let Ok((_, states, _)) = roots.get(drawing.root())
                && looks.steer(states.unit_type).is_some()
            {
                visits.push(drawing.root());
            }
        }
        visits.append(&mut timed);
        visits.sort_unstable();
        visits.dedup();
        for &root in &*visits {
            let Ok((&DrawingOf(unit), mut states, seen)) = roots.get_mut(root) else {
                continue;
            };
            let (
                Ok((life, &tags, destination, site, dead, owned, worn, (node, facing))),
                Some(draws),
                Some(tests),
            ) = (
                units.get(unit),
                looks.draws(states.unit_type, states.variation),
                looks.tests(states.unit_type),
            )
            else {
                continue;
            };
            let groups = looks.weapons(states.unit_type);
            let arms = armed.get(unit).ok();
            let attacking = arms.is_some_and(|(progress, ..)| progress.attack_target().is_some());
            lacks.clear();
            let attacks = match arms {
                Some((progress, slots, times, clips)) if !groups.is_empty() => {
                    let parts = AttackParts {
                        progress,
                        slots,
                        times,
                        clips,
                        seen,
                        weapons: &weapons,
                        picked: states.picked,
                        now: tick.start(),
                    };
                    Self::lacks(&parts, groups, &mut lacks);
                    Self::attacks(&parts, groups)
                }
                _ => 0,
            };
            states.picked = tick.start();
            // A clip that reloads comes back full with no change the client sees.
            if lacks.iter().any(|lack| lack.reloads) {
                timed.push(root);
            }
            let rounds = lacks.iter().map(|lack| lack.rounds);
            let lacked = if states.lacks.iter().copied().eq(rounds.clone()) {
                Change::Same
            } else {
                states.lacks.clear();
                states.lacks.extend(rounds);
                Change::Changed
            };
            let stock = node.and_then(|node| {
                let most = stocks.as_ref()?.get(states.unit_type)?.amount();
                NodeStock::of(node.amount(), most)
            });
            let restocked = if states.stock == stock {
                Change::Same
            } else {
                states.stock = stock;
                Change::Changed
            };
            let door_times = doors
                .get(unit)
                .ok()
                .and_then(|(doors, &unit_type)| Some((doors, producers.of(unit_type)?)));
            let at = tick.start();
            let mut doors = door_times.map_or(0, |(doors, times)| Self::doors(doors, times, at));
            // A door's stage that time ends: its opening, its open time and its closing.
            if door_times.is_some_and(|(doors, times)| !Self::doors_settled(doors, times, at)) {
                timed.push(root);
            }
            // A site's door is closed, as `MissileLauncherBuildingUpdate` decides nothing under
            // construction.
            let door = looks
                .door(states.unit_type)
                .zip(arms)
                .filter(|_| site.is_none());
            let door_at = door.and_then(|(door, (_, slots, times, _))| {
                let mut held = (0..=u8::MAX).zip(slots.iter());
                let (slot, _) = held.find(|(_, held)| held.action == Some(door.action))?;
                let time = times?.slot(slot)?;
                let used = seen.and_then(|seen| seen.fired(slot));
                Some((door.drives, door.at(time, used, at, *rate)))
            });
            let mut deploy = None;
            if let Some((drives, door_at)) = door_at {
                match drives {
                    DoorDrive::FirstDoor => {
                        let stage = door_at
                            .stage
                            .and_then(|stage| UnitFacts::door_bit(0, stage));
                        doors |= stage.unwrap_or(0);
                    }
                    DoorDrive::Deploy => deploy = door_at.stage,
                }
                if !door_at.settled {
                    timed.push(root);
                }
            }
            // A steer that time may still move is seen again the next frame.
            let steer = looks
                .steer(states.unit_type)
                .zip(facing)
                .and_then(|(hold, &facing)| {
                    let steering = states
                        .steering
                        .get_or_insert_with(|| DrawnSteer::new(hold, facing, now));
                    let stage = steering.seen(facing, now, rate.length());
                    if !steering.rests() {
                        timed.push(root);
                    }
                    stage
                });
            let facts = UnitFacts {
                tags: tags.tags,
                walks: destination.is_some_and(|destination| destination.get().is_some()),
                still_for: now.saturating_sub(states.moved),
                life: life.map(|life| [life.current(), life.max()]),
                site: site.map(|(_, progress)| {
                    if progress.get() == Num::ZERO {
                        SiteStage::Waiting
                    } else {
                        SiteStage::Started
                    }
                }),
                dead,
                owned,
                attacking,
                attacks,
                doors,
                deploy,
                steer,
            };
            let held = tests.held(facts);
            if !(held & tests.timed()).is_empty() {
                timed.push(root);
            }
            let picked = states.held != Some(held);
            if !picked && lacked == Change::Same && restocked == Change::Same {
                continue;
            }
            let changed = states
                .held
                .map_or(ConditionBits::NONE, |before| before ^ held);
            states.held = Some(held);
            let LookStates {
                dice,
                draws: shows,
                lacks: lacked_rounds,
                ..
            } = &mut *states;
            let mut cx = ShowCx {
                root,
                paint: Paint::of(worn.wearer(), tags.tags),
                held,
                lacks: lacked_rounds,
                stock,
                dice,
                spawn: ModelSpawn {
                    scenes: &scenes,
                    loaded: &mut loaded,
                    assets: &assets,
                },
                clips: &mut clips,
                timings: &timings,
                animations: &animations,
                graphs: &mut graphs,
                replacing: &replacing,
                at_bones: &at_bones,
                commands: &mut commands,
            };
            for (draw, show) in draws.draws().iter().zip(shows) {
                if picked {
                    show.request(draw, draw.best(held), &mut cx);
                }
                let renode = Renode {
                    held: changed,
                    lacks: lacked,
                    stock: restocked,
                };
                show.renode(draw, renode, &mut cx);
            }
        }
    }

    /// What the clip of each of its look's weapon groups `groups` lacks, by the groups' places, of
    /// a unit of `parts`, into `lacks`: the clip of its first slot of a weapon of the group, none
    /// for a group of no such slot.
    fn lacks(parts: &AttackParts<'_>, groups: &[Box<[ActionId]>], lacks: &mut Vec<ClipLack>) {
        lacks.extend(groups.iter().map(|weapons| {
            let slots = (0..=u8::MAX).zip(parts.slots.iter());
            let mut held = slots
                .filter(|(_, held)| held.action.is_some_and(|action| weapons.contains(&action)));
            held.next()
                .map_or_else(ClipLack::default, |(slot, _)| parts.slot(slot).lack())
        }));
    }

    /// The bits of `UnitFacts::doors` of a producer of `doors` and `times` at `now`: each door's
    /// stage but closed.
    fn doors(doors: &Doors, times: DoorTimes, now: Tick) -> u32 {
        (0..times.count)
            .filter_map(|at| {
                let stage = match doors.get(at)?.phase(now, times) {
                    DoorPhase::Opening => DoorStage::Opening,
                    DoorPhase::Open => DoorStage::Open,
                    DoorPhase::Closing => DoorStage::Closing,
                    DoorPhase::Closed => return None,
                };
                UnitFacts::door_bit(at, stage)
            })
            .fold(0, |bits, bit| bits | bit)
    }

    /// Whether each door of `doors` and `times` holds its stage at `now` until the producer uses it
    /// again: closed, or held open.
    fn doors_settled(doors: &Doors, times: DoorTimes, now: Tick) -> bool {
        (0..times.count).all(|at| doors.get(at).is_none_or(|door| door.settled(now, times)))
    }

    /// The bits of `UnitFacts::attacks` of a unit of `parts`: each phase a slot of its look's
    /// weapon group of `groups` is at.
    fn attacks(parts: &AttackParts<'_>, groups: &[Box<[ActionId]>]) -> u64 {
        let mut attacks = 0;
        for (slot, held) in (0..=u8::MAX).zip(parts.slots.iter()) {
            let Some(action) = held.action else {
                continue;
            };
            let Some(phase) = parts.slot(slot).phase() else {
                continue;
            };
            for (group, weapons) in (0..=u8::MAX).zip(groups) {
                if weapons.contains(&action)
                    && let Some(bit) = UnitFacts::attack_bit(group, phase)
                {
                    attacks |= bit;
                }
            }
        }
        attacks
    }

    /// Moves the clip of each draw of each drawing by the frame's time, but a draw a mark of its
    /// unit stills (02-engine-core.md, A tag marks its unit), its drawing's walk setting
    /// the rate of a clip of a stride, and poses its models by it: each model's player plays the
    /// clip's graph, held at the clip's time, and each pivot's own meshes the clip hides at its
    /// frame are hidden, but those its look hides. A state that rises sinks its models by its rise
    /// times the share of its unit's site not yet built, or of its sale run, as Zero Hour's
    /// `ADJUST_HEIGHT_BY_CONSTRUCTION_PERCENT` does, and any other draws them at their place
    /// (04-capabilities/production.md, A building rises with its site;
    /// 04-capabilities/production.md, A building may be sold); a model that stands at its host's
    /// bone sinks with its host.
    ///
    /// A drawing at rest is passed by before any other part of it is read: one whose unit holds
    /// no site and no sale, and each of whose clips is held, its models' players stopped the frame
    /// after its last pose was applied. It plays again as a draw of it shows anew, as a model of
    /// it is dressed, or as its unit takes a site or a sale.
    fn play(
        (time, clocks, looks, tick, marks): PlayReads<'_>,
        (mut loaded, scenes, mut clips, (timings, animations), mut graphs, assets): ShowAssets<'_>,
        (units, sales): (UnitParts<'_, '_>, Query<'_, '_, &Sold, Allow<Unpredicted>>),
        (replacing, at_bones, mut roots, (dressed_anew, risen)): (
            Query<'_, '_, &'static Replaces>,
            Query<'_, '_, &'static AtBone>,
            Query<'_, '_, PlayedRoot<'static>>,
            Woken<'_, '_>,
        ),
        (mut dressed, mut players, mut visibilities, mut transforms): ModelParts<'_, '_>,
        mut hidden: Local<'_, Vec<Entity>>,
        mut commands: Commands<'_, '_>,
    ) {
        for model in &dressed_anew {
            if let Ok((.., mut states)) = roots.get_mut(model.parent()) {
                states.draws.iter_mut().for_each(DrawShow::wake);
            }
        }
        for drawing in &risen {
            if let Ok((.., mut states)) = roots.get_mut(drawing.root()) {
                states.rising = true;
            }
        }
        let seconds = time.delta_secs();
        let clock = clocks.get();
        for (root, &DrawingOf(unit), glide, mut states) in &mut roots {
            if !states.plays() {
                continue;
            }
            let Ok((_, tags, _, site, _, _, worn, _)) = units.get(unit) else {
                continue;
            };
            let stilled = marks.as_ref().is_some_and(|marks| marks.stills(tags.tags));
            let sale = sales.get(unit);
            let unbuilt = match (site, sale) {
                (Some((site, progress)), _) => (Num::ONE - progress.share(site)).float(),
                (None, Ok(&sold)) => sold_share(sold, tick.start(), clock.fraction),
                (None, Err(_)) => 0.0,
            };
            let Some(draws) = looks.draws(states.unit_type, states.variation) else {
                continue;
            };
            let speed = glide.speed(clock);
            let held = states.held.unwrap_or(ConditionBits::NONE);
            let LookStates {
                dice,
                draws: shows,
                lacks,
                stock,
                rising,
                ..
            } = &mut *states;
            *rising = site.is_some() || sale.is_ok();
            let mut cx = ShowCx {
                root,
                paint: Paint::of(worn.wearer(), tags.tags),
                held,
                lacks,
                stock: *stock,
                dice,
                spawn: ModelSpawn {
                    scenes: &scenes,
                    loaded: &mut loaded,
                    assets: &assets,
                },
                clips: &mut clips,
                timings: &timings,
                animations: &animations,
                graphs: &mut graphs,
                replacing: &replacing,
                at_bones: &at_bones,
                commands: &mut commands,
            };
            for (draw, show) in draws.draws().iter().zip(shows.iter_mut()) {
                let run = show.moves().then(|| {
                    let seconds = if draw.stands(stilled) { 0.0 } else { seconds };
                    show.advance(draw, ClipStep { seconds, speed }, &mut cx)
                });
                let sunk = -show.rise(draw).map_or(0.0, |rise| rise * unbuilt);
                for &model in show.models() {
                    if cx.at_bones.get(model).is_ok_and(AtBone::stands) {
                        continue;
                    }
                    if let Ok(mut transform) = transforms.get_mut(model)
                        && transform.translation.y != sunk
                    {
                        transform.translation.y = sunk;
                    }
                }
                let pose = match run {
                    // Held since an earlier frame, its drawing played for another of its draws.
                    None => continue,
                    Some(ClipRun::Held) => None,
                    Some(ClipRun::Moving | ClipRun::Settling) => match show.pose(&timings) {
                        Some(pose) => Some(pose),
                        None => continue,
                    },
                };
                for &model in show.models() {
                    let Ok((dressed, mut clip_hidden)) = dressed.get_mut(model) else {
                        continue;
                    };
                    let Some(pivots) = &dressed.pivots else {
                        continue;
                    };
                    let player = players.get_mut(pivots.player);
                    let Some(pose) = pose else {
                        if let Ok((mut playing, _)) = player {
                            playing.stop_all();
                        }
                        continue;
                    };
                    if let Ok((mut playing, graph)) = player {
                        if graph.is_none_or(|graph| graph.0 != pose.clip.graph) {
                            let graph = AnimationGraphHandle(pose.clip.graph.clone());
                            cx.commands.entity(pivots.player).insert(graph);
                            playing.stop_all();
                        }
                        let node = pose.clip.node;
                        if !playing.is_playing_animation(node) {
                            playing.play(node).pause();
                        }
                        if let Some(active) = playing.animation_mut(node) {
                            active.seek_to(pose.seconds);
                        }
                    }
                    let mut hiding = ClipHiding {
                        scratch: &mut hidden,
                        visibilities: &mut visibilities,
                    };
                    hiding.hide(dressed, &mut clip_hidden, pose);
                }
            }
        }
    }
}

/// What hides the meshes a clip hides: a scratch list of them, and their visibilities.
#[derive(Debug)]
struct ClipHiding<'a, 'w, 's> {
    scratch: &'a mut Vec<Entity>,
    visibilities: &'a mut Query<'w, 's, &'static mut Visibility>,
}

impl ClipHiding<'_, '_, '_> {
    /// Hides the mesh nodes of `dressed`'s pivots that the clip of `pose` hides at its frame, but
    /// those its look hides, and shows again those it hid that it no longer hides, the clip's
    /// pivots resolved by their names into `hidden` as the model first plays it; none for a model
    /// of no pivots (02-engine-core.md, A visibility channel hides its pivot's own meshes).
    fn hide(&mut self, dressed: &Dressed, hidden: &mut ClipHidden, pose: ClipPose<'_>) {
        let Some(pivots) = &dressed.pivots else {
            return;
        };
        let timing = pose.clip.timing.id();
        if hidden.timing != Some(timing) {
            hidden.timing = Some(timing);
            hidden.pivots.clear();
            for (at, clip) in pose.timing.hidden.iter().enumerate() {
                let own = pivots.meshes.iter().enumerate();
                let named = own.filter(|(_, own)| own.pivot == clip.pivot);
                hidden
                    .pivots
                    .extend(named.map(|(pivot, _)| ClipPivot { hidden: at, pivot }));
            }
        }
        self.scratch.clear();
        for &ClipPivot { hidden: at, pivot } in &hidden.pivots {
            if pose.timing.hidden[at].hides(pose.frame) {
                let meshes = pivots.meshes[pivot].meshes.iter();
                self.scratch
                    .extend(meshes.filter(|mesh| !dressed.hidden.contains(mesh)));
            }
        }
        if *self.scratch == hidden.meshes {
            return;
        }
        for &node in &hidden.meshes {
            if !self.scratch.contains(&node)
                && let Ok(mut visibility) = self.visibilities.get_mut(node)
            {
                visibility.set_if_neq(Visibility::Inherited);
            }
        }
        for &node in &*self.scratch {
            if let Ok(mut visibility) = self.visibilities.get_mut(node) {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
        hidden.meshes.clone_from(self.scratch);
    }
}

/// The share of `sold`'s sale run at `fraction` of the way through the tick `now`, from 0 as it
/// starts to 1 as it ends; 1 for a sale of no time.
#[expect(
    clippy::cast_precision_loss,
    reason = "a sale's ticks are far below 2²⁴, exact in f32"
)]
fn sold_share(sold: Sold, now: Tick, fraction: f32) -> f32 {
    let total = sold.until().since(sold.since()).map_or(0, Ticks::get);
    if total == 0 {
        return 1.0;
    }
    let run = now.since(sold.since()).map_or(0, Ticks::get) as f32 + fraction;
    (run / total as f32).clamp(0.0, 1.0)
}

#[cfg(feature = "internals")]
pub(crate) mod bench;

#[cfg(test)]
mod tests;
