use campfire_actions::{ActionSlots, ActionsColumn, SlotKind, SlotKindData};
use campfire_codec::TomlValue;
use campfire_common::{PlayerSlot, Ticks};
use campfire_geometry::{Bounds, GridReach, GridSearch, Placed, RingSearch, Rings};
use campfire_math::{Num, Vec3};
use campfire_navigation::{NavigationColumn, PathEnd, RoomAsk, RoomSearch, SpawningBody};
use campfire_players::{PlayerResources, PlayersCall, ResourceAmount};
use campfire_script::{
    ApiBuilder, ApiError, ApiHolder, ApiVersion, ArgCtx, CapabilityRefusal, Checked, Ctx,
    DataTable, Frame, HandleHolds, IdName, IdNames, Listing, MaybeName, MemberDecl,
    PlannedCapability, PlayerHandle, RoleSet, ScriptCall, ScriptHandle, ScriptList, ScriptMap,
    ScriptNum, ScriptPosition, ScriptText, ScriptTicks, ScriptValue, StateField, StateType,
    StateValue, Status, TextArg, Unit, UnitAt,
};
use campfire_sim::{Capability, StableId};
use campfire_units::{Body, MapRegion, SpawnAt, Units};
use campfire_values::{
    ActionId, Allegiance, NameId, Named, PathId, Relation, ResourceId, Share, Tag, Team, UnitType,
};
use campfire_visibility::DataKind;
use serde::Deserialize;

use crate::bounty_data::{BountyData, ModeBountyData};
use crate::camera_table::CameraTable;
use crate::caption_id::CaptionId;
use crate::choice_data::ChoiceData;
use crate::choice_id::ChoiceId;
use crate::error::ModeRefusal;
use crate::game_map::GameMap;
use crate::map_unit::MapUnit;
use crate::marker::Marker;
use crate::marker_tag::MarkerTag;
use crate::match_camera::CameraChange;
use crate::match_caption::MatchCaption;
use crate::match_cues::{Cue, CueTremor, MinimapMark};
use crate::match_end::MatchResult;
use crate::match_fade::{FadeBlend, MatchFade};
use crate::match_mix::MixPart;
use crate::match_music::MatchMusic;
use crate::match_stage::{StageChange, WreckTimes};
use crate::mode_call::ModeCall;
use crate::mode_ctx::ModeCtx;
use crate::mode_data::ModeData;
use crate::mode_effect::{ModeEffect, SlotGrant};
use crate::mode_music_id::ModeMusicId;
use crate::mode_sound_id::ModeSoundId;
use crate::mode_spec::ModeSpec;
use crate::option_data::OptionData;
use crate::player_state_access::PlayerStateAccess;
use crate::players_data::PlayersData;
use crate::region_visits::{RegionVisits, Visit};
use crate::relation_data::RelationData;
use crate::result_handle::ResultHandle;
use crate::saves_data::SavesData;
use crate::spawn_group::{GroupUnit, SpawnGroup};
use crate::tally_id::TallyId;
use crate::team_data::TeamData;
use crate::timer_id::TimerId;
use crate::timers::TimerStart;
use crate::victory_data::VictoryData;

/// The script API of the mode, which every match has: the teams, the map, the avatars and the
/// mode's state, which every role reads, and what only the mode's calls do: the players'
/// choices and resources, spawns, grants, timers and the match's end.
#[derive(Debug)]
pub(crate) struct ModeApi;

/// A fade's table as a script gives it: its levels, and the milliseconds of its rise, its hold and
/// its fall.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FadeTable {
    from: Num,
    to: Num,
    rise_ms: u64,
    hold_ms: u64,
    fall_ms: u64,
}

/// A tremor's table as a script gives it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TremorTable {
    radius: Num,
    degrees: Num,
    ms: u64,
}

/// A unit a script spawns: of `unit_type` on `team` at `position`, owned by `owner` if it names
/// one, who plays on `team`, facing `angle` degrees from `+x`.
#[derive(Debug, Clone, Copy)]
struct ScriptSpawn {
    unit_type: UnitType,
    team: Team,
    position: Vec3,
    owner: Option<PlayerSlot>,
    angle: Num,
}

/// The grid a script searches for room: of `gap` round `position`, within `steps` gaps of it.
#[derive(Debug, Clone, Copy)]
struct GridAsk {
    position: Vec3,
    gap: Num,
    steps: i64,
}

/// Whether a timer fires once, or again each period after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repeat {
    Once,
    Every,
}

/// `ctx.state`: the mode's state fields, by name, to read and write.
#[derive(Debug, Clone)]
pub(crate) struct StateAccess(Ctx);

impl ModeApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        api.engine_enum::<Relation>()
            .engine_enum::<PathEnd>()
            .engine_enum::<FadeBlend>()
            .engine_enum::<MinimapMark>()
            .engine_enum::<MixPart>();
        Self::register_map(api);
        Self::register_reads(api);
        Self::register_choices(api);
        Self::register_spawns(api);
        Self::register_changes(api);
        Self::register_shows(api);
        Self::register_player(api);
        PlayerStateAccess::register(api);
        ResultHandle::register(api);
        api.call(
            MemberDecl::mode_call("save", &[&[]], "asks for a save at the end of the tick"),
            |ctx: &mut Ctx| ctx.queue(ModeEffect::Save),
        )
        .plan(
            MemberDecl::value(
                "carry",
                "the carry the session loaded, which the mode writes for the next session",
            )
            .roles(RoleSet::MODE),
        )
        .plan(MemberDecl::mode_call(
            "generate",
            &[&["region"]],
            "builds the map's region `region` through `on_generate`",
        ))
        .plan(
            MemberDecl::call(
                "quest_stage",
                &[&["player", "id", "stage"]],
                "sets the stage of `player`'s quest `id`",
            )
            .planned_in(PlannedCapability::Quests),
        )
        .plan(
            MemberDecl::call(
                "quest",
                &[&["player", "id"]],
                "the stage of `player`'s quest `id`, `()` before it starts",
            )
            .planned_in(PlannedCapability::Quests),
        )
        .data::<ModeData>(&[("state_version", Status::Planned)])
        .key(DataTable::MODE, "scripts", Status::Runs(ApiVersion::FIRST))
        .key(DataTable::MODE, "defaults", Status::Runs(ApiVersion::FIRST))
        .data::<TeamData>(&[])
        .data::<RelationData>(&[])
        .data::<PlayersData>(&[])
        .data::<SavesData>(&[])
        .data::<OptionData>(&[])
        .data::<VictoryData>(&[])
        .data::<ModeBountyData>(&[])
        .data::<BountyData>(&[]);
    }

    /// What every role reads of the mode: the teams, the map, the avatars, the units of a tag,
    /// and, for the mode's calls, the players and its state.
    fn register_reads(api: &mut ApiBuilder<'_>) {
        api.call(
            MemberDecl::value("teams", "the playing teams' names, the teams with slots")
                .roles(RoleSet::SIM.and(RoleSet::BOT)),
            |ctx: &mut Ctx| -> Checked<IdNames<Team>> {
                let book = ctx.mode_spec_or_fail()?;
                let teams = &book.teams;
                let names = ctx.view().names();
                let name = |&team| ScriptText::from(names.name(team));
                Ok(teams.playing().iter().map(name).collect())
            },
        )
        .call(
            MemberDecl::value(
                "players",
                "the session's players, by slot, whatever controls each",
            )
            .roles(RoleSet::SIM.and(RoleSet::BOT)),
            |ctx: &mut Ctx| -> Checked<ScriptList> {
                let players = ctx.mode_spec_or_fail()?.teams.players();
                let player = |slot| ScriptValue::of(PlayerHandle::new(PlayerSlot::new(slot)));
                Ok((0..players).map(player).collect())
            },
        )
        .call(
            MemberDecl::value(
                "result",
                "how the match ended, before the call or by its `ctx.win` or `ctx.draw`; `()` while it runs",
            )
            .roles(RoleSet::MODE),
            |ctx: &mut Ctx| -> Checked<ScriptValue> {
                let result = ModeCall::of(&ctx.frame()).result;
                let handle = |result| ScriptValue::of(ResultHandle::new(result, ctx.view().clone()));
                Ok(result.map_or(ScriptValue::UNIT, handle))
            },
        )
        .call(
            MemberDecl::value("map", "the map: its paths and its markers")
                .roles(RoleSet::SIM.and(RoleSet::BOT)),
            |ctx: &mut Ctx| ctx.mode_map_or_fail(),
        )
        .call(
            MemberDecl::value(
                "state",
                "the mode's state fields, by name, to read and write",
            )
            .roles(RoleSet::MODE)
            .own_script(),
            |ctx: &mut Ctx| Ok(StateAccess(ctx.clone())),
        )
        .call(
            MemberDecl::call(
                "enemies",
                &[&["team"]],
                "the playing teams' names that `team` may attack, hostile or neutral, in order",
            )
            .roles(RoleSet::SIM.and(RoleSet::BOT)),
            |ctx: &mut Ctx, team: Team| -> Checked<IdNames<Team>> {
                let book = ctx.mode_spec_or_fail()?;
                let view = ctx.view();
                let enemy = |&&other: &&Team| view.relation(team, other).may_attack();
                let name = |&team| ScriptText::from(view.names().name(team));
                Ok(book.teams.playing().iter().filter(enemy).map(name).collect())
            },
        )
        .call(
            MemberDecl::call(
                "relation",
                &[&["a", "b"]],
                "how team `a` regards team `b`, as the match began the call",
            ),
            |ctx: &mut Ctx, a: Team, b: Team| Ok(ctx.view().relation(a, b)),
        );
        let lists = [
            (
                Listing::Living,
                (
                    "avatars",
                    "the living avatars of every team or of `team`, by stable id",
                ),
                ("units_tagged", "the living units of a tag, by stable id"),
            ),
            (
                Listing::All,
                (
                    "all_avatars",
                    "the avatars, living or dead, of every team or of `team`, by stable id",
                ),
                (
                    "all_units_tagged",
                    "the units of a tag, living or dead, by stable id",
                ),
            ),
        ];
        for (listing, (avatars, of_avatars), (tagged, of_tagged)) in lists {
            let avatars = MemberDecl::call(avatars, &[&[], &["team"]], of_avatars);
            api.call(avatars, move |ctx: &mut Ctx| {
                Ok(Units::avatars(ctx.view(), None, listing))
            })
            .call(avatars, move |ctx: &mut Ctx, team: Team| {
                Ok(Units::avatars(ctx.view(), Some(team), listing))
            })
            .call(
                MemberDecl::call(tagged, &[&["tag"]], of_tagged),
                move |ctx: &mut Ctx, tag: Tag| Ok(ctx.view().units_tagged(tag, listing)),
            );
        }
        api.ty::<StateAccess>()
            .index(|_, state: &mut StateAccess, name: &str| Self::state(&state.0, name))
            .index_set(
                |_, state: &mut StateAccess, name: &str, value: ScriptValue| {
                    Self::set_state(&state.0, name, &value)
                },
            );
    }

    /// The players' choices, which only the mode's calls make and read.
    fn register_choices(api: &mut ApiBuilder<'_>) {
        api.data::<ChoiceData>(&[]).data::<SlotKindData>(&[]);
        let choose = MemberDecl::mode_call(
            "choose",
            &[&["player", "choice", "values"]],
            "records `values`, as many as `choice` takes, each a value it offers, none twice and, \
             in a unique choice, none another player chose, as what `player` chose of it; one \
             value may be given alone",
        )
        .own_script();
        api.call(
            choose,
            |ctx: &mut Ctx, player: PlayerSlot, choice: ChoiceId, values: ScriptList| {
                Self::choose(ctx, player, choice, &values)
            },
        )
        .call(
            choose,
            |ctx: &mut Ctx, player: PlayerSlot, choice: ChoiceId, value: ScriptText| {
                Self::choose(ctx, player, choice, &[ScriptValue::of(value)])
            },
        )
        .call(
            MemberDecl::call(
                "chosen",
                &[&["player", "choice"]],
                "the values `player` chose of `choice`, in order; empty before the player chose",
            )
            .roles(RoleSet::MODE.and(RoleSet::BOT)),
            |ctx: &mut Ctx, player: PlayerSlot, choice: ChoiceId| Self::chosen(ctx, player, choice),
        )
        .call(
            MemberDecl::mode_call(
                "can_choose",
                &[&["player", "choice", "value"]],
                "whether `player` may choose `value` of `choice`: no other player chose it in a \
                 unique choice",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, choice: ChoiceId, value: ScriptText| {
                Self::available(ctx, player, choice, &value)
            },
        )
        .call(
            MemberDecl::call(
                "offers",
                &[&["choice"]],
                "the values `choice` offers, in order: the avatars in the order of the mode's \
                 dependencies, the loadout entries by id, or the values it lists",
            )
            .roles(RoleSet::MODE.and(RoleSet::BOT)),
            |ctx: &mut Ctx, choice: ChoiceId| Self::offers(ctx, choice),
        );
    }

    /// The spawns only the mode's calls make, and the actions they grant.
    fn register_spawns(api: &mut ApiBuilder<'_>) {
        let spawn_unit = MemberDecl::mode_call(
            "spawn_unit",
            &[
                &["type", "team", "position"],
                &["type", "team", "position", "angle"],
                &["type", "team", "position", "player"],
                &["type", "team", "position", "player", "angle"],
            ],
            "spawns a unit of `type` on `team` at `position`, within the map's bounds, owned by \
             `player` if given, who plays on `team`, facing `angle` degrees from +x as a facing \
             turns, 0 if not given, when the call ends, refused where its body would overlap a \
             wall, a body that stands or one the call spawns; the new unit, for `grant` and its \
             `.state`",
        );
        let room_near = MemberDecl::mode_call(
            "room_near",
            &[
                &["type", "position", "gap", "steps"],
                &["type", "position", "gap", "steps", "angle"],
            ],
            "the nearest point to `position`, of the grid of `gap` round it, within `steps` gaps, \
             at most 128, where a unit of `type`, facing `angle` degrees from +x, 0 if not given, \
             spawns `gap` clear of each body and wall; by distance, then by angle from +x as a \
             facing turns; `()` with none",
        );
        let room_around = MemberDecl::mode_call(
            "room_around",
            &[&["type", "position", "radii", "gap"]],
            "the first point of rings about `position`, from the first of `radii` through the \
             second, `gap` apart, where a unit of `type` spawns, as Zero Hour's \
             `findPositionAround` takes it: the inner ring at an angle drawn from the secret \
             stream alone, then each ring at angles `gap` × 60° over its radius plus 1 apart, \
             from that angle each way in turn, at most 4096 a ring; `()` with none",
        );
        let grant = MemberDecl::mode_call(
            "grant",
            &[&["unit", "kind", "ids"]],
            "puts the actions `ids`, loadout entries the mode depends on, in the slot kind \
             `kind` of `unit`, after its slots of that kind, at the kind's first rank",
        )
        .capability(Capability::Abilities);
        api.call(
            spawn_unit,
            |ctx: &mut Ctx, unit_type: UnitType, team: Team, position: ScriptPosition| {
                let spawn = ScriptSpawn {
                    unit_type,
                    team,
                    position: position.get(),
                    owner: None,
                    angle: Num::ZERO,
                };
                Self::spawn_unit(ctx, spawn)
            },
        )
        .call(
            spawn_unit,
            |ctx: &mut Ctx,
             unit_type: UnitType,
             team: Team,
             position: ScriptPosition,
             angle: Num| {
                let spawn = ScriptSpawn {
                    unit_type,
                    team,
                    position: position.get(),
                    owner: None,
                    angle,
                };
                Self::spawn_unit(ctx, spawn)
            },
        )
        .call(
            spawn_unit,
            |ctx: &mut Ctx,
             unit_type: UnitType,
             team: Team,
             position: ScriptPosition,
             player: PlayerSlot| {
                let spawn = ScriptSpawn {
                    unit_type,
                    team,
                    position: position.get(),
                    owner: Some(player),
                    angle: Num::ZERO,
                };
                Self::spawn_unit(ctx, spawn)
            },
        )
        .call(
            spawn_unit,
            |ctx: &mut Ctx,
             unit_type: UnitType,
             team: Team,
             position: ScriptPosition,
             player: PlayerSlot,
             angle: Num| {
                let spawn = ScriptSpawn {
                    unit_type,
                    team,
                    position: position.get(),
                    owner: Some(player),
                    angle,
                };
                Self::spawn_unit(ctx, spawn)
            },
        )
        .call(
            room_near,
            |ctx: &mut Ctx, unit_type: UnitType, position: ScriptPosition, gap: Num, steps: i64| {
                let grid = GridAsk {
                    position: position.get(),
                    gap,
                    steps,
                };
                Self::room_near(ctx, unit_type, grid, Num::ZERO)
            },
        )
        .call(
            room_near,
            |ctx: &mut Ctx,
             unit_type: UnitType,
             position: ScriptPosition,
             gap: Num,
             steps: i64,
             angle: ScriptNum| {
                let grid = GridAsk {
                    position: position.get(),
                    gap,
                    steps,
                };
                Self::room_near(ctx, unit_type, grid, angle.get())
            },
        )
        .call(
            room_around,
            |ctx: &mut Ctx,
             unit_type: UnitType,
             position: ScriptPosition,
             radii: ScriptList,
             gap: Num| {
                let radius = |value: &ScriptValue| match value.as_int() {
                    Some(int) => Num::from_int(int),
                    None => value.clone().try_cast::<Num>(),
                };
                let rings = match &*radii {
                    [inner, outer] => radius(inner)
                        .zip(radius(outer))
                        .and_then(|(inner, outer)| Rings::new(inner, outer, gap).ok()),
                    _ => None,
                };
                let rings = rings.ok_or_else(|| ModeRefusal::RingSearch.fail())?;
                Self::room_around(ctx, unit_type, position.get(), rings)
            },
        )
        .call(
            grant,
            |ctx: &mut Ctx, unit: Unit, kind: SlotKind, ids: ScriptList| {
                let slots = match unit.at() {
                    UnitAt::Row(row) => ActionsColumn::slot_count(ctx.view(), row),
                    UnitAt::Created(unit_type) => ctx.mode_spec_or_fail()?.spawn_slots(unit_type),
                };
                Self::grant(ctx, unit.id, slots, kind, &ids)
            },
        )
        .call(
            MemberDecl::mode_call(
                "spawn_group",
                &[&["team", "path", "from", "types"]],
                "spawns `types` of `team` in order at the end `from` of `path`, walking it from \
                 there",
            ),
            |ctx: &mut Ctx, team: Team, path: PathId, from: PathEnd, types: ScriptList| {
                Self::spawn_group(ctx, team, path, from, &types)
            },
        );
    }

    /// What the mode's calls show and play to every player: the cues, the mix, the music, the
    /// caption and the fade.
    fn register_shows(api: &mut ApiBuilder<'_>) {
        let shake = MemberDecl::mode_call(
            "shake",
            &[&["strength"], &["strength", "at"]],
            "shakes every player's view, as an effect's shake of `strength` world units does, at \
             the place `at`, or whole wherever each player looks",
        );
        api.call(
            MemberDecl::mode_call(
                "play_sound",
                &[&["sound"]],
                "plays `sound`, one the mode declares, flat for every player; one that loops for as \
                 long as it is held plays until `stop_sound`",
            ),
            |ctx: &mut Ctx, sound: ModeSoundId| {
                ctx.queue(ModeEffect::Cue(Cue::Sound { sound, at: None }))
            },
        )
        .call(
            MemberDecl::mode_call(
                "play_sound_at",
                &[&["sound", "at"]],
                "plays `sound`, one the mode declares, at the place `at`, as each player hears it \
                 there, one that loops for as long as it is held until `stop_sound`",
            ),
            |ctx: &mut Ctx, sound: ModeSoundId, at: ScriptPosition| {
                let at = Some(at.get());
                ctx.queue(ModeEffect::Cue(Cue::Sound { sound, at }))
            },
        )
        .call(
            MemberDecl::mode_call(
                "speak",
                &[&["sound"]],
                "plays `sound`, one the mode declares, flat for every player, a speech alone: the \
                 speech playing stops, and none other plays until it ends",
            ),
            |ctx: &mut Ctx, sound: ModeSoundId| ctx.queue(ModeEffect::Cue(Cue::Speech(sound))),
        )
        .call(
            MemberDecl::mode_call(
                "stop_sound",
                &[&["sound"]],
                "stops each play of `sound`, one the mode declares",
            ),
            |ctx: &mut Ctx, sound: ModeSoundId| ctx.queue(ModeEffect::Cue(Cue::StopSound(sound))),
        )
        .call(
            MemberDecl::mode_call(
                "stop_silenced_sounds",
                &[&[]],
                "stops each play of a sound the mode set the volume of to 0",
            ),
            |ctx: &mut Ctx| ctx.queue(ModeEffect::Cue(Cue::StopSilenced)),
        )
        .call(
            MemberDecl::mode_call(
                "mark_minimap",
                &[&["mark", "at"]],
                "makes `mark` on every player's minimap at the place `at`, the last event a player \
                 looks at by its key",
            ),
            |ctx: &mut Ctx, mark: MinimapMark, at: ScriptPosition| {
                let at = at.get();
                ctx.queue(ModeEffect::Cue(Cue::Mark { mark, at }))
            },
        )
        .call(
            shake,
            |ctx: &mut Ctx, strength: Num| Self::shake(ctx, strength, None),
        )
        .call(
            shake,
            |ctx: &mut Ctx, strength: Num, at: ScriptPosition| {
                Self::shake(ctx, strength, Some(at.get()))
            },
        )
        .call(
            MemberDecl::mode_call(
                "tremble",
                &[&["at", "tremor"]],
                "turns the view of every player whose camera is near the place `at` to and fro: \
                 `tremor` is a table of `radius`, within which it does, `degrees`, the most it \
                 turns, less the further the camera is, and `ms`, over which it dies away",
            ),
            |ctx: &mut Ctx, at: ScriptPosition, tremor: ScriptMap| Self::tremble(ctx, at, tremor),
        )
        .call(
            MemberDecl::mode_call(
                "set_sound_volume",
                &[&["sound", "volume"]],
                "sets the volume of each play of `sound`, one the mode declares, those playing and \
                 those to come, to `volume`, 0 or more, in place of its event's; at 0 none starts",
            ),
            |ctx: &mut Ctx, sound: ModeSoundId, volume: Num| {
                let volume = Some(Self::volume(volume)?);
                ctx.queue(ModeEffect::SoundVolume { sound, volume })
            },
        )
        .call(
            MemberDecl::mode_call(
                "reset_sound_volume",
                &[&["sound"]],
                "sets the volume of each play of `sound`, one the mode declares, to its event's \
                 again",
            ),
            |ctx: &mut Ctx, sound: ModeSoundId| {
                let volume = None;
                ctx.queue(ModeEffect::SoundVolume { sound, volume })
            },
        )
        .call(
            MemberDecl::mode_call(
                "reset_sound_volumes",
                &[&[]],
                "sets the volume of each sound's plays to its event's again",
            ),
            |ctx: &mut Ctx| ctx.queue(ModeEffect::ResetSoundVolumes),
        )
        .call(
            MemberDecl::mode_call(
                "set_volume",
                &[&["part", "volume"]],
                "sets what the sounds of `part` play at to `volume`, 0 or more, times their own, 1 \
                 as the match starts",
            ),
            |ctx: &mut Ctx, part: MixPart, volume: Num| {
                let volume = Self::volume(volume)?;
                ctx.queue(ModeEffect::PartVolume { part, volume })
            },
        )
        .call(
            MemberDecl::mode_call(
                "set_announcer",
                &[&["speaks"]],
                "lets each player's announcer tell its events while `speaks`, as it does as the \
                 match starts",
            ),
            |ctx: &mut Ctx, speaks: bool| ctx.queue(ModeEffect::Announcer(speaks)),
        )
        .call(
            MemberDecl::mode_call(
                "play_music",
                &[&["music", "fall_ms", "rise_ms"]],
                "plays `music`, one the mode declares, again and again to every player in place of \
                 the music playing, which falls silent over `fall_ms` while `music` rises over \
                 `rise_ms`, 0 for at once",
            ),
            |ctx: &mut Ctx, music: ModeMusicId, fall_ms: i64, rise_ms: i64| {
                Self::music(ctx, Some(music), [fall_ms, rise_ms])
            },
        )
        .call(
            MemberDecl::mode_call(
                "stop_music",
                &[&["fall_ms"]],
                "falls every player's music silent over `fall_ms`, 0 for at once, until \
                 `play_music`",
            ),
            |ctx: &mut Ctx, fall_ms: i64| Self::music(ctx, None, [fall_ms, 0]),
        )
        .call(
            MemberDecl::mode_call(
                "show_caption",
                &[&["caption", "ms"]],
                "shows every player `caption`, a message of the mode's text it declares, for `ms` \
                 milliseconds, in place of any",
            ),
            |ctx: &mut Ctx, caption: CaptionId, ms: ScriptTicks| {
                let since = ctx.frame().running().now;
                let lasts = ms.get();
                ctx.queue(ModeEffect::Caption(MatchCaption {
                    caption,
                    since,
                    lasts,
                }))
            },
        )
        .call(
            MemberDecl::mode_call(
                "fade",
                &[&["blend", "fade"]],
                "sets the match's one fade over every player's view by `blend`, in place of any: \
                 `fade` is a table of `from` and `to`, levels from 0 to 1, and `rise_ms`, \
                 `hold_ms` and `fall_ms`, each rounded up to whole ticks, 0 for 0; it rises from \
                 `from` to `to`, holds `to`, then falls back",
            ),
            |ctx: &mut Ctx, blend: FadeBlend, fade: ScriptMap| Self::fade(ctx, blend, fade),
        )
        .call(
            MemberDecl::mode_call(
                "move_camera",
                &[&["change"]],
                "moves every player's camera from where it stands by `change`, a table of what it \
                 changes: `at`, a place or a unit's id, which its pivot goes to and stays over; \
                 one of `yaw`, to so many degrees counter-clockwise from looking north, `turn`, by \
                 so many, and `toward`, to see a place or a unit's id; `height`, of its eye over \
                 the map's 0; and `tilt`, of the slope it looks down by, 1 at rest and 0 level; \
                 over `ms`, 0 for at once, of which it speeds up for `ease_in_ms` and slows down \
                 for `ease_out_ms`, and then toward a unit for `hold_ms` more; a player moves it \
                 on as it pleases",
            ),
            |ctx: &mut Ctx, change: ScriptMap| Self::move_camera(ctx, change),
        )
        .call(
            MemberDecl::mode_call(
                "stop_camera",
                &[&[]],
                "leaves every player's camera over the place it stands at, as it goes to one or \
                 stays over a unit",
            ),
            |ctx: &mut Ctx| ctx.queue(ModeEffect::Camera(CameraChange::STAND)),
        )
        .call(
            MemberDecl::mode_call(
                "set_stage",
                &[&["change"]],
                "changes how a scene stands on every player's screen by `change`, a table of what \
                 it turns on or off: `letterbox`, the view in a frame of 16 to 9 with the panels \
                 out of it, and `gray`, the world in shades of gray, off at the start, each over \
                 `ms`, at once without it; `input`, whether a player's clicks and keys do \
                 anything, `marks`, whether the marks over units show, and `sky`, whether the \
                 map's sky does, on at the start; `border`, whether the ground past the play \
                 area shows unshrouded, off at the start; `minimap`, whether the minimap may show, \
                 on at the start, and `minimap_forced`, whether it shows with no radar and past \
                 `minimap`, off at the start; `weather`, whether the map's weather falls, on at \
                 the start",
            ),
            |ctx: &mut Ctx, change: ScriptMap| Self::set_stage(ctx, change),
        )
        .call(
            MemberDecl::mode_call(
                "set_wreck_times",
                &[&["stay_ms", "sink_ms"]],
                "each wreck thrown from now on that would stay a time of its look's stays \
                 `stay_ms`, then sinks for `sink_ms` and is gone, each 0 or more; a piece that \
                 goes as it rests keeps its own",
            ),
            |ctx: &mut Ctx, stay_ms: i64, sink_ms: i64| Self::set_wreck_times(ctx, stay_ms, sink_ms),
        )
        .call(
            MemberDecl::mode_call(
                "reset_wreck_times",
                &[&[]],
                "each wreck thrown from now on stays and sinks its look's times again",
            ),
            |ctx: &mut Ctx| ctx.queue(ModeEffect::Wrecks(None)),
        )
        .call(
            MemberDecl::mode_call(
                "set_play_area",
                &[&["corner", "opposite"]],
                "plays in the rectangle of the ground between two opposite corners within the \
                 map's bounds, in place of the map's `[play]`: no team sees past it, the minimap \
                 shows it, and each player's camera stays over it",
            ),
            |ctx: &mut Ctx, corner: ScriptPosition, opposite: ScriptPosition| {
                Self::set_play_area(ctx, corner.get(), opposite.get())
            },
        );
    }

    /// What only the mode's calls do, but adding resources and setting relations, which every
    /// role does: timers and the match's end.
    fn register_changes(api: &mut ApiBuilder<'_>) {
        let after = MemberDecl::mode_call(
            "after",
            &[&["name", "ms"], &["name", "ms", "data"]],
            "calls `on_timer` with `name`, one the mode declares, and `data`, `()` if not given, \
             `ms` from the call, rounded up to whole ticks, at least one; in place of the timer of \
             `name` the call's script holds, if any",
        );
        let every = MemberDecl::mode_call(
            "every",
            &[&["name", "ms"], &["name", "ms", "data"]],
            "calls `on_timer` as `after` does, and again each `ms` after, until its cancel",
        );
        api.call(after, |ctx: &mut Ctx, name: TimerId, ms: ScriptTicks| {
            Self::timer(ctx, name, ms, Repeat::Once, &ScriptValue::UNIT)
        })
        .call(
            after,
            |ctx: &mut Ctx, name: TimerId, ms: ScriptTicks, data: ScriptValue| {
                Self::timer(ctx, name, ms, Repeat::Once, &data)
            },
        )
        .call(every, |ctx: &mut Ctx, name: TimerId, ms: ScriptTicks| {
            Self::timer(ctx, name, ms, Repeat::Every, &ScriptValue::UNIT)
        })
        .call(
            every,
            |ctx: &mut Ctx, name: TimerId, ms: ScriptTicks, data: ScriptValue| {
                Self::timer(ctx, name, ms, Repeat::Every, &data)
            },
        )
        .call(
            MemberDecl::mode_call(
                "cancel_timer",
                &[&["name"]],
                "ends the timer of `name` the call's script holds, one the call set before among them",
            ),
            |ctx: &mut Ctx, name: TimerId| {
                let mut frame = ctx.write()?;
                let call = ModeCall::of_mut(&mut frame);
                let script = call.listed();
                call.timers.cancel(name);
                frame.queue(ModeEffect::CancelTimer { script, name });
                Ok(())
            },
        )
        .call(
            MemberDecl::call(
                "take_resource",
                &[&["player", "name", "amount"]],
                "takes `amount`, at least 0, of the player resource `name` from `player`, which must hold it",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, resource: ResourceId, amount: i64| {
                Self::take_resource(ctx, player, resource, amount)
            },
        )
        .call(
            MemberDecl::mode_call(
                "set_resource",
                &[&["player", "name", "amount"]],
                "sets what `player` holds of the player resource `name` to `amount`, at least 0, \
                 which counts as no gain",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, resource: ResourceId, amount: i64| {
                Self::set_resource(ctx, player, resource, amount)
            },
        )
        .call(
            MemberDecl::mode_call(
                "remove_unit",
                &[&["unit"]],
                "takes `unit` out of the match as the tick ends, with no death, as a timed life \
                 ends; nothing for a dead unit",
            ),
            |ctx: &mut Ctx, unit: Unit| ctx.queue(ModeEffect::Remove { unit: unit.id }),
        )
        .call(
            MemberDecl::mode_call(
                "set_out",
                &[&["player", "out"]],
                "holds `player` out of play while `out`, as when every avatar it holds is dead",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, out: bool| Self::set_out(ctx, player, out),
        )
        .call(
            MemberDecl::mode_call(
                "play_player",
                &[&["player"]],
                "the mode plays `player` from the call's end on, as a mission's computer side: \
                 `ctx.can_start` reads what its units may start",
            ),
            |ctx: &mut Ctx, player: PlayerSlot| Self::play_player(ctx, player),
        )
        .call(
            MemberDecl::mode_call(
                "set_score_shown",
                &[&["player", "shown"]],
                "sets whether the match's end shows `player`'s score, as it does until a call \
                 leaves it out",
            ),
            |ctx: &mut Ctx, player_slot: PlayerSlot, shown: bool| {
                ctx.queue(ModeEffect::SetScoreShown { player_slot, shown })
            },
        )
        .call(
            MemberDecl::mode_call(
                "set_tally_counting",
                &[&["tally", "counting"]],
                "sets whether `tally`, one of the mode's of units made, lost or killed, counts \
                 from now on, its count so far kept; one of gains fails the call",
            ),
            |ctx: &mut Ctx, tally: TallyId, counting: bool| {
                Self::set_tally_counting(ctx, tally, counting)
            },
        )
        .call(
            MemberDecl::mode_call(
                "set_bounty_share",
                &[&["player", "share"]],
                "sets `player`'s share of the cost of each unit its units kill that a death pays, \
                 `share` the text of a decimal from 0 to 1, as a power raises it, of a mode of a \
                 `[bounty]`",
            ),
            |ctx: &mut Ctx, player: PlayerSlot, share: ScriptText| {
                Self::set_bounty_share(ctx, player, &share)
            },
        )
        .call(
            MemberDecl::call(
                "set_relation",
                &[&["a", "b", "relation"]],
                "sets how team `a` regards team `b`, not how `b` regards `a`, their vision as it \
                 was",
            ),
            |ctx: &mut Ctx, a: Team, b: Team, relation: Relation| {
                Self::set_relation(ctx, a, b, relation)
            },
        )
        .call(
            MemberDecl::mode_call(
                "win",
                &[&["team"]],
                "ends the match, which `team` wins; a call once it ended does nothing",
            )
            .own_script(),
            |ctx: &mut Ctx, team: Team| Self::end(ctx, MatchResult::Won(team)),
        )
        .call(
            MemberDecl::mode_call(
                "draw",
                &[&[]],
                "ends the match with no winner; a call once it ended does nothing",
            )
            .own_script(),
            |ctx: &mut Ctx| Self::end(ctx, MatchResult::Draw),
        );
    }

    /// `ctx.map`, its paths, its markers and the units it places.
    fn register_map(api: &mut ApiBuilder<'_>) {
        let field =
            |name, description| MemberDecl::field(ApiHolder::of::<Marker>(), name, description);
        api.ty::<GameMap>()
            .bind(
                MemberDecl::field(ApiHolder::of::<GameMap>(), "paths", "the paths' names")
                    .capability(Capability::Navigation),
                |map: &mut GameMap| map.paths(),
            )
            .method(
                MemberDecl::method(
                    ApiHolder::of::<GameMap>(),
                    "markers",
                    &[&["tag"]],
                    "the markers with `tag`, in the map's order",
                ),
                |map: GameMap, tag: MarkerTag| Ok(map.markers(tag)),
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<GameMap>(),
                    "units",
                    "the units the map places at the start, in the map's order, as its file holds \
                     them for every client, whether they live or not",
                ),
                |map: &mut GameMap| map.units(),
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<GameMap>(),
                    "players",
                    "the names of the players the map declares, in their player slots' order, as \
                     its own format names them; empty for a map whose session's host gives its \
                     players",
                ),
                |map: &mut GameMap| map.players(),
            )
            .method(
                MemberDecl::method(
                    ApiHolder::of::<GameMap>(),
                    "unit",
                    &[&["index"]],
                    "the unit the map places at `index` of `units`, from 0, as a script finds one \
                     it named by its place; `()` past them",
                ),
                |map: GameMap, index: i64| Ok(map.unit(index)),
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<GameMap>(),
                    "min",
                    "the corner of its bounds of the least `x` and `z`, on the ground, as no unit \
                     stands past",
                ),
                |map: &mut GameMap| map.min(),
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<GameMap>(),
                    "max",
                    "the corner of its bounds of the most `x` and `z`, on the ground, as no unit \
                     stands past",
                ),
                |map: &mut GameMap| map.max(),
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<GameMap>(),
                    "data",
                    "its data file, a table, `()` for a map of none",
                ),
                |map: &mut GameMap| map.data(),
            );
        let placed =
            |name, description| MemberDecl::field(ApiHolder::of::<MapUnit>(), name, description);
        api.ty::<MapUnit>()
            .bind(
                placed("unit_type", "its unit type's name"),
                |ctx: &Ctx, unit: &mut MapUnit| ctx.view().names().name(unit.unit_type),
            )
            .bind(
                placed("team", "its team's name"),
                |ctx: &Ctx, unit: &mut MapUnit| ctx.view().names().name(unit.team),
            )
            .bind(
                placed("position", "its point as the map places it"),
                |unit: &mut MapUnit| unit.position,
            )
            .bind(
                placed(
                    "id",
                    "the stable id it spawned with, as `unit.id` gives it: the match's first ids \
                     go to the map's units, in the map's order",
                ),
                // The id's bits as an int, as `unit.id` gives them.
                |unit: &mut MapUnit| u64::from(unit.id).cast_signed(),
            )
            .bind(
                placed(
                    "name",
                    "the name the map's scripts call it by, `()` with none",
                ),
                |unit: &mut MapUnit| (unit.name.clone()).map_or(ScriptValue::UNIT, ScriptValue::of),
            )
            .bind(
                placed("params", "its params, a map, as a marker's"),
                |unit: &mut MapUnit| unit.params.clone(),
            )
            .bind(
                placed(
                    "unit",
                    "the unit it spawned as, living or dead, `()` once it is gone or for a unit the \
                     view does not show",
                ),
                |ctx: &Ctx, unit: &mut MapUnit| ctx.view().unit_value(Some(unit.id)),
            );
        api.ty::<Marker>()
            .bind(field("name", "its name"), |marker: &mut Marker| {
                marker.info().name.clone()
            })
            .bind(
                field("position", "its point, `()` for a region"),
                |marker: &mut Marker| {
                    marker
                        .info()
                        .position
                        .map_or(ScriptValue::UNIT, ScriptValue::of)
                },
            )
            .bind(
                field(
                    "center",
                    "the middle of its region's bounds on the ground plane, `()` for a point",
                ),
                |marker: &mut Marker| {
                    (marker.place(MapRegion::center)).map_or(ScriptValue::UNIT, ScriptValue::of)
                },
            )
            .bind(
                field(
                    "min",
                    "the corner of its region's bounds of the least `x` and `z`, on the ground, \
                     `()` for a point",
                ),
                |marker: &mut Marker| {
                    let min = marker.place(|region| Self::ground(region.bounds().min()));
                    min.map_or(ScriptValue::UNIT, ScriptValue::of)
                },
            )
            .bind(
                field(
                    "max",
                    "the corner of its region's bounds of the most `x` and `z`, on the ground, \
                     `()` for a point",
                ),
                |marker: &mut Marker| {
                    let max = marker.place(|region| Self::ground(region.bounds().max()));
                    max.map_or(ScriptValue::UNIT, ScriptValue::of)
                },
            )
            .method(
                MemberDecl::method(
                    ApiHolder::of::<Marker>(),
                    "has_point",
                    &[&["position"]],
                    "whether `position` lies in its region, inside or on its edge, on the ground \
                     plane; false for a point",
                ),
                |marker: Marker, position: Vec3| {
                    Ok((marker.region()).is_some_and(|region| region.area.contains(position)))
                },
            )
            .method(
                MemberDecl::method(
                    ApiHolder::of::<Marker>(),
                    "has_entered",
                    &[&["id"]],
                    "whether the living unit of the stable id `id`, one inside a container where \
                     that stands, came into its region since the tick before, of a marker the map \
                     says is `watched`, in a call of the mode's scripts",
                ),
                |ctx: &Ctx, marker: Marker, id: i64| {
                    Self::visit(ctx, &marker, id, RegionVisits::has_entered)
                },
            )
            .method(
                MemberDecl::method(
                    ApiHolder::of::<Marker>(),
                    "has_left",
                    &[&["id"]],
                    "whether the living unit of the stable id `id`, one inside a container where \
                     that stands, left its region since the tick before, of a marker the map says \
                     is `watched`, in a call of the mode's scripts",
                ),
                |ctx: &Ctx, marker: Marker, id: i64| {
                    Self::visit(ctx, &marker, id, RegionVisits::has_left)
                },
            )
            .method(
                MemberDecl::method(
                    ApiHolder::of::<Marker>(),
                    "units_of",
                    &[&["player"]],
                    "the living units `player` owns that stand in its region, inside or on its \
                     edge, on the ground plane, by stable id; none for a point",
                ),
                |ctx: &Ctx, marker: Marker, player: PlayerHandle| {
                    let Some(region) = marker.region() else {
                        return Ok(ScriptList::default());
                    };
                    let player_slot = Some(player.player_slot());
                    Ok(ctx.view().units_where(|row| {
                        row.alive && row.owner == player_slot && region.area.contains(row.position)
                    }))
                },
            )
            .method(
                MemberDecl::method(
                    ApiHolder::of::<Marker>(),
                    "has_unit",
                    &[&["id"]],
                    "whether the living unit of the stable id `id`, one inside a container where \
                     that stands, stands in its region, as the tick's hooks found it, of a marker \
                     the map says is `watched`, in a call of the mode's scripts",
                ),
                |ctx: &Ctx, marker: Marker, id: i64| {
                    Self::visit(ctx, &marker, id, RegionVisits::holds)
                },
            )
            .bind(
                field("team", "its team's name, `()` with none"),
                |ctx: &Ctx, marker: &mut Marker| {
                    let names = ctx.view().names();
                    let team = marker.info().team;
                    MaybeName::from(team.map(|team| names.name(team)))
                },
            )
            .bind(
                field("params", "its params, by name"),
                |marker: &mut Marker| marker.info().params.clone(),
            );
    }

    /// The point `[x, z]` on the ground.
    const fn ground([x, z]: [Num; 2]) -> Vec3 {
        Vec3::new(x, Num::ZERO, z)
    }

    /// What `test` finds of the unit `id` in the region of `marker`, which the mode watches, false
    /// for an id of none; an error for a marker it does not, and in a call of no script of the mode.
    fn visit(
        ctx: &Ctx,
        marker: &Marker,
        id: i64,
        test: impl Fn(&RegionVisits, Visit) -> bool,
    ) -> Checked<bool> {
        let region = (marker.region()).filter(|region| region.area.is_watched());
        let frame = ctx.frame();
        let Some((visits, region)) = ModeCall::of(&frame).visits().zip(region) else {
            return Err(ModeRefusal::Unwatched.fail().into());
        };
        let region = region.id;
        Ok(StableId::from_int(id).is_some_and(|unit| test(visits, Visit { region, unit })))
    }

    /// The field `name` of the mode's state, which only its own script holds: a rules script
    /// declares none (03-game-scripting.md, Rules scripts in order).
    fn state_field(ctx: &Ctx, name: &str) -> Checked<StateField> {
        let book = ctx.mode_spec_or_fail()?;
        let field = book.schema.state.field(name);
        let held = ModeCall::of(&ctx.frame()).holds_mode();
        let field = field
            .filter(|_| held)
            .ok_or_else(|| ApiError::UnknownState.fail())?;
        Ok(field)
    }

    fn state(ctx: &Ctx, name: &str) -> Checked<ScriptValue> {
        let field = Self::state_field(ctx, name)?;
        let book = ctx.mode_spec_or_fail()?;
        let frame = ctx.frame();
        let value = &ModeCall::of(&frame).state[field.index()];
        Ok(book.schema.state.read(field, value, ctx.view()))
    }

    fn set_state(ctx: &Ctx, name: &str, value: &ScriptValue) -> Checked<()> {
        let field = Self::state_field(ctx, name)?;
        let value = ctx.mode_spec_or_fail()?.schema.state.take(field, value)?;
        ModeCall::of_mut(&mut *ctx.write()?).state[field.index()] = value;
        Ok(())
    }

    /// Ends the match with `result`, once, in a call of the mode's own script.
    fn end(ctx: &Ctx, result: MatchResult) -> Checked<()> {
        let mut frame = ctx.write()?;
        let call = ModeCall::of_mut(&mut frame);
        if !call.holds_mode() {
            return Err(ModeRefusal::RulesScript.fail().into());
        }
        if call.result.is_some() {
            return Ok(());
        }
        call.result = Some(result);
        frame.queue(ModeEffect::End(result));
        Ok(())
    }

    /// Records `values` as what player `player_slot` chose of `choice`.
    fn choose(
        ctx: &Ctx,
        player_slot: PlayerSlot,
        choice: ChoiceId,
        values: &[ScriptValue],
    ) -> Checked<()> {
        let book = ctx.mode_spec_or_fail()?;
        let choice = book.choices.get(choice);
        if values.len() != choice.count() {
            return Err(ModeRefusal::ChoiceCount.fail().into());
        }
        let mut offers = Vec::with_capacity(values.len());
        for value in values {
            let offer = value
                .clone()
                .into_text()
                .and_then(|id| book.roster.offer_named(choice, id.as_str()))
                .ok_or_else(|| ModeRefusal::UnknownChoiceValue.fail())?;
            if offers.contains(&offer) {
                return Err(ModeRefusal::RepeatedChoiceValue.fail().into());
            }
            offers.push(offer);
        }
        let mut frame = ctx.write()?;
        let call = ModeCall::of_mut(&mut frame);
        if !call.holds_mode() {
            return Err(ModeRefusal::RulesScript.fail().into());
        }
        let taken = |&offer| {
            call.choices
                .is_taken(&book.choices, player_slot, choice, offer)
        };
        if choice.unique && offers.iter().any(taken) {
            return Err(ModeRefusal::ChoiceTaken.fail().into());
        }
        call.choices
            .choose(&book.choices, player_slot, choice, &offers);
        Ok(())
    }

    /// The values player `player_slot` chose of `choice`, in order, empty before the player chose.
    fn chosen(ctx: &Ctx, player_slot: PlayerSlot, choice: ChoiceId) -> Checked<ScriptList> {
        let book = ctx.mode_spec_or_fail()?;
        let choice = book.choices.get(choice);
        let frame = ctx.frame();
        let Some(values) = ModeCall::of(&frame)
            .choices
            .chosen(&book.choices, player_slot, choice)
        else {
            return Ok(ScriptList::default());
        };
        Ok(values
            .map(|offer| ScriptValue::of(ScriptText::from(book.roster.id(choice, offer))))
            .collect())
    }

    /// The values `choice` offers, in order.
    fn offers(ctx: &Ctx, choice: ChoiceId) -> Checked<ScriptList> {
        let book = ctx.mode_spec_or_fail()?;
        let choice = book.choices.get(choice);
        Ok(book
            .roster
            .ids(choice)
            .map(|id| ScriptValue::of(ScriptText::from(id)))
            .collect())
    }

    /// Whether player `player_slot` may choose `value` of `choice`: it offers the value, and no
    /// other player chose it in a unique choice.
    fn available(
        ctx: &Ctx,
        player_slot: PlayerSlot,
        choice: ChoiceId,
        value: &str,
    ) -> Checked<bool> {
        let book = ctx.mode_spec_or_fail()?;
        let choice = book.choices.get(choice);
        let offer = book
            .roster
            .offer_named(choice, value)
            .ok_or_else(|| ModeRefusal::UnknownChoiceValue.fail())?;
        let taken =
            ModeCall::of(&ctx.frame())
                .choices
                .is_taken(&book.choices, player_slot, choice, offer);
        Ok(!(choice.unique && taken))
    }

    /// `unit_type`, when `book` spawns it.
    fn spawnable(book: &ModeSpec, unit_type: UnitType) -> Checked<UnitType> {
        if !book.spawns(unit_type) {
            return Err(ApiError::Unknown(UnitType::NAMES).fail().into());
        }
        Ok(unit_type)
    }

    /// Queues `spawn`: the new unit, with the id the call takes for it.
    fn spawn_unit(ctx: &Ctx, spawn: ScriptSpawn) -> Checked<Unit> {
        let ScriptSpawn {
            unit_type,
            team,
            position,
            owner,
            angle,
        } = spawn;
        let book = ctx.mode_spec_or_fail()?;
        if !ctx.view().bounds().contains(position) {
            return Err(ModeRefusal::OutOfBounds.fail().into());
        }
        let unit_type = Self::spawnable(&book, unit_type)?;
        let body = book.body(unit_type).map(|form| form.at(angle));
        if let Some(body) = body {
            let ask = RoomAsk {
                position,
                shape: body.shape(),
                layer: body.layer(),
                gap: Num::ZERO,
                walker: book.walker(unit_type),
            };
            let room = {
                let frame = ctx.frame();
                NavigationColumn::room_for(ctx.view(), ask, &ModeCall::of(&frame).bodies)
            };
            if !room {
                return Err(ModeRefusal::NoRoom.fail().into());
            }
        }
        if owner.is_some_and(|slot| !book.teams.fields(slot, team)) {
            return Err(ModeRefusal::PlayerOffTeam.fail().into());
        }
        let id = ctx.write()?.take_id();
        if let Some(body) = body {
            let spawning = SpawningBody {
                body: Placed::new(position, body.shape()),
                layer: body.layer(),
                walks: book.walks(unit_type),
            };
            ModeCall::of_mut(&mut *ctx.write()?).bodies.push(spawning);
        }
        let spawn = SpawnAt {
            id,
            unit_type,
            side: Allegiance { team, owner },
            position,
            angle,
            variation: None,
        };
        ctx.queue(ModeEffect::SpawnUnit {
            at: spawn,
            grants: Vec::new(),
        })?;
        Ok(Unit::created(id, unit_type, ctx.view().clone()))
    }

    /// The nearest point of `grid` to its position where a unit of `unit_type` facing `angle`
    /// degrees has room, its gap clear of each body and wall, as `spawn_unit` then spawns it
    /// there; `()` with none. A unit with no body takes the room of a point.
    fn room_near(
        ctx: &Ctx,
        unit_type: UnitType,
        grid: GridAsk,
        angle: Num,
    ) -> Checked<ScriptValue> {
        let GridAsk {
            position,
            gap,
            steps,
        } = grid;
        let book = ctx.mode_spec_or_fail()?;
        let unit_type = Self::spawnable(&book, unit_type)?;
        let reach = u32::try_from(steps)
            .ok()
            .and_then(|steps| GridReach::new(gap, steps).ok())
            .ok_or_else(|| ModeRefusal::RoomSearch.fail())?;
        let body = book.body(unit_type).map(|form| form.at(angle));
        let search = RoomSearch {
            grid: GridSearch { position, reach },
            shape: Body::shape_of(body.as_ref()),
            layer: Body::layer_of(body.as_ref()),
            walker: book.walker(unit_type),
        };
        let frame = ctx.frame();
        let call = ModeCall::of(&frame);
        let order = &call.search_order;
        let found = NavigationColumn::room_near(ctx.view(), order, search, &call.bodies);
        Ok(found.map_or(ScriptValue::UNIT, ScriptValue::of))
    }

    /// The first point of `rings` about `position` where a unit of `unit_type` has room, as
    /// `spawn_unit` then spawns it there, its rings started at an angle drawn on the call's
    /// sequence, as `findPositionAround` draws its start; `()` with none. A unit with no body
    /// takes the room of a point (09-zero-hour.md, A start is turned and ringed).
    fn room_around(
        ctx: &Ctx,
        unit_type: UnitType,
        position: Vec3,
        rings: Rings,
    ) -> Checked<ScriptValue> {
        let book = ctx.mode_spec_or_fail()?;
        let unit_type = Self::spawnable(&book, unit_type)?;
        let body = book.body(unit_type).map(|form| form.at(Num::ZERO));
        let (shape, layer) = (Body::shape_of(body.as_ref()), Body::layer_of(body.as_ref()));
        let walker = book.walker(unit_type);
        let start = {
            let mut frame = ctx.write()?;
            let draws = frame
                .extension_mut::<ScriptCall>()
                .expect("every match with scripts draws");
            draws
                .fraction()
                .checked_mul_int(360)
                .expect("a fraction below 1 of a turn")
        };
        let search = RingSearch {
            center: position,
            rings,
            start,
        };
        let frame = ctx.frame();
        let bodies = &ModeCall::of(&frame).bodies;
        let found = search.first(|position| {
            let ask = RoomAsk {
                position,
                shape,
                layer,
                gap: Num::ZERO,
                walker,
            };
            NavigationColumn::room_for(ctx.view(), ask, bodies)
        });
        Ok(found.map_or(ScriptValue::UNIT, ScriptValue::of))
    }

    /// Queues the actions `ids` into the slot kind `kind` of `id`, which has `slots` slots
    /// before the grants of the batch's calls and this call's: with the spawn of a unit the call
    /// spawns, so it spawns with them, or on its own for a unit that stands.
    fn grant(
        ctx: &Ctx,
        id: StableId,
        slots: usize,
        kind: SlotKind,
        ids: &[ScriptValue],
    ) -> Checked<()> {
        let book = ctx.mode_spec_or_fail()?;
        let view = ctx.view();
        if ActionsColumn::kind_ranks(view, kind) != book.loadout_ranks {
            return Err(ModeRefusal::SlotKindRanks.fail().into());
        }
        let rank = ActionsColumn::first_rank(view, kind);
        let abilities = ids
            .iter()
            .map(|name| {
                let name = name.clone().into_text();
                name.and_then(|name| book.roster.loadout_ability_named(name.as_str()))
                    .ok_or_else(|| ApiError::Unknown(ActionId::NAMES).fail().into())
            })
            .collect::<Checked<Vec<_>>>()?;
        let mut frame = ctx.write()?;
        let applied = ModeCall::of(&frame).granted_to(id);
        let queued: usize = frame
            .queued::<ModeEffect>()
            .map(|effect| match effect {
                ModeEffect::Grant { id: granted, grant } if *granted == id => grant.abilities.len(),
                ModeEffect::SpawnUnit { at, grants } if at.id == id => {
                    grants.iter().map(|grant| grant.abilities.len()).sum()
                }
                _ => 0,
            })
            .sum();
        if slots + applied + queued + abilities.len() > ActionSlots::LIMIT {
            return Err(ModeRefusal::TooManySlots.fail().into());
        }
        let grant = SlotGrant {
            kind,
            rank,
            abilities,
        };
        let spawn = frame
            .queued_mut::<ModeEffect>()
            .find_map(|effect| match effect {
                ModeEffect::SpawnUnit { at, grants } if at.id == id => Some(grants),
                _ => None,
            });
        match spawn {
            Some(grants) => grants.push(grant),
            None => frame.queue(ModeEffect::Grant { id, grant }),
        }
        Ok(())
    }

    /// Queues a spawn group of `team`, of `types`, on `path` from its end `from`, each unit with
    /// the id the call takes for it.
    fn spawn_group(
        ctx: &Ctx,
        team: Team,
        path: PathId,
        from: PathEnd,
        types: &[ScriptValue],
    ) -> Checked<()> {
        let book = ctx.mode_spec_or_fail()?;
        let types = types
            .iter()
            .map(|name| {
                let name = name.clone().into_text();
                let name = name.ok_or_else(|| ApiError::Unknown(UnitType::NAMES).fail())?;
                Self::spawnable(&book, UnitType::take_text(name, &ArgCtx::Ctx(ctx))?)
            })
            .collect::<Checked<Vec<UnitType>>>()?;
        let mut frame = ctx.write()?;
        let units = types
            .into_iter()
            .map(|unit_type| GroupUnit {
                unit_type,
                id: frame.take_id(),
            })
            .collect();
        frame.queue(ModeEffect::SpawnGroup(SpawnGroup {
            team,
            path,
            from,
            units,
        }));
        Ok(())
    }

    /// Sets the timer `name` of the call's script, due `ms` after the call, rounded up to whole
    /// ticks, at least one, and each `ms` after when `repeat` says so, in place of the one of its
    /// name the script holds; a timer of a new name with `Timers::MOST` held fails the call
    /// (03-game-scripting.md, A timer's name is one timer of its script).
    fn timer(
        ctx: &Ctx,
        name: TimerId,
        ms: ScriptTicks,
        repeat: Repeat,
        data: &ScriptValue,
    ) -> Checked<()> {
        let ticks = ms.get();
        let data = Self::timer_data(data).map_err(ApiError::fail)?;
        let mut frame = ctx.write()?;
        let call = ModeCall::of_mut(&mut frame);
        if !call.timers.fits(name) {
            return Err(ModeRefusal::TooManyTimers.fail().into());
        }
        call.timers.set(name);
        let script = call.listed();
        frame.queue(ModeEffect::Timer(TimerStart {
            script,
            name,
            after: ticks,
            every: (repeat == Repeat::Every).then_some(ticks),
            data,
        }));
        Ok(())
    }

    /// `volume` as a volume; one below 0 fails the call.
    fn volume(volume: Num) -> Checked<Num> {
        if volume < Num::ZERO {
            return Err(ModeRefusal::NegativeVolume.fail().into());
        }
        Ok(volume)
    }

    /// Queues the piece `music`, silence for none, from the call's tick: `fall_ms` the fall of the
    /// music before it, then its rise.
    fn music(ctx: &Ctx, music: Option<ModeMusicId>, [fall_ms, rise_ms]: [i64; 2]) -> Checked<()> {
        let rate = ctx.view().rate();
        let ticks = |ms: i64| {
            let ms = u64::try_from(ms).map_err(|_| ModeRefusal::NegativeFade.fail());
            ms.map(|ms| rate.window(ms))
        };
        let [rise, fall] = [ticks(rise_ms)?, ticks(fall_ms)?];
        let since = ctx.frame().running().now;
        ctx.queue(ModeEffect::Music(MatchMusic {
            music,
            since,
            rise,
            fall,
        }))
    }

    /// Queues the fade of `blend` that `fade` reads as, from the call's tick; a table that is no
    /// fade, of a level outside 0 to 1, or of a phase past `u32::MAX` ticks fails the call.
    fn fade(ctx: &Ctx, blend: FadeBlend, fade: ScriptMap) -> Checked<()> {
        let refused = || ModeRefusal::NotAFade.fail();
        let table = TomlValue::try_of(&ScriptValue::of(fade))
            .ok()
            .and_then(|value| value.read::<FadeTable>().ok())
            .ok_or_else(refused)?;
        let levels = Num::ZERO..=Num::ONE;
        if !(levels.contains(&table.from) && levels.contains(&table.to)) {
            return Err(refused().into());
        }
        let rate = ctx.view().rate();
        let ticks = |ms: u64| u32::try_from(rate.window(ms).get()).map_err(|_| refused());
        let start = ctx.frame().running().now;
        ctx.queue(ModeEffect::Fade(MatchFade {
            blend,
            from: table.from,
            to: table.to,
            rise: ticks(table.rise_ms)?,
            hold: ticks(table.hold_ms)?,
            fall: ticks(table.fall_ms)?,
            start,
        }))
    }

    /// Queues the change of the camera that `change` reads as; a table that is none fails the call.
    fn move_camera(ctx: &Ctx, change: ScriptMap) -> Checked<()> {
        let change = TomlValue::try_of(&ScriptValue::of(change))
            .ok()
            .and_then(|value| value.read::<CameraTable>().ok())
            .and_then(|table| table.change(ctx.view().rate()))
            .ok_or_else(|| ModeRefusal::NotACamera.fail())?;
        ctx.queue(ModeEffect::Camera(change))
    }

    /// Queues a shake of `strength`, 0 or more, at `at` or wherever each player looks; one of 0
    /// shakes nothing.
    fn shake(ctx: &Ctx, strength: Num, at: Option<Vec3>) -> Checked<()> {
        if strength < Num::ZERO {
            return Err(ModeRefusal::NoShake.fail().into());
        }
        if strength == Num::ZERO {
            return Ok(());
        }
        ctx.queue(ModeEffect::Cue(Cue::Shake { strength, at }))
    }

    /// Queues the tremor at `at` that `tremor` reads as; one of a radius, of degrees or of a time of
    /// 0 turns nothing, and a table that is none, or of a radius or degrees below 0, fails the call.
    fn tremble(ctx: &Ctx, at: ScriptPosition, tremor: ScriptMap) -> Checked<()> {
        let table = TomlValue::try_of(&ScriptValue::of(tremor))
            .ok()
            .and_then(|value| value.read::<TremorTable>().ok())
            .filter(|table| table.radius >= Num::ZERO && table.degrees >= Num::ZERO)
            .ok_or_else(|| ModeRefusal::NotATremor.fail())?;
        let lasts = ctx.view().rate().window(table.ms);
        if table.radius == Num::ZERO || table.degrees == Num::ZERO || lasts == Ticks::ZERO {
            return Ok(());
        }
        ctx.queue(ModeEffect::Cue(Cue::Tremor(CueTremor {
            at: at.get(),
            radius: table.radius,
            degrees: table.degrees,
            lasts,
        })))
    }

    /// Queues the change of the stage that `change` reads as; a table that is none fails the call.
    fn set_stage(ctx: &Ctx, change: ScriptMap) -> Checked<()> {
        let change = TomlValue::try_of(&ScriptValue::of(change))
            .ok()
            .and_then(|value| value.read::<StageChange>().ok())
            .filter(|change| change.is_valid())
            .ok_or_else(|| ModeRefusal::NotAStage.fail())?;
        ctx.queue(ModeEffect::Stage(change))
    }

    /// Queues the times of the wrecks thrown from now on; a time below 0 fails the call.
    fn set_wreck_times(ctx: &Ctx, stay_ms: i64, sink_ms: i64) -> Checked<()> {
        let rate = ctx.view().rate();
        let window = |ms: i64| {
            let ms = u64::try_from(ms).map_err(|_| ModeRefusal::NegativeWreckTime.fail());
            ms.map(|ms| rate.window(ms))
        };
        let times = WreckTimes {
            stay: window(stay_ms)?,
            sink: window(sink_ms)?,
        };
        ctx.queue(ModeEffect::Wrecks(Some(times)))
    }

    /// Queues the play area between `corner` and `opposite`; a rectangle of no area, or one past
    /// the map's bounds, fails the call.
    fn set_play_area(ctx: &Ctx, corner: Vec3, opposite: Vec3) -> Checked<()> {
        let area = Bounds::new(
            [corner.x.min(opposite.x), corner.z.min(opposite.z)],
            [corner.x.max(opposite.x), corner.z.max(opposite.z)],
        );
        let area = area
            .filter(|&area| ctx.view().bounds().encloses(area))
            .ok_or_else(|| ModeRefusal::NotAPlayArea.fail())?;
        ctx.queue(ModeEffect::PlayArea(area))
    }

    /// Queues a change of how team `a` regards team `b`, two of the mode's.
    fn set_relation(ctx: &Ctx, a: Team, b: Team, relation: Relation) -> Checked<()> {
        if a == b {
            return Err(ModeRefusal::SelfRelation.fail().into());
        }
        ctx.queue(ModeEffect::SetRelation { a, b, relation })
    }

    /// Whether a player or a bot held `player_slot` as the match started.
    fn is_held(ctx: &Ctx, player_slot: PlayerSlot) -> bool {
        let frame = ctx.frame();
        let players = frame
            .extension::<PlayersCall>()
            .expect("every call holds the players'");
        players.is_held(player_slot) == Some(true)
    }

    /// Whether a bot plays `player_slot`: one held it as the match started, and no player took it.
    fn is_bot(ctx: &Ctx, player_slot: PlayerSlot) -> bool {
        let frame = ctx.frame();
        let players = frame
            .extension::<PlayersCall>()
            .expect("every call holds the players'");
        players.is_bot(player_slot) == Some(true)
    }

    /// The living units of player `player_slot` that the view's viewer sees, by stable id.
    fn units_of(ctx: &Ctx, player_slot: PlayerSlot) -> ScriptList {
        ctx.view()
            .units_where(|row| row.alive && row.owner == Some(player_slot))
    }

    /// Queues whether `tally` counts; a tally of gains, which the player's resources total, fails
    /// the call (04-capabilities/games.md, A mode pauses a tally).
    fn set_tally_counting(ctx: &Ctx, tally: TallyId, counting: bool) -> Checked<()> {
        if ctx.mode_spec_or_fail()?.gains.contains(&tally) {
            return Err(ModeRefusal::TallyOfGains.fail().into());
        }
        ctx.queue(ModeEffect::SetTallyCounting { tally, counting })
    }

    /// Queues player `player_slot` held out of play, or no more.
    fn set_out(ctx: &Ctx, player_slot: PlayerSlot, out: bool) -> Checked<()> {
        ctx.queue(ModeEffect::SetOut { player_slot, out })
    }

    /// Marks player `player_slot` as one the mode plays (03-game-scripting.md, The mode reads what
    /// a player it plays may start).
    fn play_player(ctx: &Ctx, player_slot: PlayerSlot) -> Checked<()> {
        ctx.queue(ModeEffect::Play { player_slot })
    }

    /// Sets player `player_slot`'s bounty share, the text `share` of a share from 0 to 1; text of
    /// another, or a mode of no `[bounty]`, fails the call (04-capabilities/games.md, A bounty's
    /// share is exact).
    fn set_bounty_share(ctx: &Ctx, player_slot: PlayerSlot, share: &str) -> Checked<()> {
        let share: Share = (share.parse()).map_err(|_| ModeRefusal::NotAShare.fail())?;
        if !ctx.mode_spec_or_fail()?.bounty {
            return Err(ModeRefusal::NoBounty.fail().into());
        }
        ctx.queue(ModeEffect::SetBountyShare { player_slot, share })
    }

    /// The `Player` handle's reads of what the mode keeps: its team, its units, its player slot,
    /// its play and its resources.
    fn register_player(api: &mut ApiBuilder<'_>) {
        let owner = ApiHolder::of::<PlayerHandle>();
        let field = |name, description| MemberDecl::field(owner, name, description);
        api.bind(
            field("team", "its team's name"),
            |ctx: &Ctx, player: &mut PlayerHandle| -> Checked<IdName<Team>> {
                let book = ctx.mode_spec_or_fail()?;
                let team = book.teams.of(player.player_slot());
                let team = team.expect("a player of the session has a team");
                Ok(ctx.view().names().name(team))
            },
        )
        .bind(
            field(
                "state",
                "its script state, by name, as the mode's `[player_state]` declares it, which a call may write and read back",
            ),
            |player: &mut PlayerHandle| PlayerStateAccess(player.player_slot()),
        )
        .bind(
            field("units", "the living units it owns, by stable id"),
            |ctx: &Ctx, player: &mut PlayerHandle| Self::units_of(ctx, player.player_slot()),
        )
        .bind(
            field(
                "is_held",
                "whether a player or a bot held its slot as the match started",
            ),
            |ctx: &Ctx, player: &mut PlayerHandle| Self::is_held(ctx, player.player_slot()),
        )
        .bind(
            field(
                "is_bot",
                "whether a bot plays its slot: one held it as the match started, and no player \
                 took it since",
            ),
            |ctx: &Ctx, player: &mut PlayerHandle| Self::is_bot(ctx, player.player_slot()),
        )
        .bind(
            field(
                "is_out",
                "whether it is out of play, as the last tick's end derived it",
            ),
            |ctx: &Ctx, player: &mut PlayerHandle| {
                let frame = ctx.frame();
                let players = frame.extension::<PlayersCall>();
                let out = players.and_then(|players| players.is_out(player.player_slot()));
                out.expect("a call holds each player of the session")
            },
        )
        .method(
            MemberDecl::method(
                owner,
                "resource",
                &[&["name"]],
                "the amount of the player resource `name` it holds, with the call's changes",
            ),
            |ctx: &Ctx, player: PlayerSlot, resource: ResourceId| {
                ctx.view().admit_player(player, DataKind::Resources)?;
                let frame = ctx.frame();
                let players = frame
                    .extension::<PlayersCall>()
                    .expect("every call holds the players'");
                let resources = players
                    .resources(player)
                    .expect("a mode that names a resource keeps each player's resources");
                Ok(resources.amount(resource))
            },
        );
    }

    /// Takes `amount` of `resource` from player `player_slot`'s; a negative amount, or more than
    /// the player holds, fails the call.
    fn take_resource(
        ctx: &Ctx,
        player_slot: PlayerSlot,
        resource: ResourceId,
        amount: i64,
    ) -> Checked<()> {
        if amount < 0 {
            return Err(ModeRefusal::NegativeAmount.fail().into());
        }
        let mut frame = ctx.write()?;
        let resources = Self::resources_mut(&mut frame, player_slot);
        if resources.amount(resource) < amount {
            return Err(ModeRefusal::ResourceShort.fail().into());
        }
        resources.pay(&[ResourceAmount { resource, amount }]);
        Ok(())
    }

    /// Sets player `player_slot`'s `resource` to `amount`; a negative amount fails the call.
    fn set_resource(
        ctx: &Ctx,
        player_slot: PlayerSlot,
        resource: ResourceId,
        amount: i64,
    ) -> Checked<()> {
        if amount < 0 {
            return Err(ModeRefusal::NegativeAmount.fail().into());
        }
        let mut frame = ctx.write()?;
        Self::resources_mut(&mut frame, player_slot).set(resource, amount);
        Ok(())
    }

    /// Player `player_slot`'s resources, for the call to change.
    pub(crate) fn resources_mut(
        frame: &mut Frame,
        player_slot: PlayerSlot,
    ) -> &mut PlayerResources {
        frame
            .extension_mut::<PlayersCall>()
            .expect("every call holds the players'")
            .resources_mut(player_slot)
            .expect("a mode that names a resource keeps each player's resources")
    }

    /// Timer data as state holds it: `None` for `()`, or the value of the first type that takes
    /// it.
    fn timer_data(data: &ScriptValue) -> Result<Option<StateValue>, ApiError> {
        if data.is_unit() {
            return Ok(None);
        }
        StateType::timer_order()
            .find_map(|kind| StateValue::of_kind(kind, data))
            .map(Some)
            .ok_or_else(|| ModeRefusal::TimerData.refused())
    }
}

impl ScriptHandle for StateAccess {
    const NAME: &'static str = "ModeState";
    const TITLE: &'static str = "The mode's state";
    const HOLDS: HandleHolds = HandleHolds::Call;
}
