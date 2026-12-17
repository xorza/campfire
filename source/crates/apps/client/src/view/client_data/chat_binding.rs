use campfire_client_files::{ChatEntry, LayoutFile, WindowKind};
use campfire_common::DeclaredName;
use campfire_host::ChatText;
use campfire_values::TextId;

use crate::layout_bind_error::LayoutBindError;

/// Where a player writes a line of chat, bound to its layout: the layout, the places of its entry
/// field and of the text window that shows whom the line is to, and that window's text for each
/// (control-bar.md, Chat).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ChatBinding {
    pub(crate) layout: LayoutFile,
    pub(crate) entry: usize,
    pub(crate) label: usize,
    pub(crate) everyone: TextId,
    pub(crate) allies: TextId,
}

impl ChatBinding {
    /// `chat` bound to its layout of `read`; an error for a layout `read` gives none of, a window
    /// it lacks, an entry that is no entry field or takes more characters than a line holds, or a
    /// label of no text.
    pub(crate) fn bind(
        chat: ChatEntry,
        read: impl FnOnce(&DeclaredName) -> Option<LayoutFile>,
    ) -> Result<Self, LayoutBindError> {
        let name = &chat.layout;
        let layout = read(name).ok_or_else(|| LayoutBindError::NoLayout(name.clone()))?;
        let place = |window: &DeclaredName| {
            layout
                .place_of(window.as_str())
                .ok_or_else(|| LayoutBindError::NoWindow {
                    layout: name.clone(),
                    window: window.clone(),
                })
        };
        let kind = |window: &DeclaredName, kind| LayoutBindError::Kind {
            layout: name.clone(),
            window: window.clone(),
            kind,
        };
        let entry = place(&chat.entry)?;
        match &layout.windows()[entry].kind {
            WindowKind::EntryField(field)
                if usize::from(field.most_chars) <= ChatText::MOST_CHARS => {}
            _ => return Err(kind(&chat.entry, "chat entry")),
        }
        let label = place(&chat.label)?;
        let shown = &layout.windows()[label];
        if shown.text.is_none()
            || matches!(
                shown.kind,
                WindowKind::EntryField(_) | WindowKind::ListBox(_)
            )
        {
            return Err(kind(&chat.label, "text"));
        }
        Ok(Self {
            entry,
            label,
            everyone: chat.everyone,
            allies: chat.allies,
            layout,
        })
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use campfire_client_files::{
        ByState, ChatEntry, EntryChars, EntryField, LayoutFile, LayoutWindow, PixelRect, TextAlign,
        WindowKind, WindowText,
    };
    use campfire_values::TextId;

    use crate::view::client_data::end_binding::samples::name;

    /// A layout `chat` of a root, a plain window, an entry field `entry` of `most` characters and
    /// a text window `label`.
    pub(crate) fn layout(most: u16) -> LayoutFile {
        let text = WindowText {
            id: None,
            size: 8.0,
            align: TextAlign::Centered,
            shadow_offset: [0, 0],
            colors: ByState::default(),
        };
        let window = |own: &str, parent, kind, text| LayoutWindow {
            name: Some(name(own)),
            parent,
            rect: PixelRect::new(0, 0, 10, 10).unwrap(),
            kind,
            draws: ByState::default(),
            text,
            hidden: false,
            disabled: false,
            passes: false,
        };
        let field = WindowKind::EntryField(EntryField {
            most_chars: most,
            chars: EntryChars::Any,
        });
        let laid = vec![
            window("root", None, WindowKind::Plain, None),
            window("plain", Some(0), WindowKind::Plain, None),
            window("entry", Some(0), field, Some(text.clone())),
            window("label", Some(0), WindowKind::Plain, Some(text)),
        ];
        let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
        LayoutFile::new(size, laid).unwrap()
    }

    /// The chat of the layout `chat`, its entry `entry` and its label `label`, its label's texts
    /// for everyone and the allies two of the lane mode's, which read `West` and `East`.
    pub(crate) fn chat(entry: &str, label: &str) -> ChatEntry {
        ChatEntry {
            layout: name("chat"),
            entry: name(entry),
            label: name(label),
            everyone: TextId::new(EVERYONE).unwrap(),
            allies: TextId::new(ALLIES).unwrap(),
        }
    }

    pub(crate) const EVERYONE: &str = "team-west";
    pub(crate) const ALLIES: &str = "team-east";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::client_data::chat_binding::samples::{self, chat, layout};
    use crate::view::client_data::end_binding::samples::name;

    #[test]
    fn a_chat_binds_its_entry_field_and_its_label_and_refuses_any_other() {
        // The root is place 0, the plain window 1, the entry 2 and the label 3; an entry of 255
        // characters, a line's most, binds.
        let bound = ChatBinding::bind(chat("entry", "label"), |_| Some(layout(255))).unwrap();
        assert_eq!((bound.entry, bound.label), (2, 3));
        assert_eq!(bound.everyone.as_str(), samples::EVERYONE);
        assert_eq!(bound.allies.as_str(), samples::ALLIES);
        let refusal = |chat: ChatEntry, most| {
            ChatBinding::bind(chat, |name| (name.as_str() == "chat").then(|| layout(most)))
                .unwrap_err()
        };
        let kind = |window: &str, kind| LayoutBindError::Kind {
            layout: name("chat"),
            window: name(window),
            kind,
        };
        let mut unread = chat("entry", "label");
        unread.layout = name("gone");
        assert_eq!(refusal(unread, 64), LayoutBindError::NoLayout(name("gone")));
        assert_eq!(
            refusal(chat("field", "label"), 64),
            LayoutBindError::NoWindow {
                layout: name("chat"),
                window: name("field"),
            }
        );
        // An entry of 256 characters takes more than a line holds; a plain window is no entry,
        // nor a text; an entry field is no label.
        assert_eq!(
            refusal(chat("entry", "label"), 256),
            kind("entry", "chat entry")
        );
        assert_eq!(
            refusal(chat("plain", "label"), 64),
            kind("plain", "chat entry")
        );
        assert_eq!(refusal(chat("entry", "plain"), 64), kind("plain", "text"));
        assert_eq!(refusal(chat("entry", "entry"), 64), kind("entry", "text"));
    }
}
