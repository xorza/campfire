use campfire_client_files::{LayoutFile, WindowKind};
use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;

/// A layout a client file binds, with its name, which a binding's error names.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NamedLayout<'a> {
    pub(crate) name: &'a DeclaredName,
    pub(crate) layout: &'a LayoutFile,
}

impl NamedLayout<'_> {
    /// The place of `window`; an error when the layout lacks it.
    pub(crate) fn place(self, window: &DeclaredName) -> Result<usize, LayoutBindError> {
        (self.layout.place_of(window.as_str())).ok_or_else(|| LayoutBindError::NoWindow {
            layout: self.name.clone(),
            window: window.clone(),
        })
    }

    /// The place of `window`, a window whose text the client writes; an error when the layout
    /// lacks it, and for one of no text, or a list or an entry field, whose text is their rows'
    /// and their typist's.
    pub(crate) fn text(self, window: &DeclaredName) -> Result<usize, LayoutBindError> {
        let at = self.place(window)?;
        let shown = &self.layout.windows()[at];
        if shown.text.is_none()
            || matches!(
                shown.kind,
                WindowKind::ListBox(_) | WindowKind::EntryField(_)
            )
        {
            return Err(self.kind(window, "text"));
        }
        Ok(at)
    }

    /// The error of `window`, which is no `kind`.
    pub(crate) fn kind(self, window: &DeclaredName, kind: &'static str) -> LayoutBindError {
        LayoutBindError::Kind {
            layout: self.name.clone(),
            window: window.clone(),
            kind,
        }
    }
}
