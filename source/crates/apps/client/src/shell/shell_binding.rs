use campfire_client_files::{LayoutFile, MainMenu, MenuAction, ShellCampaign, WindowKind};
use campfire_common::DeclaredName;
use campfire_mode::OptionValue;

use crate::layout_bind_error::LayoutBindError;

/// The main menu of the mode's shell, `client/shell.toml`, bound to its layout: the layout, each
/// button of no action disabled, the place of each drop-down, and of each button with its action,
/// each window found once, as the shell opens, and the option's value each button that plays a
/// campaign plays it at, by the place its action names (02-engine-core.md, The shell file binds
/// the menus).
#[derive(Debug)]
pub(crate) struct ShellBinding {
    pub(crate) layout: LayoutFile,
    pub(crate) menus: Vec<usize>,
    pub(crate) buttons: Vec<BoundButton>,
    pub(crate) plays: Vec<OptionValue>,
}

/// A button of the main menu: its window's place, and its action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoundButton {
    pub(crate) window: usize,
    pub(crate) action: BoundAction,
}

/// What a click on a button does: show the drop-down at a place among the menu's, the others
/// hidden, open the setup of a match, the options menu or the lobby, pick the campaign at a place
/// among the shell's and show a drop-down, play the picked campaign at the option's value at a
/// place among the binding's `plays`, or leave the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoundAction {
    Show(usize),
    Setup,
    Options,
    Lobby,
    Campaign { campaign: usize, show: usize },
    PlayCampaign(usize),
    Leave,
}

impl ShellBinding {
    /// The main menu `menu` of a shell of `campaigns`, `layout` the layout it names; an error for
    /// a window the layout lacks.
    pub(crate) fn bind(
        menu: &MainMenu,
        campaigns: &[ShellCampaign],
        layout: &LayoutFile,
    ) -> Result<Self, LayoutBindError> {
        let name = menu.layout();
        let place = |window: &DeclaredName| {
            layout
                .place_of(window.as_str())
                .ok_or_else(|| LayoutBindError::NoWindow {
                    layout: name.clone(),
                    window: window.clone(),
                })
        };
        let menus = (menu.menus().iter())
            .map(place)
            .collect::<Result<Vec<_>, _>>()?;
        let shows = |shown: &DeclaredName| {
            (menu.menus().iter())
                .position(|of| of == shown)
                .expect("a shell file's button shows one of its menus")
        };
        let mut plays = Vec::new();
        let buttons = (menu.buttons().iter())
            .map(|button| {
                let action = match &button.action {
                    MenuAction::Show(shown) => BoundAction::Show(shows(shown)),
                    MenuAction::Setup => BoundAction::Setup,
                    MenuAction::Options => BoundAction::Options,
                    MenuAction::Lobby => BoundAction::Lobby,
                    MenuAction::Campaign { campaign, show } => BoundAction::Campaign {
                        campaign: (campaigns.iter())
                            .position(|held| held.name == *campaign)
                            .expect("a shell file's button picks one of its campaigns"),
                        show: shows(show),
                    },
                    MenuAction::PlayCampaign { option, value } => {
                        plays.push(OptionValue {
                            name: option.clone(),
                            value: *value,
                        });
                        BoundAction::PlayCampaign(plays.len() - 1)
                    }
                    MenuAction::Leave => BoundAction::Leave,
                };
                Ok(BoundButton {
                    window: place(&button.window)?,
                    action,
                })
            })
            .collect::<Result<Vec<_>, LayoutBindError>>()?;
        let acts = |at| buttons.iter().any(|bound| bound.window == at);
        Ok(Self {
            layout: Self::disabled_but(layout, acts),
            menus,
            buttons,
            plays,
        })
    }

    /// `layout`, each of its buttons whose place `acts` does not take disabled, as one that does
    /// nothing.
    pub(super) fn disabled_but(layout: &LayoutFile, acts: impl Fn(usize) -> bool) -> LayoutFile {
        let mut windows = layout.windows().to_vec();
        for (at, window) in windows.iter_mut().enumerate() {
            if window.kind == WindowKind::Button && !acts(at) {
                window.disabled = true;
            }
        }
        LayoutFile::new(layout.size(), windows)
            .expect("a layout of its own windows, some disabled, is a layout")
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use campfire_client_files::{
        ByState, LayoutFile, LayoutWindow, MainMenu, MenuAction, MenuButton, PixelRect,
        ShellCampaign, WindowKind,
    };
    use campfire_common::{DeclaredName, MapName};
    use campfire_values::Scalar;

    pub(crate) fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    /// The main menu's layout, 800 by 600: its root; the drop-down `main` of the buttons
    /// `single`, `options` and `exit`; the drop-down `single_menu`, hidden, of its buttons `back`
    /// and `skirmish`; the buttons `credits` and `network` of the main drop-down; the button
    /// `usa` of the single player's; and the drop-down `levels`, hidden, of its button `hard`.
    pub(crate) fn layout() -> LayoutFile {
        let window =
            |own: &str, parent: Option<u16>, kind: WindowKind, hidden: bool| LayoutWindow {
                name: Some(name(own)),
                parent,
                rect: PixelRect::new(0, 0, 10, 10).unwrap(),
                kind,
                draws: ByState::default(),
                text: None,
                hidden,
                disabled: false,
                passes: false,
            };
        let windows = vec![
            window("root", None, WindowKind::Plain, false),
            window("main", Some(0), WindowKind::Plain, false),
            window("single", Some(1), WindowKind::Button, false),
            window("options", Some(1), WindowKind::Button, false),
            window("exit", Some(1), WindowKind::Button, false),
            window("single_menu", Some(0), WindowKind::Plain, true),
            window("back", Some(5), WindowKind::Button, false),
            window("skirmish", Some(5), WindowKind::Button, false),
            window("credits", Some(1), WindowKind::Button, false),
            window("network", Some(1), WindowKind::Button, false),
            window("usa", Some(5), WindowKind::Button, false),
            window("levels", Some(0), WindowKind::Plain, true),
            window("hard", Some(11), WindowKind::Button, false),
        ];
        let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
        LayoutFile::new(size, windows).unwrap()
    }

    /// The main menu of `layout`: `single` shows the single player's drop-down, `back` the main
    /// one, `skirmish` opens the setup, `options` the options menu, `network` the lobby, `usa`
    /// picks the campaign `usa` of `campaigns` and shows `levels`, `hard` plays it at the option
    /// `difficulty`'s 2, and `exit` leaves; `credits` has no action.
    pub(crate) fn menu() -> MainMenu {
        let button = |window: &str, action| MenuButton {
            window: name(window),
            action,
        };
        let usa = MenuAction::Campaign {
            campaign: name("usa"),
            show: name("levels"),
        };
        let hard = MenuAction::PlayCampaign {
            option: name("difficulty"),
            value: Scalar::Int(2),
        };
        MainMenu::new(
            name("main_menu"),
            vec![name("main"), name("single_menu"), name("levels")],
            vec![
                button("single", MenuAction::Show(name("single_menu"))),
                button("back", MenuAction::Show(name("main"))),
                button("skirmish", MenuAction::Setup),
                button("options", MenuAction::Options),
                button("network", MenuAction::Lobby),
                button("usa", usa),
                button("hard", hard),
                button("exit", MenuAction::Leave),
            ],
        )
        .unwrap()
    }

    /// The campaigns of `menu`, of the skirmish test mode's one map: `gla`, of one mission, then
    /// `usa`, of two.
    pub(crate) fn campaigns() -> Vec<ShellCampaign> {
        let campaign = |text: &str, missions: &[&str]| ShellCampaign {
            name: name(text),
            missions: (missions.iter())
                .map(|mission| MapName::parse(mission).unwrap())
                .collect(),
        };
        vec![
            campaign("gla", &["field"]),
            campaign("usa", &["field", "field"]),
        ]
    }
}

#[cfg(test)]
mod tests {
    use campfire_client_files::{LayoutFile, LayoutWindow};
    use campfire_common::DeclaredName;

    use crate::layout_bind_error::LayoutBindError;
    use campfire_mode::OptionValue;
    use campfire_values::Scalar;

    use crate::shell::shell_binding::samples::{campaigns, layout, menu, name};
    use crate::shell::shell_binding::{BoundAction, BoundButton, ShellBinding};

    #[test]
    fn the_shell_binds_its_buttons_and_disables_one_of_no_action() {
        let bound = ShellBinding::bind(&menu(), &campaigns(), &layout()).unwrap();
        assert_eq!(bound.menus, [1, 5, 11]);
        assert_eq!(
            bound.buttons,
            [
                BoundButton {
                    window: 2,
                    action: BoundAction::Show(1),
                },
                BoundButton {
                    window: 6,
                    action: BoundAction::Show(0),
                },
                BoundButton {
                    window: 7,
                    action: BoundAction::Setup,
                },
                BoundButton {
                    window: 3,
                    action: BoundAction::Options,
                },
                BoundButton {
                    window: 9,
                    action: BoundAction::Lobby,
                },
                BoundButton {
                    window: 10,
                    action: BoundAction::Campaign {
                        campaign: 1,
                        show: 2,
                    },
                },
                BoundButton {
                    window: 12,
                    action: BoundAction::PlayCampaign(0),
                },
                BoundButton {
                    window: 4,
                    action: BoundAction::Leave,
                },
            ]
        );
        let hard = OptionValue {
            name: name("difficulty"),
            value: Scalar::Int(2),
        };
        assert_eq!(bound.plays, [hard]);
        // `credits` alone, a button of no action, draws disabled; a plain window never does.
        let disabled: Vec<&str> = (bound.layout.windows().iter())
            .filter(|window| window.disabled)
            .filter_map(|window: &LayoutWindow| window.name.as_ref().map(DeclaredName::as_str))
            .collect();
        assert_eq!(disabled, ["credits"]);
        let full = layout();
        let mut windows = full.windows().to_vec();
        windows[6].name = Some(name("forward"));
        let backless = LayoutFile::new(full.size(), windows).unwrap();
        assert_eq!(
            ShellBinding::bind(&menu(), &campaigns(), &backless).unwrap_err(),
            LayoutBindError::NoWindow {
                layout: name("main_menu"),
                window: name("back"),
            }
        );
    }
}
