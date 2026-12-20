use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::csf::string_table::StringTable;
use crate::zero_hour::format::ini::ai_data_ini::AiDataIni;
use crate::zero_hour::format::ini::animation_2d_ini::Animation2DIni;
use crate::zero_hour::format::ini::armor_ini::ArmorIni;
use crate::zero_hour::format::ini::audio_ini::AudioIni;
use crate::zero_hour::format::ini::campaign_ini::CampaignIni;
use crate::zero_hour::format::ini::challenge_ini::ChallengeIni;
use crate::zero_hour::format::ini::command_button_ini::CommandButtonIni;
use crate::zero_hour::format::ini::command_map_ini::CommandMapIni;
use crate::zero_hour::format::ini::command_set_ini::CommandSetIni;
use crate::zero_hour::format::ini::control_bar_scheme_ini::ControlBarSchemeIni;
use crate::zero_hour::format::ini::creation_list_ini::CreationListIni;
use crate::zero_hour::format::ini::eva_ini::EvaIni;
use crate::zero_hour::format::ini::fx_list_ini::FxListIni;
use crate::zero_hour::format::ini::game_data_ini::GameDataIni;
use crate::zero_hour::format::ini::in_game_ui_ini::InGameUiIni;
use crate::zero_hour::format::ini::language_ini::LanguageIni;
use crate::zero_hour::format::ini::locomotor_ini::LocomotorIni;
use crate::zero_hour::format::ini::mapped_image_ini::MappedImageIni;
use crate::zero_hour::format::ini::mouse_ini::MouseIni;
use crate::zero_hour::format::ini::multiplayer_ini::MultiplayerIni;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::{ObjectFiles, ObjectIni};
use crate::zero_hour::format::ini::particle_system_ini::ParticleSystemIni;
use crate::zero_hour::format::ini::player_template_ini::PlayerTemplateIni;
use crate::zero_hour::format::ini::rank_ini::RankIni;
use crate::zero_hour::format::ini::roads_ini::RoadsIni;
use crate::zero_hour::format::ini::science_ini::ScienceIni;
use crate::zero_hour::format::ini::special_power_ini::SpecialPowerIni;
use crate::zero_hour::format::ini::terrain_ini::TerrainIni;
use crate::zero_hour::format::ini::upgrade_ini::UpgradeIni;
use crate::zero_hour::format::ini::water_ini::WaterIni;
use crate::zero_hour::format::ini::weapon_ini::WeaponIni;
use crate::zero_hour::format::ini::weather_ini::WeatherIni;
use crate::zero_hour::format::map::skirmish_scripts::SkirmishScripts;
use crate::zero_hour::install::Install;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::rules::bar_layouts::BarLayouts;
use crate::zero_hour::rules::end_layouts::EndLayouts;
use crate::zero_hour::rules::poison_profile::PoisonProfile;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::shell_layouts::ShellLayouts;
use crate::zero_hour::rules::variation_import::VariationImport;

/// The install's game data as the game parses it, read once before any stage converts: each kind
/// of its INI files, its string table and the window layouts of a match's end, which the import's
/// stages read and none writes.
#[derive(Debug, Default)]
pub(crate) struct ZeroHourRules {
    pub(crate) terrain: TerrainIni,
    pub(crate) roads: RoadsIni,
    pub(crate) game_data: GameDataIni,
    pub(crate) mouse: MouseIni,
    pub(crate) water: WaterIni,
    pub(crate) weather: WeatherIni,
    pub(crate) command_map: CommandMapIni,
    pub(crate) objects: ObjectIni,
    pub(crate) variations: VariationImport,
    /// How its poisoned objects take their poison, of its objects.
    pub(crate) poison: Option<PoisonProfile>,
    pub(crate) locomotors: LocomotorIni,
    pub(crate) templates: PlayerTemplateIni,
    pub(crate) sets: CommandSetIni,
    pub(crate) buttons: CommandButtonIni,
    pub(crate) schemes: ControlBarSchemeIni,
    pub(crate) images: MappedImageIni,
    pub(crate) animations: Animation2DIni,
    pub(crate) upgrades: UpgradeIni,
    pub(crate) ranks: RankIni,
    pub(crate) sciences: ScienceIni,
    pub(crate) ai: AiDataIni,
    pub(crate) skirmish: SkirmishScripts,
    pub(crate) powers: SpecialPowerIni,
    pub(crate) multiplayer: MultiplayerIni,
    pub(crate) challenge: ChallengeIni,
    pub(crate) campaigns: CampaignIni,
    pub(crate) weapons: WeaponIni,
    pub(crate) armors: ArmorIni,
    pub(crate) particles: ParticleSystemIni,
    pub(crate) effects: FxListIni,
    pub(crate) creation_lists: CreationListIni,
    pub(crate) audio: AudioIni,
    pub(crate) eva: EvaIni,
    pub(crate) strings: StringTable,
    /// The layouts of the match's end; none in a test's rules, which converts no end.
    pub(crate) end_layouts: Option<EndLayouts>,
    /// The layouts of the shell; none in a test's rules, which converts no shell.
    pub(crate) shell_layouts: Option<ShellLayouts>,
    /// The control bar's layouts; none in a test's rules, which converts no control bar.
    pub(crate) control_bar: Option<BarLayouts>,
    /// The `InGameUI` block, of the look of the HUD's messages.
    pub(crate) in_game_ui: InGameUiIni,
    /// The chat's layout; none in a test's rules, which converts no chat.
    pub(crate) chat_layout: Option<ArchiveLayout>,
    /// The diplomacy screen's layout; none in a test's rules, which converts no screen.
    pub(crate) diplomacy_layout: Option<ArchiveLayout>,
    pub(crate) language: LanguageIni,
    pub(crate) names: RulesNames,
}

impl ZeroHourRules {
    /// The object whose unit type one placed by `template` takes: a variation's parent, else its
    /// own (09-zero-hour.md, A chassis converts to the parent of its file).
    pub(crate) fn placed_type<'r>(&'r self, template: &'r IniObject) -> &'r IniObject {
        let variation = self.variations.placed(template);
        variation.map_or(template, |placed| &self.objects[placed.parent])
    }

    /// The rules of `install`; an error for a file that does not read as the game reads it.
    pub(crate) fn read(install: &Install) -> Result<Self, ZeroHourError> {
        // `Crate.ini`'s templates and crate objects load after every object file, as
        // `GameEngine::init` loads them.
        let objects = install.read_inis("Object", ObjectFiles::default(), ObjectFiles::read)?;
        let mut objects = install.read_inis("Crate", objects, ObjectFiles::read)?;
        let mut weapons = install.read_inis("Weapon", WeaponIni::default(), WeaponIni::read)?;
        weapons.add_neutron_blasts(&mut objects);
        weapons.add_uplink_beams(&mut objects);
        let objects = objects.finish();
        weapons.take_death_weapons(&objects);
        let templates = install.read_inis(
            "PlayerTemplate",
            PlayerTemplateIni::default(),
            PlayerTemplateIni::read,
        )?;
        Ok(Self {
            variations: VariationImport::of(&objects),
            poison: PoisonProfile::of(&objects),
            objects,
            terrain: install.read_inis("Terrain", TerrainIni::default(), TerrainIni::read)?,
            roads: install.read_inis("Roads", RoadsIni::default(), RoadsIni::read)?,
            game_data: install.read_inis("GameData", GameDataIni::default(), GameDataIni::read)?,
            mouse: install.read_inis("Mouse", MouseIni::default(), MouseIni::read)?,
            water: install.read_inis("Water", WaterIni::default(), WaterIni::read)?,
            weather: install.read_inis("Weather", WeatherIni::default(), WeatherIni::read)?,
            command_map: Self::command_map(install)?,
            locomotors: install.read_inis(
                "Locomotor",
                LocomotorIni::default(),
                LocomotorIni::read,
            )?,
            control_bar: Some(BarLayouts::read(install, &templates)?),
            in_game_ui: install.read_inis("InGameUI", InGameUiIni::default(), InGameUiIni::read)?,
            chat_layout: Some(ArchiveLayout::read(install, "ingamechat.wnd")?),
            diplomacy_layout: Some(ArchiveLayout::read(install, "diplomacy.wnd")?),
            language: Self::language(install)?,
            templates,
            sets: install.read_inis("CommandSet", CommandSetIni::default(), CommandSetIni::read)?,
            buttons: install.read_inis(
                "CommandButton",
                CommandButtonIni::default(),
                CommandButtonIni::read,
            )?,
            schemes: install.read_inis(
                "ControlBarScheme",
                ControlBarSchemeIni::default(),
                ControlBarSchemeIni::read,
            )?,
            images: Self::images(install)?,
            animations: install.read_inis(
                "Animation2D",
                Animation2DIni::default(),
                Animation2DIni::read,
            )?,
            upgrades: install.read_inis("Upgrade", UpgradeIni::default(), UpgradeIni::read)?,
            ranks: install.read_inis("Rank", RankIni::default(), RankIni::read)?,
            sciences: install.read_inis("Science", ScienceIni::default(), ScienceIni::read)?,
            ai: Self::ai(install)?,
            skirmish: Self::skirmish(install)?,
            powers: install.read_inis(
                "SpecialPower",
                SpecialPowerIni::default(),
                SpecialPowerIni::read,
            )?,
            multiplayer: install.read_inis(
                "Multiplayer",
                MultiplayerIni::default(),
                MultiplayerIni::read,
            )?,
            challenge: install.read_inis(
                "ChallengeMode",
                ChallengeIni::default(),
                ChallengeIni::read,
            )?,
            campaigns: install.read_inis("Campaign", CampaignIni::default(), CampaignIni::read)?,
            weapons,
            armors: install.read_inis("Armor", ArmorIni::default(), ArmorIni::read)?,
            particles: install.read_inis(
                "ParticleSystem",
                ParticleSystemIni::default(),
                ParticleSystemIni::read,
            )?,
            effects: install.read_inis("FXList", FxListIni::default(), FxListIni::read)?,
            creation_lists: install.read_inis(
                "ObjectCreationList",
                CreationListIni::default(),
                CreationListIni::read,
            )?,
            audio: Self::audio(install)?,
            eva: install.read_inis("Eva", EvaIni::default(), EvaIni::read)?,
            strings: Self::string_table(install)?,
            end_layouts: Some(EndLayouts::read(install)?),
            shell_layouts: Some(ShellLayouts::read(install)?),
            names: RulesNames::default(),
        })
    }

    /// The install's mapped images, those of its textures of 512 pixels, then those made by hand,
    /// as `ImageCollection::load` reads them at the game's full detail.
    fn images(install: &Install) -> Result<MappedImageIni, ZeroHourError> {
        let sized = install.read_inis(
            "MappedImages\\TextureSize_512",
            MappedImageIni::default(),
            MappedImageIni::read,
        )?;
        install.read_inis("MappedImages\\HandCreated", sized, MappedImageIni::read)
    }

    /// The install's skill sets, of its default AI data, then its own, as `AI::AI` reads them.
    fn ai(install: &Install) -> Result<AiDataIni, ZeroHourError> {
        let ai = install.read_inis("Default\\AIData", AiDataIni::default(), AiDataIni::read)?;
        install.read_inis("AIData", ai, AiDataIni::read)
    }

    /// The install's skirmish scripts, as `SidesList::prepareForMP_or_Skirmish` reads them.
    fn skirmish(install: &Install) -> Result<SkirmishScripts, ZeroHourError> {
        let bytes = install.read(&ArchivePath::of("Data\\Scripts\\SkirmishScripts.scb"))?;
        SkirmishScripts::read(&bytes).map_err(ZeroHourError::SkirmishScripts)
    }

    /// The install's audio events, of its sound effects, its voices and its speech, its music,
    /// its settings, and its misc audio's, as `AudioManager::init` reads them.
    fn audio(install: &Install) -> Result<AudioIni, ZeroHourError> {
        let audio = install.read_inis("SoundEffects", AudioIni::default(), AudioIni::read)?;
        let audio = install.read_inis("Voice", audio, AudioIni::read)?;
        let audio = install.read_inis("Speech", audio, AudioIni::read)?;
        let audio = install.read_inis("Music", audio, AudioIni::read)?;
        let audio = install.read_inis("AudioSettings", audio, AudioIni::read_settings)?;
        install.read_inis("MiscAudio", audio, AudioIni::read_misc)
    }

    /// The install's key map, of `Data\<language>\CommandMap`'s files, then `Data\INI\CommandMap`'s
    /// over them, and the keys the game gives the events they leave unmapped, as
    /// `GameEngine::init` reads them.
    fn command_map(install: &Install) -> Result<CommandMapIni, ZeroHourError> {
        let language = install.language().ok_or(ZeroHourError::NoLanguage)?;
        let bases = [
            ArchivePath::of(&format!("data\\{language}\\commandmap")),
            ArchivePath::of("data\\ini\\commandmap"),
        ];
        let mut map =
            install.read_ini_files(&bases, CommandMapIni::default(), CommandMapIni::read)?;
        map.generate();
        Ok(map)
    }

    /// The install's language's settings, of `Data\<language>\Language`'s files, as
    /// `GlobalLanguage::init` reads them.
    fn language(install: &Install) -> Result<LanguageIni, ZeroHourError> {
        let language = install.language().ok_or(ZeroHourError::NoLanguage)?;
        let base = ArchivePath::of(&format!("data\\{language}\\language"));
        install.read_ini_files(&[base], LanguageIni::default(), LanguageIni::read)
    }

    /// The install's string table, `Data\<language>\generals.csf`, as the game reads its
    /// language's.
    fn string_table(install: &Install) -> Result<StringTable, ZeroHourError> {
        let language = install.language().ok_or(ZeroHourError::NoLanguage)?;
        let path = ArchivePath::of(&format!("data\\{language}\\generals.csf"));
        let bytes = install.read(&path)?;
        StringTable::read(&bytes).map_err(|error| ZeroHourError::StringTable { path, error })
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use crate::zero_hour::format::ini::object_ini::ObjectIni;
    use crate::zero_hour::rules::poison_profile::PoisonProfile;
    use crate::zero_hour::rules::variation_import::VariationImport;
    use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;

    impl ZeroHourRules {
        /// The rules of `objects` alone, their variations resolved, each other file empty.
        pub(crate) fn of_objects(objects: ObjectIni) -> Self {
            Self {
                variations: VariationImport::of(&objects),
                poison: PoisonProfile::of(&objects),
                objects,
                ..Self::default()
            }
        }

        /// Holds `objects` in place of its own, their variations resolved.
        pub(crate) fn set_objects(&mut self, objects: ObjectIni) {
            self.variations = VariationImport::of(&objects);
            self.poison = PoisonProfile::of(&objects);
            self.objects = objects;
        }
    }
}
