use std::collections::BTreeMap;

use campfire_common::DeclaredName;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::command_button_ini::ButtonCommand;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::panel_drop_cause::PanelDropCause;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::panel_import::ButtonFace;
use crate::zero_hour::stages::skirmish_start::FactionStart;

/// Each faction's powers' shortcut bar, by the faction's name, of each template a player plays
/// that names a layout and a count of buttons, as `ControlBar::initSpecialPowershortcutBar` makes
/// one, and whose set gives an action the import makes, as a bar of none never shows
/// (02-engine-core.md, The powers' shortcut bar).
#[derive(Debug, Default)]
pub(crate) struct ShortcutImport {
    pub(crate) bars: BTreeMap<DeclaredName, FactionShortcuts>,
}

/// A faction's shortcut bar: its layout's name, as its template gives it, the count of its
/// buttons, and the action of each of its set's buttons the import converts, in the order of their
/// places, as `populateSpecialPowerShortcut` fills the bar's buttons from its first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FactionShortcuts {
    pub(crate) window: String,
    pub(crate) count: u8,
    pub(crate) actions: Vec<DeclaredName>,
}

impl ShortcutImport {
    /// The bars of `rules`' templates, each button's power the action of the first, by the
    /// actions' names, of `made`'s buttons that fire it from a building; a button of another
    /// command, of no power or of a power no action fires, written to `losses`.
    pub(crate) fn of(
        rules: &ZeroHourRules,
        made: &BTreeMap<DeclaredName, ButtonFace>,
        losses: &mut LossLog,
    ) -> Result<Self, ZeroHourError> {
        let mut fired: BTreeMap<&str, &DeclaredName> = BTreeMap::new();
        for (action, face) in made {
            let button = rules.buttons.get(&face.button);
            let power = button
                .filter(|button| button.command == ButtonCommand::SpecialPower)
                .and_then(|button| button.power.as_deref());
            if let Some(power) = power {
                fired.entry(power).or_insert(action);
            }
        }
        let mut bars = BTreeMap::new();
        for (template_name, template) in rules.templates.playable() {
            let shortcuts = &template.shortcuts;
            let Some(window) = shortcuts.window.as_deref().filter(|_| shortcuts.count > 0) else {
                continue;
            };
            let buttons = (shortcuts.set.as_deref()).and_then(|set| rules.sets.buttons(set));
            let mut actions = Vec::new();
            let placed = buttons.into_iter().flatten();
            for (_, name) in placed.filter(|&(place, _)| place <= shortcuts.count) {
                let Some(button) = rules.buttons.get(name) else {
                    losses.drop(Dropped::of(name, PanelDropCause::NoShortcutPower));
                    continue;
                };
                if button.command != ButtonCommand::SpecialPowerFromShortcut {
                    losses.drop(Dropped::of(name, PanelDropCause::ShortcutCommand));
                    continue;
                }
                match button.power.as_deref().and_then(|power| fired.get(power)) {
                    Some(&action) => actions.push(action.clone()),
                    None => losses.drop(Dropped::of(name, PanelDropCause::NoShortcutPower)),
                }
            }
            if actions.is_empty() {
                continue;
            }
            bars.insert(
                FactionStart::name_of(template_name)?,
                FactionShortcuts {
                    window: window.to_owned(),
                    count: shortcuts.count,
                    actions,
                },
            );
        }
        Ok(Self { bars })
    }
}

#[cfg(test)]
mod tests;
