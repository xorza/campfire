use std::num::NonZeroU8;
use std::str::Utf8Error;

use campfire_codec::{BinaryError, TomlError};
use campfire_common::DeclaredName;
use campfire_protocol::RelayUrl;
use thiserror::Error;

use crate::player_setting::PlayerSetting;

/// Why a client file of a package does not read.
#[derive(Debug, Error)]
pub enum ClientFileError {
    /// A TOML file's bytes are not UTF-8.
    #[error("its text is not UTF-8")]
    Text(#[from] Utf8Error),
    #[error("{0}")]
    Toml(#[from] TomlError),
    #[error("{0}")]
    Binary(#[from] BinaryError),
}

/// A draw of a unit's look names this condition, which the looks give no test, so no client could
/// tell whether a unit holds it.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("a look's state names the condition `{0}`, of no test")]
pub struct UntestedCondition(pub DeclaredName);

/// Why an effects file is none the client plays (12-client.md, Effects are a format of the
/// engine).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EffectsError {
    /// Its step is not above 0, or not finite.
    #[error("its step is not a length of time")]
    Step,
    /// Its wrecks' gravity pulls up, a share of their ground is past 0 to 1, or a number is not
    /// finite.
    #[error("its wrecks' ground does not hold")]
    Wrecks,
    /// A share of its chassis's ride is past 0 to 1, its roughness, its lift's fall or its least
    /// climb is below 0, or a number is not finite.
    #[error("its chassis's ride does not hold")]
    Rides,
    /// Its treads' speed or a scale of their dust is below 0, or a number is not finite.
    #[error("its treads' dust does not hold")]
    Treads,
    /// Its tracks' spacing or fade is not above 0, they hold fewer than two edges or more opaque
    /// than all, or a number is not finite.
    #[error("its tracks do not hold")]
    Tracks,
    /// Its shakes' range or most is not above 0, the share they keep is past 0 to 1, their still
    /// is below 0 or not below the most, or a number is not finite.
    #[error("its shakes' carry does not hold")]
    Shakes,
    /// Its scorches hold no cell, no mark or no vertex, or a number not finite.
    #[error("its scorch marks do not hold")]
    Scorches,
    /// The system of this name holds a number not finite, or keys out of order, or none.
    #[error("the particle system `{0}` holds a number not finite or keys out of order")]
    System(DeclaredName),
    /// An entry of the list of this name holds a number not finite, or its shake, a pulse, a
    /// scorch or a tracer does not hold, a scorch of a cell the file's marks do not hold or of a
    /// file of no marks among them.
    #[error("the effect `{0}` holds a number not finite or a felt part that does not hold")]
    List(DeclaredName),
    /// A list or a system names a system of this name, which the file does not hold.
    #[error("the particle system `{0}` is named and not held")]
    Unknown(DeclaredName),
    /// The sound of this name holds no file, a volume, a share or a pitch past its bounds, or a
    /// range whose silence is not past its full volume.
    #[error("the sound `{0}` does not hold")]
    Sound(DeclaredName),
    /// A list names a sound of this name, which the file does not hold.
    #[error("the sound `{0}` is named and not held")]
    UnknownSound(DeclaredName),
}

/// Why a sound file is none the client plays (12-client.md, The listener is the game's
/// microphone; 12-client.md, Music by a choice).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SoundFileError {
    /// A class's volume is past 0 to 1.
    #[error("a volume is past 0 to 1")]
    Volume,
    /// The listener's height is below 0 or not finite, or its share past 0 to 1.
    #[error("the listener's place does not hold")]
    Listener,
    /// The zoom's far is not past its near, its near below 0, or its boost past 0 to 1.
    #[error("the zoom's boost does not hold")]
    Zoom,
    /// The playlist of this value holds no track.
    #[error("the playlist of `{0}` holds no track")]
    Playlist(DeclaredName),
    /// This piece of music's volume is past 0 to 1.
    #[error("the volume of the music `{0}` is past 0 to 1")]
    ModeMusic(DeclaredName),
    /// The announcer holds this many announcements, past its most.
    #[error("the announcer holds {0} announcements, past its most")]
    Announcements(usize),
    /// The announcement at this place tests an empty list of tags or actions.
    #[error("the announcement at {0} tests nothing")]
    Untested(usize),
    /// The announcement at this place gives a value a voice of no sound.
    #[error("the announcement at {0} gives a value no sound")]
    Voiceless(usize),
}

/// Why a fog file is none the client draws (12-client.md, The fog is the one material's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FogFileError {
    /// A seen cell keeps less light than an explored one, or an explored one than a shrouded one.
    #[error("a seen cell is darker than an explored one, or an explored one than a shrouded one")]
    Order,
}

/// Why a terrain file is none the client draws (12-client.md, Client): a shape, an index, a
/// number or a rectangle past what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TerrainFileError {
    /// Its grid has fewer than two columns, or its ground quads fill no whole rows of its cells.
    #[error("its ground quads fill no whole rows of its cells")]
    Shape,
    /// An overlay, by its index, names a cell past the ground's.
    #[error("overlay {0} names a cell past the ground's")]
    Cell(usize),
    /// A texture coordinate is not finite.
    #[error("a texture coordinate is not finite")]
    Coordinate,
    /// A decal's point is not finite.
    #[error("a decal's point is not finite")]
    Point,
    /// A decal triangle, by its index, names a vertex past the decals'.
    #[error("decal triangle {0} names a vertex past the decals'")]
    Triangle(usize),
    /// A side of its texture is past `TerrainTexture::MOST_SIDE`.
    #[error("a side of its texture is past the longest a terrain texture has")]
    TextureSize,
    /// Its texture has no texel, or no level, or more levels than its sides halve to.
    #[error("its texture has no texel or no level, or more levels than its sides hold")]
    Texture,
    /// A copy, by its index, lies past the texture, or its place or size lies off the texels its
    /// last level halves to.
    #[error("copy {0} lies past the texture or off its levels' texels")]
    Copy(usize),
    /// A border wrap, by its index, lies past the texture, is wider than its rectangle, or lies
    /// off the texels its last level halves to.
    #[error("border wrap {0} lies past the texture, is too wide, or lies off its levels' texels")]
    Wrap(usize),
    /// A factor of its surface is not from 0 to 1.
    #[error("a factor of its surface is not from 0 to 1")]
    Surface,
    /// A water surface's color is not from 0 to 1.
    #[error("a water surface's color is not from 0 to 1")]
    WaterColor,
    /// A water surface's flow, point or coordinate is not finite, or an opacity is not from 0
    /// to 1.
    #[error("a water surface's flow, point, coordinate or opacity does not hold")]
    WaterVertex,
    /// A water surface's triangle, by its index, names a vertex past the surface's.
    #[error("water triangle {0} names a vertex past its surface's")]
    WaterTriangle(usize),
}

/// Why a decal is none the ground shows (12-client.md, A radius is a decal on the ground).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RadiusDecalError {
    /// Its opacity is below 0 or past 1.
    #[error("its opacity is below 0 or past 1")]
    Opacity,
}

/// Why a map's weather is none that falls (12-client.md, Weather falls about the camera).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MapWeatherError {
    /// Its side, its spacing or its speed is none or less.
    #[error("its side, spacing or speed is none or less")]
    NotPositive,
    /// Its sway or its size is below 0.
    #[error("its sway or its size is below 0")]
    Negative,
    /// Its least pixels are below 0 or past its most.
    #[error("its least pixels are below 0 or past its most")]
    Pixels,
    /// Its box holds more columns than `MapWeather::HALF_COLUMNS` each way of its middle.
    #[error("its box holds too many columns")]
    Columns,
}

/// Why a look's sway is none a drawing sways by (12-client.md, A drawing sways in the breeze).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SwayLookError {
    /// Its way has no length.
    #[error("its way has no length")]
    Toward,
    /// Its period is none or less.
    #[error("its period is none or less")]
    Period,
    /// Its spread is below 0 or from 2 up.
    #[error("its spread is below 0 or from 2 up")]
    Spread,
}

/// Why a texture of the package is none a composed texture takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TextureLevelsError {
    /// It starts with no KTX2 identifier.
    #[error("it is no KTX2 file")]
    NotKtx2,
    /// A field or a level runs past its end.
    #[error("it runs past its end")]
    Short,
    /// Its format, by its Vulkan number, is none of `R8G8B8A8_SRGB` and BC1 to BC3's sRGB.
    #[error("its format {0} is none of R8G8B8A8_SRGB and BC1 to BC3's sRGB")]
    Format(u32),
    /// It is no 2D texture of texels, one face and no layers, or its data is supercompressed.
    #[error("it is no plain 2D texture")]
    NotPlain,
    /// It holds fewer levels than are wanted of it.
    #[error("it has {held} levels, fewer than {wanted}")]
    Levels { held: u32, wanted: u32 },
    /// A level, by its number, is not its size's bytes.
    #[error("level {0} is not its size's bytes")]
    LevelBytes(u32),
}

/// Why a list of colors is no mode's teams': of its colors file, or of what an import writes as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ColorsFileError {
    /// It gives no team's color.
    #[error("it gives no team's color")]
    None,
    /// It gives more teams' colors, its count, than `ColorsFile::MOST`.
    #[error("it gives {0} teams' colors, more than 256")]
    TooMany(usize),
}

/// Why a pair of times is no span a client draws a time from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SpanError {
    /// Its least is below 0.
    #[error("its least is below 0")]
    Negative,
    /// Its least passes its most.
    #[error("its least passes its most")]
    Inverted,
}

/// A shudder or a spin's change whose period, or a shudder whose distance, is none or less.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("its period or its distance is none or less")]
pub struct NotPositive;

/// An upgrade's panel that places no button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("an upgrade's panel places no button")]
pub struct EmptyUpgrade;

/// A place of the command panel given two buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the panel's place {0} holds two buttons")]
pub struct CrowdedPlace(pub NonZeroU8);

/// Why a list of windows is no layout: a package's layout file, or what an import writes as one.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LayoutError {
    /// It holds no window.
    #[error("it holds no window")]
    NoWindow,
    /// It holds more windows, its count, than `LayoutFile::MOST`.
    #[error("it holds {0} windows, more than 65,536")]
    TooMany(usize),
    /// The window at this place names a parent at or after it.
    #[error("window {0} names a parent at or after it")]
    ParentAfter(usize),
    /// Two windows take this name.
    #[error("two windows named {0}")]
    Twice(DeclaredName),
    /// The text of the window at this place has a size that is not finite and above 0.
    #[error("window {0}'s text has a size that is not finite and above 0")]
    TextSize(usize),
    /// The slider at this place has a least value not below its most.
    #[error("slider {0}'s least value is not below its most")]
    SliderRange(usize),
    /// The list at this place has no column, a column of no width, or columns past its width.
    #[error("list {0}'s columns are none, one of no width, or past its width")]
    Columns(usize),
    /// The slider or the scroll bar at this place pages no share or more than all of its range.
    #[error("slider or scroll bar {0} pages none or more than all of its range")]
    Page(usize),
    /// The list at this place has no text, whose size its rows take.
    #[error("list {0} has no text for its rows")]
    ListText(usize),
}

/// Why an end file's score screen is none the client shows: a package's, or what an import writes
/// as one.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EndFileError {
    /// Its score screen has no row.
    #[error("its score screen has no row")]
    NoRow,
    /// Two cells of a row show this tally.
    #[error("two cells of a row show the tally {0}")]
    TallyTwice(DeclaredName),
    /// A row's cells differ from its first row's tallies, in order.
    #[error("row {0} shows other tallies than the first")]
    OtherTallies(usize),
    /// Two groups of one relation take the players of this pick.
    #[error("two groups of one relation take the pick {0}")]
    PickTwice(DeclaredName),
}

/// Why a shell file, or its main menu, is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ShellFileError {
    /// A button shows this window, none of the menu's drop-downs.
    #[error("a button shows {0}, none of the menu's drop-downs")]
    NoMenu(DeclaredName),
    /// Two buttons are of this window.
    #[error("two buttons are of the window {0}")]
    ButtonTwice(DeclaredName),
    /// The menu names this drop-down twice.
    #[error("the menu names the drop-down {0} twice")]
    MenuTwice(DeclaredName),
    /// A button opens the match setup, and the file holds none.
    #[error("the button {0} opens a match setup the shell lacks")]
    NoSetup(DeclaredName),
    /// A button opens the options menu, and the file holds none.
    #[error("the button {0} opens an options menu the shell lacks")]
    NoOptions(DeclaredName),
    /// A button opens the lobby, and the file holds none.
    #[error("the button {0} opens a lobby the shell lacks")]
    NoLobby(DeclaredName),
    /// A button picks this campaign, which the file lacks.
    #[error("a button picks the campaign {0}, which the shell lacks")]
    NoCampaign(DeclaredName),
    /// A button plays the picked campaign, and the file holds none.
    #[error("the button {0} plays a campaign of a shell of none")]
    NoCampaigns(DeclaredName),
    /// The file names this campaign twice.
    #[error("the shell names the campaign {0} twice")]
    CampaignTwice(DeclaredName),
    /// This campaign holds no mission.
    #[error("the campaign {0} holds no mission")]
    NoMission(DeclaredName),
}

/// Why a shell file's lobby is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LobbyMenuError {
    /// The lobby binds this window twice.
    #[error("the lobby binds the window {0} twice")]
    WindowTwice(DeclaredName),
}

/// Why a share of a player's setting is refused.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum SettingsFileError {
    /// The share is not a number from 0 to the most a share is.
    #[error("the share {share} of `{}` is not a number from 0 to 10", setting.name())]
    Share { setting: PlayerSetting, share: f32 },
    /// The file names this many relays, past the 16 a lobby reads.
    #[error("{0} relays, past the 16 a lobby reads")]
    Relays(usize),
    /// The file names this relay twice.
    #[error("the relay {0} is named twice")]
    RelayTwice(RelayUrl),
}

/// Why a shell file's options menu is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OptionsMenuError {
    /// The slider of this window takes as the mode's own a value that is not a number above 0.
    #[error("the slider {0} takes no number above 0 as the mode's own")]
    Own(DeclaredName),
    #[error("two sliders set `{}`", .0.name())]
    SettingTwice(PlayerSetting),
    /// The menu binds this window of its layout twice.
    #[error("the window {0} is bound twice")]
    WindowTwice(DeclaredName),
}

/// Why a shell file's match setup is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SetupMenuError {
    #[error("the setup has no player slot")]
    NoSlot,
    #[error("the first player slot, the player's own, picks a player")]
    OwnPlayer,
    /// The slot at `slot` has `windows` windows of picks, for the setup's `picks` choices.
    #[error("player slot {slot} has {windows} windows of picks for {picks} choices")]
    Picks {
        slot: usize,
        windows: usize,
        picks: usize,
    },
    #[error("a player slot past the first picks no player")]
    NoPlayer,
    /// The first of its players is a bot, or it offers none.
    #[error("the first player a slot offers is none")]
    NoEmptyPlayer,
    #[error("the map has {starts} starts of {values} values, and its list shows {listed}")]
    Starts {
        starts: usize,
        values: usize,
        listed: usize,
    },
    /// The setup or its map list binds this window of its layout twice.
    #[error("the window {0} is bound twice")]
    WindowTwice(DeclaredName),
}

/// Why a map's preview is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MapPreviewError {
    #[error("the map has no start")]
    NoStart,
    /// The start of this number, from 1, is off the map's picture.
    #[error("start {0} is off the map's picture")]
    StartOff(usize),
}
