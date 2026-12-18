use campfire_client_files::{LayoutFile, WindowKind};
use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;

/// The windows of a layout as a menu of the shell finds them by name.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LayoutPlaces<'a> {
    pub(crate) name: &'a DeclaredName,
    pub(crate) layout: &'a LayoutFile,
}

/// The kinds of the windows a menu of the shell binds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoundKind {
    Button,
    CheckBox,
    ComboBox,
    EntryField,
    ListBox,
    RadioButton,
    Slider,
}

impl LayoutPlaces<'_> {
    /// The place of the window `window`, of any kind.
    pub(crate) fn place(self, window: &DeclaredName) -> Result<usize, LayoutBindError> {
        (self.layout.place_of(window.as_str())).ok_or_else(|| LayoutBindError::NoWindow {
            layout: self.name.clone(),
            window: window.clone(),
        })
    }

    /// The place of the window `window` of the kind `kind`.
    pub(crate) fn of(
        self,
        window: &DeclaredName,
        kind: BoundKind,
    ) -> Result<usize, LayoutBindError> {
        let place = self.place(window)?;
        if BoundKind::of(&self.layout.windows()[place].kind) != Some(kind) {
            return Err(LayoutBindError::Kind {
                layout: self.name.clone(),
                window: window.clone(),
                kind: kind.name(),
            });
        }
        Ok(place)
    }

    /// The places of the windows `windows`, each of the kind `kind`.
    pub(crate) fn all(
        self,
        windows: &[DeclaredName],
        kind: BoundKind,
    ) -> Result<Vec<usize>, LayoutBindError> {
        windows.iter().map(|window| self.of(window, kind)).collect()
    }
}

impl BoundKind {
    const fn of(kind: &WindowKind) -> Option<Self> {
        match kind {
            WindowKind::Button => Some(Self::Button),
            WindowKind::CheckBox(_) => Some(Self::CheckBox),
            WindowKind::ComboBox(_) => Some(Self::ComboBox),
            WindowKind::EntryField(_) => Some(Self::EntryField),
            WindowKind::ListBox(_) => Some(Self::ListBox),
            WindowKind::RadioButton(_) => Some(Self::RadioButton),
            WindowKind::Slider(_) => Some(Self::Slider),
            WindowKind::Plain => None,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::CheckBox => "check box",
            Self::ComboBox => "combo box",
            Self::EntryField => "entry field",
            Self::ListBox => "list box",
            Self::RadioButton => "radio button",
            Self::Slider => "slider",
        }
    }
}
