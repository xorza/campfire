use std::any::TypeId;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU64;
use std::panic::{self, AssertUnwindSafe};

use bevy_ecs::resource::Resource;
use campfire_actions::SlotKind;
use campfire_combat::CombatBook;
use campfire_common::SegmentSeed;
use campfire_declarations::internals::BookLoad;
use campfire_declarations::{Book, ById, Role};
use campfire_math::Num;
use campfire_mode::{CaptionId, ChoiceId, MarkerTag, ModeMusicId, ModeSoundId, TallyId, TimerId};
use campfire_names::Filter;
use campfire_orders::{Ai, StanceId};
use campfire_script::{BudgetSetup, ScriptHost, ScriptLimits};
use campfire_sim::{Capability, SimWorld};
use campfire_stats::{ModifierBook, ParamBook, StatBook, StatRule};
use campfire_units::{Layer, PoolId, StatId, Surface};
use campfire_values::{
    ActionId, DamageKind, DeathKind, ModifierId, NameKind, Named, Param, PathId, PerkId, RegionId,
    ResourceId, Stat, Tag, Team, TrackId, UnitType,
};

use crate::books::Books;
use crate::books::load_names::LoadNames;
use crate::release::Release;
use crate::release::r#match::Match;
use crate::release::match_kind::MatchKind;
use crate::release::match_setup::MatchSetup;

/// A book no module declares.
#[derive(Resource, Debug, Default)]
#[component(immutable)]
struct StrayBook;

impl Book for StrayBook {
    const SCRIPTS_ONLY: bool = false;
}

/// The message of the panic `run` raises.
fn panic_of(run: impl FnOnce()) -> String {
    let caught = panic::catch_unwind(AssertUnwindSafe(run)).unwrap_err();
    caught.downcast_ref::<String>().cloned().unwrap()
}

/// The books of a mode of stats alone, of no data.
fn stats_books() -> Books {
    let set = Release::capability_set(&[Capability::Stats]).unwrap();
    Release::empty_books(Match::TEST_RATE, set)
}

/// A match of the rules of stats alone, of `books`.
fn stats_match(books: Books) -> Match {
    let setup = MatchSetup::new(SegmentSeed::ZERO, Match::TEST_RATE, Role::Rules);
    Match::new(setup, books, MatchKind::Rules)
}

#[test]
fn a_book_goes_in_only_for_its_owner_and_the_scripts_it_needs() {
    // A book only scripts read, as an AI's, is held where scripts run; any other in every role,
    // of a module the match installs.
    let scripts = Role::Server(BudgetSetup {
        limits: ScriptLimits::ROOMY,
        players: 1,
    });
    let (unscripted, client) = (Role::Rules, Role::Client);
    assert!(ById::<UnitType, Ai>::is_held(&scripts) && !ById::<UnitType, Ai>::is_held(&unscripted));
    assert!(!ById::<UnitType, Ai>::is_held(&client));
    assert!(ModifierBook::is_held(&client) && ParamBook::is_held(&client));
    // The build puts each book the match holds, its builder's, before its module installs: a
    // match of stats holds the stat book built, and no combat book.
    let mut books = stats_books();
    let rules = BTreeMap::from([(Stat::named("armor").unwrap(), StatRule::default())]);
    books.built.take::<StatBook>().unwrap();
    books.built.add(StatBook::new(&rules, Num::ONE));
    let mut game = stats_match(books);
    assert_eq!(game.resource::<StatBook>().len(), 1);
    assert!(!game.contains_resource::<CombatBook>());
    // A book its installed module did not declare, a book declared and not built, one built and
    // not declared, and one loaded after the install are each a logic error.
    let said = panic_of(|| CombatBook::default().load_into(&mut game));
    assert!(said.ends_with("is declared by its module"), "{said}");
    // A book its module declared loads only before the match's systems install, as their install
    // reads it: into a test's match whose first tick has not come, not into one built.
    let said = panic_of(|| StatBook::new(&rules, Num::ONE).load_into(&mut game));
    assert!(
        said.ends_with("StatBook loads before its match's systems install"),
        "{said}"
    );
    let mut open = Match::builder(&[Capability::Stats])
        .role(Role::Rules)
        .build();
    StatBook::new(&rules, Num::ONE).load_into(&mut open);
    open.step();
    assert_eq!(open.resource::<StatBook>().len(), 1);
    let mut missing = stats_books();
    missing.built.take::<ModifierBook>().unwrap();
    let said = panic_of(|| drop(stats_match(missing)));
    assert!(
        said.ends_with("ModifierBook is declared and built"),
        "{said}"
    );
    let mut stray = stats_books();
    stray.built.add(StrayBook);
    let said = panic_of(|| drop(stats_match(stray)));
    assert!(said.starts_with("each built book is declared"), "{said}");
    assert!(said.contains("StrayBook"), "{said}");
}

#[test]
fn the_load_knows_how_to_check_each_kind_a_script_names() {
    // Each kind an argument of the bound API names, a member gives or a hook's param holds has a
    // table, a module's check or a package of its own, in a match of every capability; and the
    // load leaves to the package check only the package's own kinds and the filters, whose text
    // it reads, as the package check's arms read them.
    let api = Release::bind_script_api(&mut ScriptHost::new(NonZeroU64::MIN));
    let members = api.members().iter();
    let args = members.flat_map(|member| member.decl.args.names.into_iter().flatten());
    let outputs = api.members().iter();
    let outputs = outputs.filter_map(|member| Some(member.output?.names?.kind));
    let params = api.hooks().iter().flat_map(|held| held.hook.param_kinds);
    let params = params.flatten().map(|names| names.kind);
    let kinds: BTreeSet<NameKind> = args.chain(outputs).chain(params).collect();
    Release::with_empty_input(Match::TEST_RATE, Release::capabilities(), |input| {
        Release::with_cx(input, |mut cx| {
            let names = LoadNames::of(&mut cx).unwrap();
            let unknown: Vec<NameKind> = kinds
                .iter()
                .copied()
                .filter(|&kind| !names.knows(kind))
                .collect();
            assert_eq!(unknown, []);
            let apart: BTreeSet<NameKind> = kinds
                .iter()
                .copied()
                .filter(|&kind| names.has(kind, "none").is_none())
                .collect();
            let read_apart = [ModifierId::NAMES, ActionId::NAMES, Filter::NAMES];
            assert_eq!(apart, BTreeSet::from(read_apart));
            // A param, which `ctx.params` names, no argument, is a package's own too.
            assert_eq!(names.has(Param::NAMES, "none"), None);
        });
    });
}

#[test]
fn the_built_names_hold_a_table_of_each_kind_a_module_declares() {
    // Of the 25 kinds the release's modules declare, each has a table in the names a match of
    // stats alone builds, a module it does not run an empty one, as `combat`'s damage kinds.
    let books = stats_books();
    let tables = books.names.tables();
    let held: BTreeSet<TypeId> = tables.texts().map(|table| table.id_type).collect();
    let declared = BTreeSet::from([
        TypeId::of::<ActionId>(),
        TypeId::of::<SlotKind>(),
        TypeId::of::<ResourceId>(),
        TypeId::of::<Tag>(),
        TypeId::of::<UnitType>(),
        TypeId::of::<ChoiceId>(),
        TypeId::of::<MarkerTag>(),
        TypeId::of::<Team>(),
        TypeId::of::<TimerId>(),
        TypeId::of::<ModeSoundId>(),
        TypeId::of::<ModeMusicId>(),
        TypeId::of::<CaptionId>(),
        TypeId::of::<TallyId>(),
        TypeId::of::<DamageKind>(),
        TypeId::of::<DeathKind>(),
        TypeId::of::<Layer>(),
        TypeId::of::<Surface>(),
        TypeId::of::<PathId>(),
        TypeId::of::<PerkId>(),
        TypeId::of::<TrackId>(),
        TypeId::of::<ModifierId>(),
        TypeId::of::<PoolId>(),
        TypeId::of::<StatId>(),
        TypeId::of::<RegionId>(),
        TypeId::of::<StanceId>(),
    ]);
    assert_eq!(declared.len(), 25);
    assert_eq!(held, declared);
    assert_eq!(books.names.count::<DamageKind>(), 0);
}
