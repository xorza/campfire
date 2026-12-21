//! The client's data files of a package, which the sim never reads, and which only the import, that
//! writes them, and the client, that draws them, depend on: how its camera moves, which keys do
//! what, which units show their bars, how the pointer picks its units, its teams' colors, how its
//! unit types and its maps' client objects look, the effects they play, what its models' materials
//! and animations say past glTF's own, the light its maps are drawn in, their terrain and its
//! ground heights, and the objects of each map the client alone draws.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]

mod action_door;
mod action_look;
mod animation_extras;
mod announcer;
mod beam_look;
mod camera_file;
mod chassis;
mod client_file;
mod client_model;
mod client_objects;
mod client_path;
mod client_unit;
mod client_units;
mod colors_file;
mod condition_test;
mod damage_look;
mod death_fall;
mod death_motion;
mod death_wrecks;
mod die_look;
mod effect_list;
mod effects_file;
mod end_file;
mod error;
mod fire_sound;
mod fog_file;
mod hud_file;
mod keys_file;
mod ktx2_image;
mod layout_file;
mod light_pulse;
mod list_scorch;
mod list_tracer;
mod lobby_menu;
mod map_colors;
mod map_conditions;
mod map_lights;
mod map_preview;
mod map_sky;
mod map_weather;
mod material_extras;
mod model_sink;
mod object_look;
mod options_menu;
mod orbit_look;
mod panel_icon;
mod panel_place;
mod particle_draw;
mod particle_shape;
mod particle_system;
mod particle_wind;
mod perks_file;
mod picking_file;
mod pixel_rect;
mod player_setting;
mod radius_decal;
mod ridden;
mod ride_physics;
mod scorch_marks;
mod score_picks;
mod selecting_file;
mod set_match;
mod settings_file;
mod setup_menu;
mod shake_carry;
mod shell_campaign;
mod shell_file;
mod sound_event;
mod sound_file;
mod span_s;
mod spread;
mod state_animation;
mod state_set;
mod state_system;
mod stream_look;
mod sway_look;
mod terrain_file;
mod texture_format;
mod texture_levels;
mod tire_look;
mod topple_look;
mod track_marks;
mod tread_dust;
mod tread_look;
mod unit_sound;
mod water_surface;
mod way_look;
mod wreck;
mod wreck_ground;

pub use crate::action_door::{ActionDoor, DoorDrive};
pub use crate::action_look::ActionLook;
pub use crate::animation_extras::{AnimationExtras, HiddenFrames};
pub use crate::announcer::{AnnounceWhen, Announcement, Announcer, Whose};
pub use crate::beam_look::{BeamLayer, BeamLook, BeamStrips, BeamTiles};
pub use crate::camera_file::{CameraFile, CameraHeight};
pub use crate::chassis::{
    AirRide, Bounce, Chassis, ChassisRide, Rock, SprungChassis, Suspension, Sway, ThrustChassis,
    WheelRide, Wobble,
};
pub use crate::client_file::{ClientFile, ClientFormat};
pub use crate::client_model::{ClientModel, ClipRounds, ModelScale, ModelTop, NodeUpgrade};
pub use crate::client_objects::{ClientObject, ClientObjects};
pub use crate::client_unit::{
    BarrelFlash, ClientUnit, DeathLook, FireBarrel, FireBone, LookDraw, LookShown, LookState,
    LookTransition, LookVariation, MarkedClips, RadarShown, UnitVoices,
};
pub use crate::client_units::{ClientUnits, ClientUnitsFields};
pub use crate::colors_file::{ColorsFile, PlayerColors};
pub use crate::condition_test::{
    AttackPhase, ConditionTest, DoorStage, LifeShare, OwnCondition, SiteStage, SteerStage,
};
pub use crate::damage_look::{
    DamageLook, DamageStage, NodeSpread, StageEffect, StagePlace, StagePlay, StageWhen, TagWhen,
};
pub use crate::death_fall::{DeathFall, FallStage, GroundDeath, SelfSpin, SpinChange, Spiral};
pub use crate::death_motion::{Collapse, DeathMotion, Shudder};
pub use crate::death_wrecks::DeathWrecks;
pub use crate::die_look::DieLook;
pub use crate::effect_list::{EffectList, ListedSystem};
pub use crate::effects_file::{EffectsFields, EffectsFile};
pub use crate::end_file::{Banners, EndFile, ScoreCell, ScoreRow, ScoreScreen};
pub use crate::error::{
    ClientFileError, ColorsFileError, CrowdedPlace, EffectsError, EmptyUpgrade, EndFileError,
    FogFileError, LayoutError, LobbyMenuError, MapPreviewError, MapWeatherError, NotPositive,
    OptionsMenuError, RadiusDecalError, SettingsFileError, SetupMenuError, ShellFileError,
    SoundFileError, SpanError, SwayLookError, TerrainFileError, TextureLevelsError,
    UntestedCondition,
};
pub use crate::fire_sound::FireSound;
pub use crate::fog_file::{FogFile, FogLevel};
pub use crate::hud_file::attack_mark::AttackMark;
pub use crate::hud_file::beacon_pulse::BeaconPulse;
pub use crate::hud_file::caption_look::CaptionLook;
pub use crate::hud_file::chat_entry::ChatEntry;
pub use crate::hud_file::control_bar::{
    BarTexts, BarWindows, ControlBar, ShortcutBar, ShortcutButton,
};
pub use crate::hud_file::diplomacy_screen::{DiplomacyRow, DiplomacyScreen, PickTexts, StateText};
pub use crate::hud_file::message_lines::MessageLines;
pub use crate::hud_file::minimap::Minimap;
pub use crate::hud_file::panel_grid::{ButtonLook, GridCell, PanelGrid, PlaceOrder};
pub use crate::hud_file::power_bar::{PowerBar, PowerFills};
pub use crate::hud_file::promotion_mark::PromotionMark;
pub use crate::hud_file::radar_mark::{RadarMark, RadarSpin};
pub use crate::hud_file::selection_flash::SelectionFlash;
pub use crate::hud_file::tag_icon::TagIcon;
pub use crate::hud_file::tag_mark::{MarkTint, TagMark};
pub use crate::hud_file::{ButtonProgress, HitMark, HudFile, IdleWorkers, ShownBars};
pub use crate::keys_file::{Chord, ChordLabel, Key, KeyModifiers, KeysFile, Press};
pub use crate::ktx2_image::{ImageShape, Ktx2Image};
pub use crate::layout_file::window_kind::{
    CheckBox, ComboBox, EntryChars, EntryField, ListBox, RadioButton, ScrollBar, Slider,
    SliderBoxes, WindowKind,
};
pub use crate::layout_file::{
    ByState, LayoutFile, LayoutWindow, TextAlign, TextColor, WindowDraw, WindowText,
};
pub use crate::light_pulse::LightPulse;
pub use crate::list_scorch::ListScorch;
pub use crate::list_tracer::ListTracer;
pub use crate::lobby_menu::{LobbyChat, LobbyMenu, LobbyMenuFields, LobbyName, LobbySession};
pub use crate::map_colors::MapColors;
pub use crate::map_conditions::MapConditions;
pub use crate::map_lights::{MapLight, MapLights};
pub use crate::map_preview::MapPreview;
pub use crate::map_sky::MapSky;
pub use crate::map_weather::{MapWeather, MapWeatherFields};
pub use crate::material_extras::{Blend, MaterialExtras, WearerPaint};
pub use crate::model_sink::ModelSink;
pub use crate::object_look::{LookVariant, ObjectLook};
pub use crate::options_menu::{OptionsMenu, OptionsMenuFields, SettingSlider};
pub use crate::orbit_look::OrbitLook;
pub use crate::panel_icon::PanelIcon;
pub use crate::panel_place::{PanelButton, PanelCommand, PanelPlace, PanelPlaces, PanelUpgrade};
pub use crate::particle_draw::ParticleDraw;
pub use crate::particle_shape::{ParticleFacing, ParticleShape};
pub use crate::particle_system::{
    AlphaKey, ColorKey, EmissionVelocity, EmissionVolume, ParticleSystem, SlaveSystem,
};
pub use crate::particle_wind::{ParticleWind, WindTurn};
pub use crate::perks_file::{PerkPage, PerkPlace, PerksFile};
pub use crate::picking_file::{PickingFile, PixelRadius};
pub use crate::pixel_rect::PixelRect;
pub use crate::player_setting::PlayerSetting;
pub use crate::radius_decal::{RadiusDecal, RadiusDecalFields, SizedDecal};
pub use crate::ridden::Ridden;
pub use crate::ride_physics::RidePhysics;
pub use crate::scorch_marks::{ScorchCell, ScorchMarks};
pub use crate::score_picks::{ScorePicks, ScoreSides, SideBackdrop, SideGroup};
pub use crate::selecting_file::SelectingFile;
pub use crate::set_match::SetMatch;
pub use crate::settings_file::SettingsFile;
pub use crate::setup_menu::{
    NamedRow, OptionValues, SetupMap, SetupMapList, SetupMenu, SetupMenuFields, SetupOption,
    SetupPick, SetupPlayer, SetupSeat, SetupSlot, SetupTeams, ValueRow,
};
pub use crate::shake_carry::ShakeCarry;
pub use crate::shell_campaign::ShellCampaign;
pub use crate::shell_file::{MainMenu, MenuAction, MenuButton, ShellFile, ShellScreens};
pub use crate::sound_event::{
    Hearers, SoundClass, SoundCull, SoundEvent, SoundLimit, SoundLoops, SoundPick, SoundRange,
};
pub use crate::sound_file::{Listener, ModeMusic, Music, SoundFile, SoundVolumes, ZoomBoost};
pub use crate::span_s::SpanS;
pub use crate::spread::Spread;
pub use crate::state_animation::{
    AnimationMode, SpeedRange, StartFrame, StateAnimation, StateClip, StatePlay,
};
pub use crate::state_set::StateSet;
pub use crate::state_system::{StateBone, StateSystem, SystemBones};
pub use crate::stream_look::StreamLook;
pub use crate::sway_look::{SwayFrame, SwayLook, SwayLookFields};
pub use crate::terrain_file::{
    BorderWrap, DecalVertex, GroundQuad, Overlay, TerrainDecals, TerrainFile, TerrainFileFields,
    TerrainQuads, TerrainSurface, TerrainTexture, TextureCopy,
};
pub use crate::texture_format::TextureFormat;
pub use crate::texture_levels::TextureLevels;
pub use crate::tire_look::{Axle, Tire, TireLook, WheelSide};
pub use crate::topple_look::ToppleLook;
pub use crate::track_marks::TrackMarks;
pub use crate::tread_dust::{SpeedScale, TreadDust};
pub use crate::tread_look::{TrackLook, TreadLook};
pub use crate::unit_sound::{SoundWhen, UnitSound};
pub use crate::water_surface::{WaterSurface, WaterVertex};
pub use crate::way_look::WayLook;
pub use crate::wreck::{Wreck, WreckLaunch, WreckList, WreckSink};
pub use crate::wreck_ground::WreckGround;
