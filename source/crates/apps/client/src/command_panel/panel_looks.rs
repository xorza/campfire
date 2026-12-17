use std::collections::BTreeMap;
use std::num::NonZeroU8;

use bevy::asset::Handle;
use bevy::color::Color;
use bevy::ecs::resource::Resource;
use bevy::image::Image;
use bevy::math::Rect;
use campfire_client_files::{
    ButtonProgress, GridCell, HudFile, Key, PanelButton, PanelCommand, PanelGrid, PanelIcon,
    PanelPlaces,
};
use campfire_math::Distance;
use campfire_names::MatchNames;
use campfire_units::TypeOriginBook;
use campfire_values::{ActionId, NameId, PackageIndex, PackagePath, Tag, TagSet, TextId, UnitType};
use tracing::error;

use crate::engine_text::{EngineMessage, EngineText};
use crate::view::client_data::ClientLoad;

/// What the panel draws of its buttons, as the packages' client files give it (02-engine-core.md, A
/// button's look is its action's; 02-engine-core.md, A look places its buttons): the HUD file's
/// grid and how a button shows its work's progress, the face of each action whose look gives one
/// and of each command, the description of each whose look gives one, the radius of the
/// cursor that aims each action whose look gives one, the places of each unit
/// type's look's buttons, by type, none for a look that places none, with the places its upgrades
/// put in their stead, and the face of each type whose look gives its icon, which a button that
/// stands for its unit shows. A place past the grid, an action no action of the match is, an
/// upgrade's tag the match does not name, and a description its package's text lacks are logged
/// and left out.
#[derive(Resource, Debug)]
pub(super) struct PanelLooks {
    grid: PanelGrid,
    progress: ProgressLook,
    actions: BTreeMap<ActionId, CellFace>,
    descriptions: BTreeMap<ActionId, String>,
    cursor_radii: BTreeMap<ActionId, Distance>,
    commands: BTreeMap<PanelCommand, CommandFace>,
    places: Vec<TypePlaces>,
    units: Vec<Option<CellFace>>,
}

/// How a button shows the progress of its work: a bar along its foot, or a clock of its color
/// over it (02-engine-core.md, A button's clock shows what remains).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ProgressLook {
    Bar,
    Clock(Color),
}

impl From<ButtonProgress> for ProgressLook {
    fn from(progress: ButtonProgress) -> Self {
        match progress {
            ButtonProgress::Bar => Self::Bar,
            ButtonProgress::Clock([red, green, blue, alpha]) => {
                Self::Clock(Color::srgba_u8(red, green, blue, alpha))
            }
        }
    }
}

/// The places of a type's look's buttons, and those each of its upgrades puts in their stead while
/// its unit holds its tag, in the look's order (02-engine-core.md, An upgrade swaps a look's
/// panel).
#[derive(Debug, Default)]
pub(super) struct TypePlaces {
    own: Box<[LookPlace]>,
    upgrades: Box<[(Tag, Box<[LookPlace]>)]>,
}

/// A button's face: its icon, none for a button that shows its name, and its key.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct CellFace {
    pub(super) icon: Option<FaceIcon>,
    pub(super) key: Option<Key>,
}

/// An icon: its texture, and its rectangle in the texture's pixels.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FaceIcon {
    pub(super) image: Handle<Image>,
    pub(super) rect: Rect,
}

/// A command's face, its name in the engine's own text, and its description in its mode's.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CommandFace {
    pub(super) face: CellFace,
    pub(super) name: String,
    pub(super) description: Option<String>,
}

/// A button a look places: its cell of the grid, and what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LookPlace {
    pub(super) cell: GridCell,
    pub(super) button: PlacedButton,
}

/// What a placed button is: an action of its type's slots, or a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PlacedButton {
    Action(ActionId),
    Command(PanelCommand),
}

/// What the panel's looks load from: the match's unit types and names, the packages' client data,
/// the mode's HUD file, and the engine's own text.
#[derive(Debug, Clone, Copy)]
pub(super) struct LookSources<'a> {
    pub(super) origins: &'a TypeOriginBook,
    pub(super) names: &'a MatchNames,
    pub(super) load: &'a ClientLoad,
    pub(super) hud: &'a HudFile,
    pub(super) text: &'a EngineText,
}

impl PanelLooks {
    /// The looks of `sources`, each icon's texture as `image` loads a path of a package, and each
    /// description as `describe` finds a text of a package, none for a text it lacks.
    pub(super) fn of(
        sources: LookSources<'_>,
        mut image: impl FnMut(PackageIndex, &PackagePath) -> Handle<Image>,
        describe: impl Fn(PackageIndex, &TextId) -> Option<String>,
    ) -> Self {
        let LookSources {
            origins,
            names,
            load,
            hud,
            text,
        } = sources;
        let grid = hud.panel.clone();
        let mut face = |package, icon: Option<&PanelIcon>, key| CellFace {
            icon: icon.map(|icon| FaceIcon {
                image: image(package, &icon.texture),
                rect: rect(icon),
            }),
            key,
        };
        let described = |package, id: Option<&TextId>| {
            let id = id?;
            let text = describe(package, id);
            if text.is_none() {
                error!(text = id.as_str(), "a button's description names no text");
            }
            text
        };
        let mut actions = BTreeMap::new();
        let mut descriptions = BTreeMap::new();
        let mut cursor_radii = BTreeMap::new();
        for (at, package) in (0..=u16::MAX).zip(&load.packages) {
            let package_index = PackageIndex::new(at);
            for (name, look) in package.units.actions() {
                let Some(action) = names.named::<ActionId>((package_index, name.as_str())) else {
                    continue;
                };
                if look.icon.is_some() || look.key.is_some() {
                    actions.insert(action, face(package_index, look.icon.as_ref(), look.key));
                }
                if let Some(text) = described(package_index, look.description.as_ref()) {
                    descriptions.insert(action, text);
                }
                if let Some(radius) = look.cursor_radius {
                    cursor_radii.insert(action, radius);
                }
            }
        }
        let commands = PanelCommand::ALL
            .into_iter()
            .map(|command| {
                let look = grid.commands.get(&command);
                let icon = look.and_then(|look| look.icon.as_ref());
                let key = look.and_then(|look| look.key);
                let description = look.and_then(|look| look.description.as_ref());
                let command_face = CommandFace {
                    face: face(PackageIndex::MODE, icon, key),
                    name: text.text(EngineMessage::of(command)),
                    description: described(PackageIndex::MODE, description),
                };
                (command, command_face)
            })
            .collect();
        let places = origins
            .iter()
            .map(|(_, origin)| {
                let Some(look) = load.of(origin.package).units.units().get(&*origin.name) else {
                    return TypePlaces::default();
                };
                let placed = |panel: &PanelPlaces| -> Box<[LookPlace]> {
                    let places = panel.iter().filter_map(|place| {
                        let look = &*origin.name;
                        let Some(cell) = grid.cell(place.place) else {
                            error!(
                                look,
                                place = place.place,
                                "a look's place is past its panel's grid"
                            );
                            return None;
                        };
                        let button = match &place.button {
                            PanelButton::Action(name) => {
                                let action =
                                    names.named::<ActionId>((origin.package, name.as_str()));
                                let Some(action) = action else {
                                    error!(
                                        look,
                                        action = name.as_str(),
                                        "a look's place names no action"
                                    );
                                    return None;
                                };
                                PlacedButton::Action(action)
                            }
                            &PanelButton::Command(command) => PlacedButton::Command(command),
                        };
                        Some(LookPlace { cell, button })
                    });
                    places.collect()
                };
                let upgrades = look.panel_upgrades.iter().filter_map(|upgrade| {
                    let Some(tag) = names.named::<Tag>(upgrade.tag().as_str()) else {
                        error!(
                            look = &*origin.name,
                            tag = upgrade.tag().as_str(),
                            "a look's upgraded panel names no tag"
                        );
                        return None;
                    };
                    Some((tag, placed(upgrade.panel())))
                });
                TypePlaces {
                    own: placed(&look.panel),
                    upgrades: upgrades.collect(),
                }
            })
            .collect();
        let units = origins
            .iter()
            .map(|(_, origin)| {
                let look = load.of(origin.package).units.units().get(&*origin.name);
                let icon = look.and_then(|look| look.icon.as_ref());
                icon.map(|icon| face(origin.package, Some(icon), None))
            })
            .collect();
        Self {
            grid,
            progress: ProgressLook::from(hud.progress),
            actions,
            descriptions,
            cursor_radii,
            commands,
            places,
            units,
        }
    }

    pub(super) const fn grid(&self) -> &PanelGrid {
        &self.grid
    }

    pub(super) const fn progress(&self) -> ProgressLook {
        self.progress
    }

    /// The face of `action`'s button, none for an action whose look gives none.
    pub(super) fn action(&self, action: ActionId) -> Option<&CellFace> {
        self.actions.get(&action)
    }

    /// The description `action`'s button's tooltip shows, none for an action whose look gives
    /// none.
    pub(super) fn description(&self, action: ActionId) -> Option<&str> {
        self.descriptions.get(&action).map(String::as_str)
    }

    /// The radius of the ring that follows the cursor while the player aims `action`, none for
    /// an action whose look gives none (02-engine-core.md, An aimed action shows its radius).
    pub(super) fn cursor_radius(&self, action: ActionId) -> Option<Distance> {
        self.cursor_radii.get(&action).copied()
    }

    pub(super) fn command(&self, command: PanelCommand) -> &CommandFace {
        &self.commands[&command]
    }

    /// The face of a button that stands for a unit of `unit_type`, none for a type whose look
    /// gives no icon.
    pub(super) fn unit(&self, unit_type: UnitType) -> Option<&CellFace> {
        self.units.get(unit_type.index())?.as_ref()
    }

    /// The buttons the look of `unit_type` places for a unit that holds `tags`: those of the last
    /// of its upgrades whose tag it holds, or else its own; none for a look that places none.
    pub(super) fn places(&self, unit_type: UnitType, tags: TagSet) -> &[LookPlace] {
        let Some(places) = self.places.get(unit_type.index()) else {
            return &[];
        };
        let upgraded = (places.upgrades.iter()).rfind(|(tag, _)| tags.contains(*tag));
        upgraded.map_or(&places.own, |(_, upgraded)| upgraded)
    }

    /// The cell of the button at `slot_order` of a look that places none, as the grid's places
    /// run from 1; none past the grid.
    pub(super) fn cell_in_order(&self, slot_order: usize) -> Option<GridCell> {
        let place = u8::try_from(slot_order + 1).ok().and_then(NonZeroU8::new)?;
        self.grid.cell(place)
    }
}

/// The rectangle of `icon` in its texture's pixels.
fn rect(icon: &PanelIcon) -> Rect {
    let [left, top, right, bottom] = icon.rect.edges().map(f32::from);
    Rect::new(left, top, right, bottom)
}

#[cfg(test)]
pub(super) mod reach_in {
    use std::collections::BTreeMap;

    use campfire_client_files::{PanelCommand, PanelGrid};
    use campfire_math::Distance;
    use campfire_values::ActionId;

    use crate::command_panel::panel_looks::{
        CellFace, CommandFace, LookPlace, PanelLooks, ProgressLook, TypePlaces,
    };

    impl PanelLooks {
        /// Looks of `grid`, of the faces `actions`, of commands of no face named by their
        /// names in snake case, and of the places `places`, by type.
        pub(crate) fn new(
            grid: PanelGrid,
            actions: BTreeMap<ActionId, CellFace>,
            places: Vec<Box<[LookPlace]>>,
        ) -> Self {
            let commands = PanelCommand::ALL
                .into_iter()
                .map(|command| {
                    let face = CommandFace {
                        face: CellFace::default(),
                        name: format!("{command:?}"),
                        description: None,
                    };
                    (command, face)
                })
                .collect();
            let places = (places.into_iter())
                .map(|own| TypePlaces {
                    own,
                    upgrades: Box::new([]),
                })
                .collect();
            Self {
                grid,
                progress: ProgressLook::Bar,
                actions,
                descriptions: BTreeMap::new(),
                cursor_radii: BTreeMap::new(),
                commands,
                places,
                units: Vec::new(),
            }
        }

        /// The looks with `action`'s cursor of `radius`.
        pub(crate) fn with_cursor_radius(mut self, action: ActionId, radius: Distance) -> Self {
            self.cursor_radii.insert(action, radius);
            self
        }
    }
}
