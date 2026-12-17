use campfire_common::DeclaredName;
use campfire_values::TextId;
use serde::{Deserialize, Serialize};

use crate::beam_look::BeamLook;
use crate::keys_file::Key;
use crate::panel_icon::PanelIcon;
use crate::radius_decal::SizedDecal;

/// What an action plays, each an effect by its name in the effects file (02-engine-core.md, Effects
/// are a format of the engine): the effect of its shot, `fire`, at its unit's barrel, and the
/// effect where a shot of no projectile strikes, `hit`, at its target, a projectile's own look
/// naming what it plays; the sound of its shot, `fire_sound`, by its name in the effects file
/// (02-engine-core.md, A sound is an effect); the beam its shot draws
/// (02-engine-core.md, A beam is a look of its shot); its button's icon and key on the command
/// panel (02-engine-core.md, A button's look is its action's); the text its button's tooltip shows
/// under its name (02-engine-core.md, A tooltip shows a description); and the decal of a radius
/// that follows the cursor while a player aims it (02-engine-core.md, An aimed action shows its
/// radius).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionLook {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_sound: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beam: Option<BeamLook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<PanelIcon>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Key>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<TextId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<SizedDecal>,
}
