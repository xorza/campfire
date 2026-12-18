use campfire_common::ErrorReport;
use serde::Serialize;

use crate::error::GameFailure;

/// What a tool's call gives the agent: its text, and a screenshot's PNG when it shows one, or its
/// failure, which says what to change (02-engine-core.md, A result is one text block, and an
/// image when it shows one; 02-engine-core.md, A failed call is the tool's result).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CallResult {
    content: Vec<ContentBlock>,
    is_error: bool,
}

/// A block of a result's content.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum ContentBlock {
    Text {
        text: String,
    },
    /// An image in base64.
    Image {
        data: String,
        #[serde(rename = "mimeType")]
        mime_type: &'static str,
    },
}

impl CallResult {
    pub(crate) fn text(text: String) -> Self {
        Self {
            content: vec![ContentBlock::Text { text }],
            is_error: false,
        }
    }

    /// A screenshot's result: its text, then its PNG in base64.
    pub(crate) fn screenshot(text: String, png: String) -> Self {
        Self {
            content: vec![
                ContentBlock::Text { text },
                ContentBlock::Image {
                    data: png,
                    mime_type: "image/png",
                },
            ],
            is_error: false,
        }
    }

    /// The result of a call that failed, with its causes.
    pub(crate) fn failure(failure: &GameFailure) -> Self {
        Self {
            content: vec![ContentBlock::Text {
                text: ErrorReport::of(failure).to_string(),
            }],
            is_error: true,
        }
    }
}
