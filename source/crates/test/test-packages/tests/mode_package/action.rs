//! Each flaw a package can have fails the load of the MOBA packages with its own problem.
use campfire_actions::{ActionField, ActionProblem, PipelineField, SlotError};
use campfire_combat::{CombatDataError, DeathError, DetonateError};
use campfire_common::DeclaredName;
use campfire_mode::{ModeDataError, ModeError};
use campfire_names::Filter;
use campfire_navigation::{MapProblem, NavigationDataError};
use campfire_package::{LoadProblem, Place, ScriptProblem};
use campfire_projectiles::{DecoysError, ProjectileError};
use campfire_test_packages::Edit;
use campfire_units::{StatId, TypesError};
use campfire_values::{ActionId, DamageKind, DeathKind, ModifierId, Named, Param, Tag, UnitType};
use campfire_vision::VisionDataError;

use crate::flaws::{Flaw, fails_each};
use crate::moba::{edited, load};
use crate::module_rules::{entry, rule, rule_at, unit_type};

use crate::moba;
/// A flaw, the package it is in, and the problem it fails the load with.
use crate::mode_package::{
    CHAIN_FIRE, CREEP_AI, HUSK, HUSK_MANIFEST, LASH_OUT, MANIFEST, MAP, MODE, MODE_DATA,
    MODE_SCRIPT, RIME, SPELLS, UNITS, read_fails, stat_loop,
};

/// A death action that aims at nothing.
const DROP: &str = "\n[actions.drop]\nkind = \"death\"\ntargeting = \"none\"\n";

/// `DROP` run by a death of the kind `burned`, which the mode does not name.
const DROP_BURNED: &str =
    "\n[actions.drop]\nkind = \"death\"\ntargeting = \"none\"\ndeaths = [\"burned\"]\n";

/// `DROP` detonating `fizzle`, which names no action, about its unit.
const DROP_FIZZLE: &str = "\n[actions.drop]\nkind = \"death\"\ntargeting = \"none\"\n\
                           on_resolve = [{ detonate = { weapon = \"fizzle\" }, to = \"source\" }]\n";

/// `DROP` detonating the tower's attack about its unit.
const DROP_TOWER: &str = "\n[actions.drop]\nkind = \"death\"\ntargeting = \"none\"\n\
                          on_resolve = [{ detonate = { weapon = \"tower_attack\" }, to = \"source\" }]\n";

/// Flaws of a weapon, a place on the map, an AI, the visibility, the names the release plans,
/// a cooldown cut, a hold, a stat change and the loops of stats.
pub(super) static ACTION_FLAWS: &[Flaw] = &[
    // A weapon has a rate, a damage and a damage kind the mode declares, aims at a unit within
    // meters, and has no field only a cast runs; no other kind has a weapon's fields.
    Flaw::of(
        MODE_DATA,
        Edit::Replace(
            "damage_kind = \"physical\"\ndelivery = { projectile = \"tower_bolt\" }",
            "damage_kind = \"fire\"\ndelivery = { projectile = \"tower_bolt\" }",
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: DamageKind::NAMES, at: Place::Entry { table: "actions", name: action }, name: kind } if action == "tower_attack" && kind == "fire"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Replace("rate = \"attack_speed\"\n", "rate = \"attack_sped\"\n"),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: StatId::NAMES, at: Place::Entry { table: "actions", name: action }, name } if action == "melee_creep_attack" && name == "attack_sped"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Replace("rate = \"attack_speed\"\n", ""),
        MODE,
        |problem| read_fails(problem, "data/mode.toml", "a weapon's rate is a stat"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.tower_attack.range", r#""global""#),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "tower_attack"),
                &ActionProblem::Global,
            )
        },
    ),
    // A minimum range lies within the range of meters, and is meters at least 0.
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.tower_attack.min_range", r#""999""#),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "tower_attack"),
                &ActionProblem::MinRange,
            )
        },
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.tower_attack.min_range", r#""-1""#),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "tower_attack"),
                &ActionProblem::Field(ActionField::MinRange),
            )
        },
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Replace(
            "[actions.tower_attack]\nkind = \"attack\"\ntargeting = \"enemies\"",
            "[actions.tower_attack]\nkind = \"attack\"\ntargeting = \"point\"",
        ),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "tower_attack"),
                &CombatDataError::AttackAims,
            )
        },
    ),
    // A type's death actions are actions of its package of the kind `death`, which aim at the
    // killer or at nothing, and which no slot and no loadout names (04-capabilities/combat.md, A
    // death action tests its unit and its killer).
    Flaw::of(
        UNITS,
        Edit::Set("units.melee_creep.combat", r#"{ deaths = ["drop"] }"#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: ActionId::NAMES, at: Place::UnitType(unit), name } if unit == "melee_creep" && name == "drop"),
    ),
    Flaw::of(
        UNITS,
        Edit::Set(
            "units.melee_creep.combat",
            r#"{ deaths = ["tower_attack"] }"#,
        ),
        MODE,
        |problem| {
            let name = DeclaredName::new("tower_attack").unwrap();
            rule_at(
                problem,
                &unit_type("melee_creep"),
                &DeathError::NotDeath(name),
            )
        },
    ),
    Flaw {
        file: MODE_DATA,
        edit: Edit::Append(DROP),
        also: &[(
            UNITS,
            Edit::Set(
                "units.melee_creep.slots",
                r#"{ weapon = ["melee_creep_attack", "drop"] }"#,
            ),
        )],
        package: MODE,
        refused: |problem| {
            let name = DeclaredName::new("drop").unwrap();
            rule_at(
                problem,
                &unit_type("melee_creep"),
                &SlotError::Unslotted(name),
            )
        },
    },
    Flaw::of(
        MODE_DATA,
        Edit::Append("\n[actions.drop]\nkind = \"death\"\ntargeting = \"point\"\n"),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "drop"),
                &ActionProblem::UnslottedAims,
            )
        },
    ),
    // A weapon's and a death action's death kinds are the mode's, and a detonation's weapon an
    // attack of its package of a splash and no projectile (04-capabilities/combat.md, A death
    // has a kind; 04-capabilities/combat.md, A death action may test the kind;
    // 04-capabilities/combat.md, A detonation is an effect).
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.tower_attack.death_kind", r#""burned""#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: DeathKind::NAMES, at: Place::Entry { table: "actions", name: action }, name: kind } if action == "tower_attack" && kind == "burned"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Append(DROP_BURNED),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: DeathKind::NAMES, at: Place::Entry { table: "actions", name: action }, name: kind } if action == "drop" && kind == "burned"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Append(DROP_FIZZLE),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: ActionId::NAMES, at: Place::Entry { table: "actions", name: action }, name: weapon } if action == "drop" && weapon == "fizzle"),
    ),
    Flaw::of(MODE_DATA, Edit::Append(DROP_TOWER), MODE, |problem| {
        let name = DeclaredName::new("tower_attack").unwrap();
        rule_at(
            problem,
            &entry("actions", "drop"),
            &DetonateError::NoSplash(name),
        )
    }),
    Flaw {
        file: MODE_DATA,
        edit: Edit::Append(DROP_TOWER),
        also: &[(
            MODE_DATA,
            Edit::Set(
                "actions.tower_attack.splash",
                r#"{ radius = "1.0", affects = "enemies" }"#,
            ),
        )],
        package: MODE,
        refused: |problem| {
            let name = DeclaredName::new("tower_attack").unwrap();
            rule_at(
                problem,
                &entry("actions", "drop"),
                &DetonateError::Projectile(name),
            )
        },
    },
    Flaw::of(SPELLS, Edit::Append(DROP), "player-spells", |problem| {
        rule_at(
            problem,
            &entry("actions", "drop"),
            &ActionProblem::LoadoutHolds,
        )
    }),
    // A rate bonus speeds a period of the weapon's own, and a streak's stages are some, their
    // shots strictly growing, each a modifier of its package
    // (04-capabilities/combat.md, A weapon's own period may speed up by a stat;
    // 04-capabilities/combat.md, A shot streak gives a stage's modifier).
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.tower_attack.rate_bonus", r#""attack_speed""#),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "tower_attack"),
                &CombatDataError::RateBonus,
            )
        },
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set(
            "actions.tower_attack.streak",
            "{ coast_ms = 1000, stages = [] }",
        ),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "tower_attack"),
                &CombatDataError::Stages,
            )
        },
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set(
            "actions.tower_attack.streak",
            r#"{ coast_ms = 1000, stages = [{ shots = 2, modifier = "warden_blessing" }, { shots = 2, modifier = "warden_blessing" }] }"#,
        ),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "tower_attack"),
                &CombatDataError::Stages,
            )
        },
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set(
            "actions.tower_attack.streak",
            r#"{ coast_ms = 1000, stages = [{ shots = 2, modifier = "spun_up" }] }"#,
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: ModifierId::NAMES, name, .. } if name == "spun_up"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set(
            "actions.tower_attack.streak",
            r#"{ coast_ms = 1000, stages = [{ shots = 2, modifier = "warden_blessing" }], fall = { modifier = "spun_down", ms = 1000 } }"#,
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: ModifierId::NAMES, name, .. } if name == "spun_down"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Replace(
            "[actions.wolf_attack]\n",
            "[actions.wolf_attack]\ncooldown_ms = 1000\n",
        ),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "wolf_attack"),
                &ActionProblem::KindField(PipelineField::CooldownMs),
            )
        },
    ),
    Flaw::of(
        HUSK,
        Edit::Replace(
            "[actions.dread]\n",
            "[actions.dread]\nrate = \"attack_speed\"\n",
        ),
        "hero-husk",
        |problem| read_fails(problem, "data/avatar.toml", "unknown field `rate`"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Replace(
            "damage_kinds = [\"physical\", \"magic\", \"true\"]",
            "damage_kinds = []",
        ),
        MODE,
        |problem| rule(problem, &CombatDataError::NoDamageKinds),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Replace(
            r#"heal_scale = "healing_received_pct""#,
            r#"heal_scale = "heal_taken""#,
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: StatId::NAMES, at: Place::Section("combat"), name } if name == "heal_taken"),
    ),
    Flaw::of(MAP, Edit::Remove("grid"), MODE, |problem| {
        rule(problem, &VisionDataError::NoGrid)
    }),
    Flaw::of(MAP, Edit::Remove("navigation"), MODE, |problem| {
        rule(problem, &NavigationDataError::NoPathingGrid)
    }),
    Flaw::of(MAP, Edit::Set("grid.cell", r#""0""#), MODE, |problem| {
        rule(problem, &VisionDataError::Grid)
    }),
    Flaw::of(
        MAP,
        Edit::Set("bounds", "{ min = [1, 0], max = [0, 1] }"),
        MODE,
        |problem| {
            read_fails(
                problem,
                "map/two_lanes/map.toml",
                "bounds need min below max",
            )
        },
    ),
    Flaw::of(
        MAP,
        Edit::Set("units.0.position", "[0, -69]"),
        MODE,
        |problem| rule(problem, &ModeError::OutOfBounds),
    ),
    // A meter from the west lane's waypoint 1, at (−36, −36), less than the tower's body and the
    // widest walker's together.
    Flaw::of(
        MAP,
        Edit::Set("units.2.position", "[-36, -37]"),
        MODE,
        |problem| {
            let path = DeclaredName::new("west").unwrap();
            rule(problem, &MapProblem::WaypointBlocked { path, waypoint: 1 })
        },
    ),
    // A meter from the north spawn, at (0, −60).
    Flaw::of(
        MAP,
        Edit::Set("units.2.position", "[0, -59]"),
        MODE,
        |problem| {
            let marker = DeclaredName::new("north_spawn").unwrap();
            rule(problem, &MapProblem::MarkerBlocked { marker })
        },
    ),
    Flaw::of(
        UNITS,
        Edit::Set("units.melee_creep.vision.sight_range", r#""-1.0""#),
        MODE,
        |problem| {
            read_fails(
                problem,
                "data/units.toml",
                "a sight range is a number that is not negative",
            )
        },
    ),
    // A detector detects one tag of the match's alone (04-capabilities/vision.md, A detector may
    // detect mines alone).
    Flaw::of(
        UNITS,
        Edit::Set("units.melee_creep.vision.detects", r#""mines""#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: Tag::NAMES, name, .. } if name == "mines"),
    ),
    // A passive is one table that names its modifier, so its hold only while ready does not
    // stand without one, and the two keys it was are no keys of an action
    // (04-capabilities/actions.md, An action's passive is one table).
    Flaw::of(
        HUSK,
        Edit::Set("actions.lash_out.passive", "{ while_ready = true }"),
        "hero-husk",
        |problem| read_fails(problem, "data/avatar.toml", "missing field `modifier`"),
    ),
    Flaw::of(
        HUSK,
        Edit::Set("actions.dread.passive_while_ready", "true"),
        "hero-husk",
        |problem| {
            read_fails(
                problem,
                "data/avatar.toml",
                "unknown field `passive_while_ready`",
            )
        },
    ),
    Flaw::of(
        HUSK,
        Edit::Set("actions.lash_out.cost.mana", "-35"),
        "hero-husk",
        |problem| rule(problem, &ActionProblem::Field(ActionField::Cost)),
    ),
    // A toggle's share of its pool, and the share below which its pool turns it off, are none
    // below 0.
    Flaw::of(
        HUSK,
        Edit::Set(
            "actions.dread.toggle.cost_per_second.mana",
            r#"{ share = "-0.1" }"#,
        ),
        "hero-husk",
        |problem| rule(problem, &ActionProblem::Field(ActionField::Toggle)),
    ),
    Flaw::of(
        HUSK,
        Edit::Set(
            "actions.dread.toggle.cost_per_second.mana",
            r#"{ share = "0.1", off_below = "-1" }"#,
        ),
        "hero-husk",
        |problem| rule(problem, &ActionProblem::Field(ActionField::Toggle)),
    ),
    Flaw {
        file: UNITS,
        edit: Edit::Replace("[units.melee_creep]", "[units.husk]\n\n[units.melee_creep]"),
        also: &[
            (MANIFEST, Edit::Replace("hero-husk = {", "husk = {")),
            (
                HUSK_MANIFEST,
                Edit::Replace(r#"name = "hero-husk""#, r#"name = "husk""#),
            ),
        ],
        package: MODE,
        refused: |problem| {
            rule_at(
                problem,
                &Place::UnitTypes,
                &TypesError::Repeated("husk".to_owned()),
            )
        },
    },
    Flaw::of(
        LASH_OUT,
        Edit::Replace("ctx.find(", "ctx.finds("),
        "hero-husk",
        |problem| matches!(problem, LoadProblem::Script { problem: ScriptProblem::UnknownCtx(name), .. } if name == "finds"),
    ),
    // A call with `ctx` first is a call of `ctx`, as Rhai calls it, and a string literal index a
    // name of data, as a property is.
    Flaw::of(
        LASH_OUT,
        Edit::Replace("ctx.find(", "finds(ctx, "),
        "hero-husk",
        |problem| matches!(problem, LoadProblem::Script { problem: ScriptProblem::UnknownCtx(name), .. } if name == "finds"),
    ),
    Flaw::of(
        LASH_OUT,
        Edit::Replace("ctx.params.radius", r#"ctx.params["radiuss"]"#),
        "hero-husk",
        |problem| matches!(problem, LoadProblem::Unknown { of: Param::NAMES, name, .. } if name == "radiuss"),
    ),
    // An AI's order in the mode's script.
    Flaw::of(
        "moba/modes/3v3/scripts/mode.rhai",
        Edit::Replace(
            "fn on_match_start(ctx) {",
            "fn on_match_start(ctx) {\n    ctx.order_reset();",
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Script { problem: ScriptProblem::UnknownCtx(name), .. } if name == "order_reset"),
    ),
    // Taking a bot's slot is a late join.
    Flaw::of(
        MODE_DATA,
        Edit::Replace("late_join = true", "late_join = false"),
        MODE,
        |problem| rule(problem, &ModeDataError::BotTakeoverWithoutLateJoin),
    ),
    // An option whose default is none of its values; one of a param's name, which `ctx.params`
    // would read as one.
    Flaw::of(
        MODE_DATA,
        Edit::Set("options.income_gold", "{ values = [8, 16], default = 4 }"),
        MODE,
        |problem| {
            read_fails(
                problem,
                "data/mode.toml",
                "an option's default is one of its values",
            )
        },
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("options.income_gold", "{ values = [8, 16], default = 8 }"),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("options", "income_gold"),
                &ModeDataError::OptionParam,
            )
        },
    ),
    // `[visibility]`: a name no setting has; a recipient life's audience holds whatever the
    // mode says.
    Flaw::of(
        MODE_DATA,
        Edit::Set("visibility.fog", r#""all""#),
        MODE,
        |problem| read_fails(problem, "data/mode.toml", r#""fog" is no setting"#),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("visibility.life", r#"["allies"]"#),
        MODE,
        |problem| {
            read_fails(
                problem,
                "data/mode.toml",
                "no mode adds allies to the audience of life, or takes them from it",
            )
        },
    ),
    // The match has no owner or team for a mode field to audience to.
    Flaw::of(
        MODE_DATA,
        Edit::Replace(
            "first_blood = { type = \"bool\", default = false, audience = \"all\" }",
            "first_blood = { type = \"bool\", default = false, audience = \"team\" }",
        ),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("state", "first_blood"),
                &ModeDataError::StateAudience,
            )
        },
    ),
    // Names the script API plans: a `ctx` method and field, a handle's field, a hook and data
    // fields.
    Flaw::of(
        MODE_SCRIPT,
        Edit::Replace(
            "fn on_match_start(ctx) {",
            "fn on_match_start(ctx) {\n    ctx.generate(\"north\");",
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Script { problem: ScriptProblem::Planned(name), .. } if name == "generate"),
    ),
    Flaw::of(
        MODE_SCRIPT,
        Edit::Replace(
            "fn on_match_start(ctx) {",
            "fn on_match_start(ctx) {\n    let carried = ctx.carry;",
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Script { problem: ScriptProblem::Planned(name), .. } if name == "carry"),
    ),
    Flaw::of(
        CHAIN_FIRE,
        Edit::Replace(
            "if hit.delivery.state",
            "if hit.part == () && hit.delivery.state",
        ),
        "hero-cinder",
        |problem| matches!(problem, LoadProblem::Script { problem: ScriptProblem::Planned(name), .. } if name == "part"),
    ),
    Flaw::of(
        MODE_SCRIPT,
        Edit::Replace(
            "fn on_match_start(ctx) {",
            "fn on_generate(ctx, region) {}\n\nfn on_match_start(ctx) {",
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Script { problem: ScriptProblem::Planned(name), .. } if name == "on_generate"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Replace(
            "resources = [\"gold\"]",
            "resources = [\"gold\"]\nstate_version = 1",
        ),
        MODE,
        |problem| {
            matches!(
                problem,
                LoadProblem::Planned {
                    field: "state_version",
                    at: Place::Mode
                }
            )
        },
    ),
    Flaw::of(
        UNITS,
        Edit::Replace(
            "speed = \"12\", homing = true",
            "speed = \"12\", homing = true, gravity = \"9.8\"",
        ),
        MODE,
        |problem| rule_at(problem, &unit_type("tower_bolt"), &ProjectileError::Gravity),
    ),
    // A type's decoys are of a type of its package that delivers nothing, drawn at a chance of 0
    // to 1, living and thrown a time above none (04-capabilities/actions.md, A type may throw
    // decoys).
    Flaw::of(
        UNITS,
        Edit::Append(
            "\n[units.melee_creep.decoys]\nunit = \"flare\"\nlife_ms = 400\nvolley = 2\nvolleys = 2\nevery_ms = 300\nchance = \"0.5\"\ndelay_ms = 100\nfools = \"all\"\n",
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: UnitType::NAMES, at: Place::UnitType(at), name } if at == "melee_creep" && name == "flare"),
    ),
    Flaw::of(
        UNITS,
        Edit::Append(
            "\n[units.melee_creep.decoys]\nunit = \"tower_bolt\"\nlife_ms = 400\nvolley = 2\nvolleys = 2\nevery_ms = 300\nchance = \"0.5\"\ndelay_ms = 100\nfools = \"all\"\n",
        ),
        MODE,
        |problem| rule_at(problem, &unit_type("melee_creep"), &DecoysError::Delivered),
    ),
    Flaw::of(
        UNITS,
        Edit::Append(
            "\n[units.melee_creep.decoys]\nunit = \"sight_ward\"\nlife_ms = 400\nvolley = 2\nvolleys = 2\nevery_ms = 300\nchance = \"1.5\"\ndelay_ms = 100\nfools = \"all\"\n",
        ),
        MODE,
        |problem| rule_at(problem, &unit_type("melee_creep"), &DecoysError::Chance),
    ),
    Flaw::of(
        UNITS,
        Edit::Append(
            "\n[units.melee_creep.decoys]\nunit = \"sight_ward\"\nlife_ms = 0\nvolley = 2\nvolleys = 2\nevery_ms = 300\nchance = \"0.5\"\ndelay_ms = 100\nfools = \"all\"\n",
        ),
        MODE,
        |problem| rule_at(problem, &unit_type("melee_creep"), &DecoysError::Life),
    ),
    Flaw::of(
        UNITS,
        Edit::Append(
            "\n[units.melee_creep.decoys]\nunit = \"sight_ward\"\nlife_ms = 400\nvolley = 2\nvolleys = 2\nevery_ms = 0\nchance = \"0.5\"\ndelay_ms = 100\nfools = \"all\"\n",
        ),
        MODE,
        |problem| rule_at(problem, &unit_type("melee_creep"), &DecoysError::Every),
    ),
    Flaw::of(
        LASH_OUT,
        Edit::Replace("ctx.params.radius", "ctx.params.radios"),
        "hero-husk",
        |problem| matches!(problem, LoadProblem::Unknown { of: Param::NAMES, at: Place::Script(path), name } if path.to_string() == "scripts/lash_out.rhai" && name == "radios"),
    ),
    // A cooldown cut names an ability of the script's own package.
    Flaw::of(
        LASH_OUT,
        Edit::Replace(
            r#"ctx.cut_cooldown(m.carrier, "lash_out""#,
            r#"ctx.cut_cooldown(m.carrier, "lash""#,
        ),
        "hero-husk",
        |problem| matches!(problem, LoadProblem::Unknown { of: ActionId::NAMES, at: Place::Script(path), name } if path.to_string() == "scripts/lash_out.rhai" && name == "lash"),
    ),
    Flaw::of(
        "moba/heroes/cinder/scripts/wildfire.rhai",
        Edit::Replace(r#""kindle""#, r#""kindl""#),
        "hero-cinder",
        |problem| matches!(problem, LoadProblem::Unknown { of: ModifierId::NAMES, name: id, .. } if id == "kindl"),
    ),
    Flaw::of(
        "moba/heroes/veil/scripts/dual_path.rhai",
        Edit::Replace(r#"stat("attack_damage")"#, r#"stat("attack_dmg")"#),
        "hero-veil",
        |problem| matches!(problem, LoadProblem::Unknown { of: StatId::NAMES, name, .. } if name == "attack_dmg"),
    ),
    Flaw::of(
        CREEP_AI,
        Edit::Replace("enemies:creep", "enemies:minion"),
        "test-ai",
        |problem| matches!(problem, LoadProblem::Unknown { of: Filter::NAMES, name: filter, .. } if filter == "enemies:minion"),
    ),
    Flaw::of(
        HUSK,
        Edit::Rename("stats.magic_resist", "spirit"),
        "hero-husk",
        |problem| matches!(problem, LoadProblem::Unknown { of: StatId::NAMES, name, .. } if name == "spirit"),
    ),
    Flaw::of(
        HUSK,
        Edit::Rename("modifiers.withered.stats.magic_resist", "spirit"),
        "hero-husk",
        |problem| matches!(problem, LoadProblem::Unknown { of: StatId::NAMES, name, .. } if name == "spirit"),
    ),
    // A hold needs a toggle or a channel to hold its modifier while.
    Flaw::of(
        RIME,
        Edit::Remove("actions.chill_arrows.toggle"),
        "hero-rime",
        |problem| {
            rule_at(
                problem,
                &entry("actions", "chill_arrows"),
                &ActionProblem::HoldAlone,
            )
        },
    ),
    // Only a point aim clamps to the range.
    Flaw::of(
        "moba/spells/data/loadout.toml",
        Edit::Set("actions.blink.targeting", r#""direction""#),
        "player-spells",
        |problem| {
            rule_at(
                problem,
                &entry("actions", "blink"),
                &ActionProblem::ClampAims,
            )
        },
    ),
    // Only a unit aim trips a trap (04-capabilities/actions.md, A booby trap goes off as its
    // building is used).
    Flaw::of(
        "moba/spells/data/loadout.toml",
        Edit::Set("actions.haste.trips", "true"),
        "player-spells",
        |problem| {
            rule_at(
                problem,
                &entry("actions", "haste"),
                &ActionProblem::TripAims,
            )
        },
    ),
    // Only a unit's cooldown starts cooling or waits (04-capabilities/actions.md, An action may
    // start cooling).
    Flaw::of(
        "moba/spells/data/loadout.toml",
        Edit::Replace(
            "cooldown_ms = 210000\n\n[modifiers.haste]",
            "cooldown_ms = 210000\ncooldown_holder = \"player\"\ncooldown_waits = true\n\n\
             [modifiers.haste]",
        ),
        "player-spells",
        |problem| {
            rule_at(
                problem,
                &entry("actions", "haste"),
                &ActionProblem::PlayerCools,
            )
        },
    ),
    // Only a cooldown its player keeps shares another's, of a cooldown its player keeps
    // (04-capabilities/actions.md, A power's producers share one cooldown).
    Flaw::of(
        "moba/spells/data/loadout.toml",
        Edit::Replace(
            "cooldown_ms = 210000\n\n[modifiers.haste]",
            "cooldown_ms = 210000\ncooldown_holder = \"player\"\ncooldown_of = \"blink\"\n\n\
             [modifiers.haste]",
        ),
        "player-spells",
        |problem| {
            rule_at(
                problem,
                &entry("actions", "haste"),
                &ActionProblem::CooldownOf,
            )
        },
    ),
    // A stat change names one operation; a scaling param scales with declared stats alone.
    Flaw::of(
        "moba/spells/data/loadout.toml",
        Edit::Set("modifiers.haste.stats.move_speed.cut", r#""0.1""#),
        "player-spells",
        |problem| {
            read_fails(
                problem,
                "data/loadout.toml",
                "a stat change is a number, or one of",
            )
        },
    ),
    Flaw::of(
        HUSK,
        Edit::Rename(
            "actions.grasping_wraps.params.damage.ability_power",
            "spell_power",
        ),
        "hero-husk",
        |problem| matches!(problem, LoadProblem::Unknown { of: StatId::NAMES, at: Place::Entry { table: "actions", name: _ }, name } if name == "spell_power"),
    ),
    // The mode's `surge` adds attack damage by a param that only the mode's action `surge`,
    // which applies it, declares, and that reads spell vamp; `vamp` adds spell vamp by its own
    // param, which reads attack damage: a loop that only the mode's actions show.
    Flaw::of(
        MODE_DATA,
        Edit::Replace(
            "[actions.melee_creep_attack]",
            "[modifiers.surge]\nstats = { attack_damage = { param = \"surge\" } }\n\n[modifiers.vamp]\nstats = { spell_vamp = { param = \"vamp\" } }\n[modifiers.vamp.params]\nvamp = { base = 0, attack_damage = \"1\" }\n\n[actions.surge]\ntargeting = \"none\"\npassive = { modifier = \"surge\" }\n[actions.surge.params]\nsurge = { base = 0, spell_vamp = \"10\" }\n\n[actions.melee_creep_attack]",
        ),
        MODE,
        |problem| stat_loop(problem, ["attack_damage", "spell_vamp"]),
    ),
    // Dual Path's spell vamp reads attack damage; a modifier whose attack damage reads spell
    // vamp closes a loop.
    Flaw::of(
        "moba/heroes/veil/data/avatar.toml",
        Edit::Replace(
            "[modifiers.dual_path.params]",
            "[modifiers.loop]\nstats = { attack_damage = { param = \"thirst\" } }\n[modifiers.loop.params]\nthirst = { base = 0, spell_vamp = \"10\" }\n\n[modifiers.dual_path.params]",
        ),
        MODE,
        |problem| stat_loop(problem, ["attack_damage", "spell_vamp"]),
    ),
    Flaw::of(
        "moba/heroes/veil/data/avatar.toml",
        Edit::Replace("bonus = { attack_damage =", "bonus = { attack_dmg ="),
        "hero-veil",
        |problem| matches!(problem, LoadProblem::Unknown { of: StatId::NAMES, at: Place::Entry { table: "modifiers", name: id }, name } if id == "dual_path" && name == "attack_dmg"),
    ),
];

#[test]
fn every_flaw_of_an_action_or_a_loop_of_stats_fails_its_load_with_its_own_problem() {
    let base = moba::tree();
    fails_each(ACTION_FLAWS, |edits| {
        load(&edited(&base, edits.iter().copied()))
    });
}
