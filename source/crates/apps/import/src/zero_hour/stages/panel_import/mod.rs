use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU8, NonZeroU32};

use campfire_client_files::{
    ButtonLook, EmptyUpgrade, Key, PanelButton, PanelCommand, PanelGrid, PanelIcon, PanelPlace,
    PanelPlaces, PanelUpgrade, PixelRect, PlaceOrder, RadiusDecal, RadiusDecalFields, SizedDecal,
    TagIcon,
};
use campfire_common::DeclaredName;
use campfire_math::{Distance, Num};
use campfire_values::TextId;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::csf::string_table::StringTable;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::animation_2d_ini::{Anim2dMode, IniAnimation};
use crate::zero_hour::format::ini::command_button_ini::{ButtonCommand, CommandButton};
use crate::zero_hour::format::ini::control_bar_scheme_ini::{ControlBarSchemeIni, DEFAULT_CLOCK};
use crate::zero_hour::format::ini::ini_decal::{DecalSeen, DecalStyle, IniDecal};
use crate::zero_hour::format::ini::mapped_image_ini::MappedImageIni;
use crate::zero_hour::format::ini::radius_cursor_type::RadiusCursorType;
use crate::zero_hour::format::ini::special_power_ini::SpecialPowerIni;
use crate::zero_hour::install::game_path;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::image_miss::ImageMiss;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::panel_drop_cause::PanelDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::types::text_pattern::TextPattern;

/// The buttons of the install's command sets as its producers' panels place them
/// (02-engine-core.md, A look places its buttons): each producer's places, the places of each
/// panel its upgrades put in their stead (02-engine-core.md, An upgrade swaps a look's panel), the
/// face of each action and command a button gives, the first button's, and the action each
/// producer's own buttons made; what it drops of them it writes to the losses.
#[derive(Debug, Default)]
pub(crate) struct PanelButtons {
    pub(crate) places: BTreeMap<TypeName, Vec<PanelPlace>>,
    pub(crate) upgraded: BTreeMap<TypeName, Vec<PanelUpgrade>>,
    pub(crate) actions: BTreeMap<DeclaredName, ButtonFace>,
    pub(crate) commands: BTreeMap<PanelCommand, ButtonFace>,
    made: BTreeMap<(TypeName, String), DeclaredName>,
}

/// What a button shows: its name, for what it loses, its mapped image's name, its key, the
/// cursor that aims it, of its power's size, none for a button of no power's cursor, and the
/// text of its description, none for a button of none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ButtonFace {
    pub(crate) button: String,
    pub(crate) image: Option<String>,
    pub(crate) key: Option<Key>,
    pub(crate) cursor: Option<FaceCursor>,
    pub(crate) description: Option<String>,
}

/// The cursor a button aims by: its type, and the power whose `RadiusCursorRadius` sizes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FaceCursor {
    pub(crate) kind: RadiusCursorType,
    pub(crate) power: String,
}

/// The cursor that aims an action: its type, whose decal it draws, and its radius.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PowerCursor {
    pub(crate) kind: RadiusCursorType,
    pub(crate) radius: Distance,
}

/// The panel the client draws of the buttons: each action's icon, key and description, the decal
/// of the cursor that aims each action whose button's power sizes one, the grid, its commands'
/// icons, keys and descriptions, the descriptions' texts by their messages, and the atlases its
/// icons draw from, each once, to convert.
#[derive(Debug, Default)]
pub(crate) struct PanelImport {
    pub(crate) actions: BTreeMap<DeclaredName, ButtonLook>,
    pub(crate) texts: BTreeMap<String, TextPattern>,
    pub(crate) cursors: BTreeMap<DeclaredName, SizedDecal>,
    pub(crate) grid: PanelGrid,
    pub(crate) textures: BTreeSet<ArchivePath>,
    /// The icons of a veteran, an elite and a heroic unit, as `Drawable` draws `SCVeter1` to
    /// `SCVeter3`, none when one of them draws from no texture (02-engine-core.md, A level shows
    /// its icon).
    pub(crate) level_icons: Vec<PanelIcon>,
    /// The tiles of the power bar's fill, of power enough, near and short, and its needle, as
    /// `W3DPowerDraw` draws `PowerPointG`, `PowerPointY`, `PowerPointR` and `PowerBarSlider`, none
    /// when one of them draws from no texture (02-engine-core.md, The panel shows the power bar).
    pub(crate) power_icons: Vec<PanelIcon>,
}

/// The 2D animation a disabled unit shows over its bars, `TheDrawableIconNames[ICON_DISABLED]`.
pub(crate) const DISABLED_ANIMATION: &str = "Disabled";

/// The images of a veteran's, an elite's and a heroic unit's icon, `Drawable::s_veterancyImage`.
const LEVEL_IMAGES: [&str; 3] = ["SCVeter1", "SCVeter2", "SCVeter3"];

/// The images of the power bar's tiles of power enough, near and short, and of its needle.
const POWER_IMAGES: [&str; 4] = [
    "PowerPointG",
    "PowerPointY",
    "PowerPointR",
    "PowerBarSlider",
];

impl PanelButtons {
    /// The last place the game's control bar draws, as `ControlBar.wnd` lays 14 windows; places
    /// 15 to 18 are its scripts' (`MAX_COMMANDS_PER_SET`).
    pub(crate) const PLACES: u8 = 14;

    /// Places at `place` of `producer`'s panel the button `name`, `button`, which made `action`,
    /// none for a button the import does not convert, as `placed` places it.
    pub(crate) fn place(
        &mut self,
        losses: &mut LossLog,
        strings: &StringTable,
        producer: &TypeName,
        (place, name): (u8, &str),
        button: &CommandButton,
        action: Option<DeclaredName>,
    ) {
        if let Some(action) = &action {
            self.made
                .insert((producer.clone(), name.to_owned()), action.clone());
        }
        if let Some(placed) = self.placed(losses, strings, (place, name), button, action) {
            self.places
                .entry(producer.clone())
                .or_default()
                .push(placed);
        }
    }

    /// The cursor that aims each action whose button's cursor sizes by its power, of that
    /// power's `RadiusCursorRadius` in `powers`, as `InGameUI::setRadiusCursor` sizes it
    /// (02-engine-core.md, An aimed action shows its radius); none for a power of none past 0, as
    /// it draws none, or of one no number holds, written to `losses`.
    pub(crate) fn cursors(
        &self,
        powers: &SpecialPowerIni,
        losses: &mut LossLog,
    ) -> BTreeMap<DeclaredName, PowerCursor> {
        let mut cursors = BTreeMap::new();
        for (action, face) in &self.actions {
            let Some((cursor, power)) = (face.cursor.as_ref())
                .and_then(|cursor| Some((cursor, powers.named(&cursor.power)?)))
            else {
                continue;
            };
            let Ok(radius) = game_float::to_num(power.cursor_radius) else {
                losses.drop(Dropped::of(&face.button, PanelDropCause::CursorRadius));
                continue;
            };
            if radius > Num::ZERO {
                let radius = Distance::new(radius).expect("a radius past 0");
                let kind = cursor.kind;
                cursors.insert(action.clone(), PowerCursor { kind, radius });
            }
        }
        cursors
    }

    /// Each producer whose buttons made an action of the button `name`, with the action, by the
    /// producer's name.
    pub(crate) fn made_by<'s>(
        &'s self,
        name: &'s str,
    ) -> impl Iterator<Item = (&'s TypeName, &'s DeclaredName)> + 's {
        (self.made.iter())
            .filter(move |((_, button), _)| button == name)
            .map(|((producer, _), action)| (producer, action))
    }

    /// The action `producer`'s buttons made of the button `name`, when they made one.
    pub(crate) fn made_of(&self, producer: &TypeName, name: &str) -> Option<DeclaredName> {
        self.made.get(&(producer.clone(), name.to_owned())).cloned()
    }

    /// The place at `place` of a panel an upgrade of `producer` puts in place of its own of the
    /// button `name`, `button`, which made `action`, as `placed` places it.
    pub(crate) fn upgraded_place(
        &mut self,
        losses: &mut LossLog,
        strings: &StringTable,
        producer: &TypeName,
        (place, name): (u8, &str),
        button: &CommandButton,
        action: Option<DeclaredName>,
    ) -> Option<PanelPlace> {
        if let Some(action) = &action {
            self.made
                .insert((producer.clone(), name.to_owned()), action.clone());
        }
        self.placed(losses, strings, (place, name), button, action)
    }

    /// Gives `producer` the panel `places` that its upgrade of the tag `tag`, of the command set
    /// `set`, puts in place of its own; a panel of no place is dropped, so its own stays.
    pub(crate) fn upgrade(
        &mut self,
        losses: &mut LossLog,
        producer: &TypeName,
        (tag, set): (DeclaredName, &str),
        places: Vec<PanelPlace>,
    ) {
        let places =
            PanelPlaces::try_from(places).expect("a command set gives each place one button");
        match PanelUpgrade::new(tag, places) {
            Ok(panel) => self
                .upgraded
                .entry(producer.clone())
                .or_default()
                .push(panel),
            Err(EmptyUpgrade) => losses.drop(Dropped::of(set, PanelDropCause::EmptySet)),
        }
    }

    /// The button `name`, `button`, which made `action`, at `place` of a panel, its key of its
    /// label in `strings` and its description's text there, its face kept, the first of its
    /// action's or command's, its description's label the table lacks written to `losses`; a
    /// command of an order the engine holds places it; another is dropped, as is a place past the
    /// last.
    fn placed(
        &mut self,
        losses: &mut LossLog,
        strings: &StringTable,
        (place, name): (u8, &str),
        button: &CommandButton,
        action: Option<DeclaredName>,
    ) -> Option<PanelPlace> {
        let command = match button.command {
            ButtonCommand::Sell => Some(PanelCommand::Sell),
            ButtonCommand::Stop => Some(PanelCommand::Stop),
            ButtonCommand::AttackMove => Some(PanelCommand::AttackMove),
            ButtonCommand::SetRallyPoint => Some(PanelCommand::Rally),
            ButtonCommand::ExitContainer => Some(PanelCommand::Exit),
            ButtonCommand::Evacuate => Some(PanelCommand::Evacuate),
            ButtonCommand::Guard => Some(PanelCommand::Guard),
            ButtonCommand::GuardFlyingUnitsOnly => Some(PanelCommand::GuardAir),
            ButtonCommand::UnitBuild
            | ButtonCommand::DozerConstruct
            | ButtonCommand::PlayerUpgrade
            | ButtonCommand::ObjectUpgrade
            | ButtonCommand::PurchaseScience
            | ButtonCommand::SpecialPower
            | ButtonCommand::SpecialPowerConstruct
            | ButtonCommand::SpecialPowerFromShortcut
            | ButtonCommand::ToggleOvercharge
            | ButtonCommand::SwitchWeapon
            | ButtonCommand::SabotageBuilding
            | ButtonCommand::HijackVehicle
            | ButtonCommand::ConvertToCarBomb
            | ButtonCommand::FireWeapon
            | ButtonCommand::HackInternet
            | ButtonCommand::Other => None,
        };
        let placed = match (action, command) {
            (Some(action), _) => PanelButton::Action(action),
            (None, Some(command)) => PanelButton::Command(command),
            // A button of an action the import did not make is counted by its cause already; a
            // purchase belongs to a player's panel of sciences, never to a unit's.
            (None, None) if button.command.makes_action() => return None,
            (None, None) => {
                losses.drop(Dropped::of(name, PanelDropCause::Command));
                return None;
            }
        };
        let place = NonZeroU8::new(place).filter(|place| place.get() <= Self::PLACES);
        let Some(place) = place else {
            losses.drop(Dropped::of(name, PanelDropCause::Place));
            return None;
        };
        let face = |losses: &mut LossLog| {
            let label = button.description.as_deref();
            let description = label.and_then(|label| strings.get(label));
            if label.is_some() && description.is_none() {
                losses.drop(Dropped::of(name, PanelDropCause::NoDescription));
            }
            ButtonFace {
                button: name.to_owned(),
                image: button.image.clone(),
                key: Self::key(strings, button),
                cursor: button
                    .cursor
                    .filter(|kind| kind.sizes_by_power())
                    .zip(button.power.clone())
                    .map(|(kind, power)| FaceCursor { kind, power }),
                description: description.map(str::to_owned),
            }
        };
        match &placed {
            PanelButton::Action(action) => {
                if let Entry::Vacant(vacant) = self.actions.entry(action.clone()) {
                    vacant.insert(face(losses));
                }
            }
            PanelButton::Command(command) => {
                if let Entry::Vacant(vacant) = self.commands.entry(*command) {
                    vacant.insert(face(losses));
                }
            }
        }
        Some(PanelPlace {
            place,
            button: placed,
        })
    }

    /// The key of `button`'s label in `strings`: the character after its first `&`, a letter or a
    /// digit, as `HotKeyManager::searchHotKey` finds it; none for a label of no mark.
    fn key(strings: &StringTable, button: &CommandButton) -> Option<Key> {
        let text = strings.get(button.label.as_deref()?)?;
        let marked = text.chars().skip_while(|&char| char != '&').nth(1)?;
        let mut cap = [0; 4];
        let cap = marked.to_ascii_uppercase().encode_utf8(&mut cap);
        Key::ALL.iter().copied().find(|key| key.label() == cap)
    }
}

impl PanelImport {
    /// The panel of `buttons`, each image of `images` an icon of its texture, which `texture`
    /// finds in the archives; a button of no image, of a turned one, of no texture or of no key
    /// written to `losses`, its icon or its key left out, as each level's image is. Its grid is
    /// the game's, 7 columns of 2, its places down each column, as `ControlBar.wnd` lays them.
    pub(crate) fn of(
        buttons: &PanelButtons,
        images: &MappedImageIni,
        texture: impl Fn(&str) -> Option<ArchivePath>,
        losses: &mut LossLog,
    ) -> Result<Self, ZeroHourError> {
        let mut panel = Self {
            grid: PanelGrid {
                columns: NonZeroU8::new(7).expect("7 columns"),
                rows: NonZeroU8::new(2).expect("2 rows"),
                order: PlaceOrder::Columns,
                commands: BTreeMap::new(),
            },
            ..Self::default()
        };
        let found = |name: Option<&str>| Self::found(images, &texture, name);
        panel.level_icons = panel.icons_of(&LEVEL_IMAGES, found, losses)?;
        panel.power_icons = panel.icons_of(&POWER_IMAGES, found, losses)?;
        let mut texts = BTreeMap::new();
        let mut look = |face: &ButtonFace, message: String| -> Result<ButtonLook, ZeroHourError> {
            if face.key.is_none() {
                losses.drop(Dropped::of(&face.button, PanelDropCause::NoKey));
            }
            let icon = panel.icon(found(face.image.as_deref()), &face.button, losses)?;
            let description = face.description.as_ref().map(|text| {
                let id = TextId::new(&message).expect("a description's message is a text id");
                texts.insert(message, text.as_str().into());
                id
            });
            Ok(ButtonLook {
                icon,
                key: face.key,
                description,
            })
        };
        let mut actions = BTreeMap::new();
        for (action, face) in &buttons.actions {
            let message = format!("tip-action-{}", action.as_str().replace('_', "-"));
            actions.insert(action.clone(), look(face, message)?);
        }
        let mut commands = BTreeMap::new();
        for (&command, face) in &buttons.commands {
            commands.insert(command, look(face, Self::command_tip(command).to_owned())?);
        }
        panel.actions = actions;
        panel.grid.commands = commands;
        panel.texts = texts;
        Ok(panel)
    }

    /// The color of a button's clock, the first of `schemes`' by their names, as every side's
    /// scheme of the game's gives the same; a scheme of another written to `losses`; the game's
    /// default of no scheme (02-engine-core.md, A button's clock shows what remains).
    pub(crate) fn clock(schemes: &ControlBarSchemeIni, losses: &mut LossLog) -> [u8; 4] {
        let mut schemes = schemes.schemes();
        let Some(first) = schemes.next() else {
            return DEFAULT_CLOCK;
        };
        for scheme in schemes {
            if scheme.clock != first.clock {
                losses.drop(Dropped::of(&scheme.name, PanelDropCause::ClockBySide));
            }
        }
        first.clock
    }

    /// The message of the description of `command`'s button, apart from every action's, whose
    /// messages start `tip-action-`.
    const fn command_tip(command: PanelCommand) -> &'static str {
        match command {
            PanelCommand::Sell => "tip-command-sell",
            PanelCommand::Stop => "tip-command-stop",
            PanelCommand::AttackMove => "tip-command-attack-move",
            PanelCommand::Rally => "tip-command-rally",
            PanelCommand::Exit => "tip-command-exit",
            PanelCommand::Evacuate => "tip-command-evacuate",
            PanelCommand::Guard => "tip-command-guard",
            PanelCommand::GuardAir => "tip-command-guard-air",
        }
    }

    /// The icons of each image of `names` as `found` finds them, their textures kept; none when
    /// one of them draws from no texture, each such written to `losses`.
    fn icons_of(
        &mut self,
        names: &[&str],
        found: impl Fn(Option<&str>) -> Result<FoundImage, ImageMiss>,
        losses: &mut LossLog,
    ) -> Result<Vec<PanelIcon>, ZeroHourError> {
        let mut icons = Vec::with_capacity(names.len());
        for &name in names {
            match found(Some(name)) {
                Ok(found) => icons.push(found),
                Err(miss) => losses.drop(Dropped::of(name, PanelDropCause::from(miss))),
            }
        }
        if icons.len() < names.len() {
            return Ok(Vec::new());
        }
        icons.into_iter().map(|found| self.image(found)).collect()
    }

    /// The icon of `animation`, the 2D animation `name`, each of its images as `found` finds it,
    /// a frame each `AnimationDelay`, in a loop, as `Drawable::drawDisabled` draws
    /// `DISABLED_ANIMATION` over a disabled unit's bars (09-zero-hour.md, A disabled unit shows
    /// its lightning) and `createVeterancyLevelFX` the level's gain over a unit (02-engine-core.md,
    /// A level's rise shows over its unit); none, written to `losses`, of no animation, of one of
    /// another mode or count of images, or of an image the panel does not draw.
    pub(crate) fn looped_icon(
        &mut self,
        name: &str,
        animation: Option<&IniAnimation>,
        found: impl Fn(Option<&str>) -> Result<FoundImage, ImageMiss>,
        losses: &mut LossLog,
    ) -> Result<Option<TagIcon>, ZeroHourError> {
        let mut drop = |cause| {
            losses.drop(Dropped::of(name, cause));
            Ok(None)
        };
        let Some(animation) = animation else {
            return drop(PanelDropCause::NoImage);
        };
        let counted =
            usize::try_from(animation.count).is_ok_and(|count| count == animation.images.len());
        if animation.mode != Anim2dMode::Loop || !counted {
            return drop(PanelDropCause::Animation);
        }
        let names: Vec<&str> = animation.images.iter().map(String::as_str).collect();
        let frames = self.icons_of(&names, found, losses)?;
        Ok(TagIcon::new(frames, animation.delay_ms))
    }

    /// The icon of `found`, the image of an item named `item`, its texture among those the panel
    /// writes; none, written to `losses`, for an image the panel does not draw.
    pub(crate) fn icon(
        &mut self,
        found: Result<FoundImage, ImageMiss>,
        item: &str,
        losses: &mut LossLog,
    ) -> Result<Option<PanelIcon>, ZeroHourError> {
        match found {
            Ok(found) => self.image(found).map(Some),
            Err(miss) => {
                losses.drop(Dropped::of(item, PanelDropCause::from(miss)));
                Ok(None)
            }
        }
    }

    /// The decal of `decal`, its texture among those the panel writes, as
    /// `RadiusDecalTemplate::createRadiusDecal` draws it (02-engine-core.md, A radius is a decal on
    /// the ground): none of no texture, which draws none; or one the client cannot draw as the
    /// game does, of a style but the alpha decal's, a throb of no frame, an opacity past 0 to 1
    /// or seen by every player, dropped as `item`'s, or of a texture no archive holds, its name
    /// that of the game's `.tga`, each written to `losses`.
    pub(crate) fn decal(
        &mut self,
        decal: &IniDecal,
        item: &str,
        texture: impl Fn(&str) -> Option<ArchivePath>,
        losses: &mut LossLog,
    ) -> Result<Option<RadiusDecal>, ZeroHourError> {
        if decal.texture.is_empty() {
            return Ok(None);
        }
        let throb_ms = game_time::of_duration(decal.throb_ms).ok();
        let throb_ms = throb_ms.and_then(|ms| NonZeroU32::new(u32::try_from(ms).ok()?));
        let opacity = decal
            .opacity
            .map(|opacity| game_float::to_num(opacity).ok());
        let (DecalStyle::Alpha, DecalSeen::Owner, Some(throb_ms), [Some(low), Some(high)]) =
            (decal.style, decal.seen, throb_ms, opacity)
        else {
            losses.drop(Dropped::of(item, EffectDropCause::Decal));
            return Ok(None);
        };
        let name = format!("{}.tga", decal.texture);
        let Some(path) = texture(&name) else {
            losses.drop(ImportLoss::Texture(name));
            return Ok(None);
        };
        let Ok(made) = RadiusDecal::new(RadiusDecalFields {
            texture: game_path::texture(&path)?,
            color: decal.rgb(),
            opacity: [low, high],
            throb_ms,
        }) else {
            losses.drop(Dropped::of(item, EffectDropCause::Decal));
            return Ok(None);
        };
        self.textures.insert(path);
        Ok(Some(made))
    }

    /// The image of `found`, its texture among those the panel writes.
    pub(crate) fn image(&mut self, found: FoundImage) -> Result<PanelIcon, ZeroHourError> {
        let texture = game_path::texture(&found.path)?;
        self.textures.insert(found.path);
        Ok(PanelIcon {
            texture,
            rect: found.rect,
        })
    }

    /// The texture and the rectangle of the image `name` of `images`, its texture as `texture`
    /// finds it in the archives; a miss for no image, a turned one, or one of no texture.
    pub(crate) fn found(
        images: &MappedImageIni,
        texture: impl Fn(&str) -> Option<ArchivePath>,
        name: Option<&str>,
    ) -> Result<FoundImage, ImageMiss> {
        let image = name.and_then(|name| images.get(name));
        match image {
            None => Err(ImageMiss::NoImage),
            Some(image) if image.rotated => Err(ImageMiss::Rotated),
            Some(image) => match (texture(&image.texture), Self::rect(image.coords)) {
                (None, _) => Err(ImageMiss::NoTexture),
                (Some(_), None) => Err(ImageMiss::NoImage),
                (Some(path), Some(rect)) => Ok(FoundImage { path, rect }),
            },
        }
    }

    /// The rectangle of an image's `Coords`, its left, top, right and bottom; none of no pixel or
    /// past what a rectangle holds.
    fn rect([left, top, right, bottom]: [i32; 4]) -> Option<PixelRect> {
        let edge = |edge: i32| u16::try_from(edge).ok();
        PixelRect::new(edge(left)?, edge(top)?, edge(right)?, edge(bottom)?)
    }
}

/// A mapped image the client draws: its texture's path in the archives and its rectangle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FoundImage {
    pub(crate) path: ArchivePath,
    pub(crate) rect: PixelRect,
}

#[cfg(test)]
pub(crate) mod samples {
    use campfire_common::DeclaredName;

    use crate::zero_hour::rules::type_name::TypeName;
    use crate::zero_hour::stages::panel_import::PanelButtons;

    impl PanelButtons {
        /// Records that `producer`'s button `button` made `action`, placed nowhere.
        pub(crate) fn made_sample(&mut self, producer: TypeName, button: &str, action: &str) {
            let action = DeclaredName::new(action).unwrap();
            self.made.insert((producer, button.to_owned()), action);
        }
    }
}

#[cfg(test)]
mod tests;
