use std::collections::BTreeMap;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniText;

/// What the import reads of Zero Hour's `ControlBarScheme.ini` files, as
/// `ControlBarSchemeManager` reads them: each scheme by its name, of either case; a later block of
/// a scheme's name starts it again, as `newControlBarScheme` resets it.
#[derive(Debug, Default)]
pub(crate) struct ControlBarSchemeIni {
    schemes: BTreeMap<String, ControlBarScheme>,
}

/// What the import reads of a scheme: its name, as its block spells it, its `Side`, the resolution it is made for,
/// `ScreenCreationRes`, the color of a button's clock, `BuildUpClockColor`, `DEFAULT_CLOCK` until
/// its block sets it, as `ControlBarScheme::reset` sets it, its image parts, in order, and what it
/// sets of each window of the bar, as `ControlBarScheme::init` sets them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ControlBarScheme {
    pub(crate) name: String,
    pub(crate) side: Option<String>,
    pub(crate) resolution: [i32; 2],
    pub(crate) clock: [u8; 4],
    pub(crate) parts: Vec<SchemePart>,
    pub(crate) windows: BTreeMap<SchemeWindow, SchemeLook>,
}

/// A window of the control bar whose looks or place a scheme sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SchemeWindow {
    Options,
    IdleWorker,
    Chat,
    Beacon,
    General,
    Toggle,
    UnderAttack,
    Money,
    PowerBar,
    ExpBar,
    RightHud,
}

/// What a scheme sets of a window: the image of each state, by a mapped image's name, and its
/// upper left and lower right corners, at the scheme's resolution; each none where it sets none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SchemeLook {
    pub(crate) enabled: Option<String>,
    pub(crate) disabled: Option<String>,
    pub(crate) hilite: Option<String>,
    pub(crate) upper_left: Option<[i32; 2]>,
    pub(crate) lower_right: Option<[i32; 2]>,
}

/// Which of a window's looks a field sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LookField {
    Enabled,
    Disabled,
    Hilite,
    UpperLeft,
    LowerRight,
}

/// An `ImagePart` of a scheme: its `Position` and `Size` at its scheme's resolution, its
/// `ImageName`, a mapped image's, and its `Layer`, from 0 on top to 5 at the bottom, as
/// `parseImagePart` reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SchemePart {
    pub(crate) position: [i32; 2],
    pub(crate) size: [i32; 2],
    pub(crate) image: Option<String>,
    pub(crate) layer: i32,
}

/// The color of a button's clock of no scheme, black at alpha 100, as `ControlBar::init` and
/// `ControlBarScheme::reset` set `GameMakeColor(0,0,0,100)`.
pub(crate) const DEFAULT_CLOCK: [u8; 4] = [0, 0, 0, 100];

/// The fields of the windows' looks a scheme sets, each folded to lowercase, as
/// `ControlBarScheme::init` and the stage it starts in give them: a button's image enabled,
/// highlighted and disabled; the minimizing button's, `ButtonLarge`'s, of a bar shown whole, its
/// `ToggleButtonDown` images; the attack's light, enabled and, as its disabled, highlighted; the
/// right HUD's image of no portrait; and the corners of each. A button's pushed image is not read:
/// the client draws no pushed state.
const LOOK_FIELDS: [(&str, SchemeWindow, LookField); 39] = [
    (
        "optionsbuttonenable",
        SchemeWindow::Options,
        LookField::Enabled,
    ),
    (
        "optionsbuttonhightlited",
        SchemeWindow::Options,
        LookField::Hilite,
    ),
    (
        "optionsbuttondisabled",
        SchemeWindow::Options,
        LookField::Disabled,
    ),
    ("optionsul", SchemeWindow::Options, LookField::UpperLeft),
    ("optionslr", SchemeWindow::Options, LookField::LowerRight),
    (
        "idleworkerbuttonenable",
        SchemeWindow::IdleWorker,
        LookField::Enabled,
    ),
    (
        "idleworkerbuttonhightlited",
        SchemeWindow::IdleWorker,
        LookField::Hilite,
    ),
    (
        "idleworkerbuttondisabled",
        SchemeWindow::IdleWorker,
        LookField::Disabled,
    ),
    ("workerul", SchemeWindow::IdleWorker, LookField::UpperLeft),
    ("workerlr", SchemeWindow::IdleWorker, LookField::LowerRight),
    ("buddybuttonenable", SchemeWindow::Chat, LookField::Enabled),
    (
        "buddybuttonhightlited",
        SchemeWindow::Chat,
        LookField::Hilite,
    ),
    (
        "buddybuttondisabled",
        SchemeWindow::Chat,
        LookField::Disabled,
    ),
    ("chatul", SchemeWindow::Chat, LookField::UpperLeft),
    ("chatlr", SchemeWindow::Chat, LookField::LowerRight),
    (
        "beaconbuttonenable",
        SchemeWindow::Beacon,
        LookField::Enabled,
    ),
    (
        "beaconbuttonhightlited",
        SchemeWindow::Beacon,
        LookField::Hilite,
    ),
    (
        "beaconbuttondisabled",
        SchemeWindow::Beacon,
        LookField::Disabled,
    ),
    ("beaconul", SchemeWindow::Beacon, LookField::UpperLeft),
    ("beaconlr", SchemeWindow::Beacon, LookField::LowerRight),
    (
        "generalbuttonenable",
        SchemeWindow::General,
        LookField::Enabled,
    ),
    (
        "generalbuttonhightlited",
        SchemeWindow::General,
        LookField::Hilite,
    ),
    (
        "generalbuttondisabled",
        SchemeWindow::General,
        LookField::Disabled,
    ),
    ("generalul", SchemeWindow::General, LookField::UpperLeft),
    ("generallr", SchemeWindow::General, LookField::LowerRight),
    (
        "togglebuttondownon",
        SchemeWindow::Toggle,
        LookField::Enabled,
    ),
    (
        "togglebuttondownin",
        SchemeWindow::Toggle,
        LookField::Hilite,
    ),
    ("minmaxul", SchemeWindow::Toggle, LookField::UpperLeft),
    ("minmaxlr", SchemeWindow::Toggle, LookField::LowerRight),
    (
        "uattackbuttonenable",
        SchemeWindow::UnderAttack,
        LookField::Enabled,
    ),
    (
        "uattackbuttonhightlited",
        SchemeWindow::UnderAttack,
        LookField::Disabled,
    ),
    ("uattackul", SchemeWindow::UnderAttack, LookField::UpperLeft),
    (
        "uattacklr",
        SchemeWindow::UnderAttack,
        LookField::LowerRight,
    ),
    ("moneyul", SchemeWindow::Money, LookField::UpperLeft),
    ("moneylr", SchemeWindow::Money, LookField::LowerRight),
    ("powerbarul", SchemeWindow::PowerBar, LookField::UpperLeft),
    ("powerbarlr", SchemeWindow::PowerBar, LookField::LowerRight),
    (
        "expbarforegroundimage",
        SchemeWindow::ExpBar,
        LookField::Enabled,
    ),
    ("righthudimage", SchemeWindow::RightHud, LookField::Enabled),
];

impl SchemePart {
    /// The layer it draws in: its own, or the top, 0, for one past the six, as `addImage` moves it.
    pub(crate) const fn drawn_layer(&self) -> i32 {
        if self.layer >= 0 && self.layer <= 5 {
            self.layer
        } else {
            0
        }
    }
}

impl ControlBarScheme {
    /// The scheme `name` of no field, as `ControlBarScheme::reset` leaves one.
    fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            side: None,
            resolution: [0; 2],
            clock: DEFAULT_CLOCK,
            parts: Vec::new(),
            windows: BTreeMap::new(),
        }
    }
}

/// What a scheme's block reads into at a line: the scheme's own fields, an image part's, or an
/// `AnimatingPart`'s, which the import does not read, at its depth of blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SchemeBlock {
    Own,
    Part,
    Animating(usize),
}

impl ControlBarSchemeIni {
    /// Reads one INI file of `ControlBarScheme` blocks, each holding blocks of `ImagePart` and of
    /// `AnimatingPart`, which holds its own `ImagePart`, each up to its `End`; an error for an
    /// `End` outside a block, another line there, a field of no value or of a value it does not
    /// hold, or a block the file ends inside.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let lines = text.lines();
        let mut open: Option<(String, ControlBarScheme)> = None;
        let mut block = SchemeBlock::Own;
        for line in lines.iter() {
            let Some((_, scheme)) = &mut open else {
                match line.word() {
                    "controlbarscheme" => {
                        let name = line.value()?;
                        open = Some((name.to_ascii_lowercase(), ControlBarScheme::named(name)));
                    }
                    "end" => return Err(IniError::StrayEnd { line: line.number }),
                    _ => return Err(IniError::NotBlock { line: line.number }),
                }
                continue;
            };
            let word = line.word();
            match (block, word) {
                (SchemeBlock::Animating(depth), "imagepart" | "animatingpart") => {
                    block = SchemeBlock::Animating(depth + 1);
                }
                (SchemeBlock::Animating(0) | SchemeBlock::Part, "end") => {
                    block = SchemeBlock::Own;
                }
                (SchemeBlock::Animating(depth), "end") => block = SchemeBlock::Animating(depth - 1),
                (SchemeBlock::Animating(_), _) => {}
                (SchemeBlock::Part, _) => {
                    let part = scheme.parts.last_mut().expect("a part is open");
                    match word {
                        "position" => part.position = line.int_coord(["X", "Y"])?,
                        "size" => part.size = line.int_coord(["X", "Y"])?,
                        "imagename" => part.image = Some(line.value()?.to_owned()),
                        "layer" => part.layer = line.int()?,
                        _ => {}
                    }
                }
                (SchemeBlock::Own, "imagepart") => {
                    scheme.parts.push(SchemePart::default());
                    block = SchemeBlock::Part;
                }
                (SchemeBlock::Own, "animatingpart") => block = SchemeBlock::Animating(0),
                (SchemeBlock::Own, "end") => {
                    let (name, scheme) = open.take().expect("a block is open");
                    self.schemes.insert(name, scheme);
                }
                (SchemeBlock::Own, "side") => scheme.side = Some(line.value()?.to_owned()),
                (SchemeBlock::Own, "screencreationres") => {
                    scheme.resolution = line.int_coord(["X", "Y"])?;
                }
                (SchemeBlock::Own, "buildupclockcolor") => scheme.clock = line.color_int()?,
                (SchemeBlock::Own, _) => {
                    let Some(&(_, window, field)) =
                        LOOK_FIELDS.iter().find(|(own, ..)| *own == word)
                    else {
                        continue;
                    };
                    let look = scheme.windows.entry(window).or_default();
                    let image = || line.value().map(str::to_owned);
                    match field {
                        LookField::Enabled => look.enabled = Some(image()?),
                        LookField::Disabled => look.disabled = Some(image()?),
                        LookField::Hilite => look.hilite = Some(image()?),
                        LookField::UpperLeft => look.upper_left = Some(line.int_coord(["X", "Y"])?),
                        LookField::LowerRight => {
                            look.lower_right = Some(line.int_coord(["X", "Y"])?);
                        }
                    }
                }
            }
        }
        if open.is_some() {
            return Err(IniError::Unclosed);
        }
        Ok(())
    }

    /// The scheme of the side `side`, of either case, as `setControlBarSchemeByPlayer` takes it:
    /// of those of the side, the first of the widest resolution; else the scheme `Default`; none
    /// when it lacks both.
    pub(crate) fn of_side(&self, side: &str) -> Option<&ControlBarScheme> {
        let mut found: Option<&ControlBarScheme> = None;
        for scheme in self.schemes.values() {
            let of_side = scheme
                .side
                .as_deref()
                .is_some_and(|own| own.eq_ignore_ascii_case(side));
            if of_side && found.is_none_or(|found| found.resolution[0] < scheme.resolution[0]) {
                found = Some(scheme);
            }
        }
        found.or_else(|| self.schemes.get("default"))
    }

    /// Its schemes, in the order of their names in lowercase.
    pub(crate) fn schemes(&self) -> impl Iterator<Item = &ControlBarScheme> {
        self.schemes.values()
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// `Data\INI\ControlBarScheme.ini` of the fixture install: America's scheme, its clock of
    /// alpha 160, its options button's images, of which the pushed is not read, and corners, the
    /// right HUD's image, a part of layer 4, an animating part, which is not read, a part of layer
    /// 1, and a part of layer 9, drawn at the top; and the observer's, of no field.
    pub(crate) const CONTROL_BAR_SCHEMES: &str = "ControlBarScheme America8x6\r
  ScreenCreationRes X:800 Y:600\r
  Side America\r
  BuildUpClockColor R:0 G:0 B:0 A:160\r
  OptionsButtonEnable SAOptions\r
  OptionsButtonHightlited SAOptionsH\r
  OptionsButtonPushed SAOptionsP\r
  OptionsUL X:184 Y:490\r
  OptionsLR X:220 Y:514\r
  RightHUDImage SAOptions\r
  ImagePart\r
    Position X:0 Y:408\r
    Size X:800 Y:191\r
    ImageName InGameUIAmericaBase\r
    Layer 4 ;; layer means how deep the image will be drawn\r
  End\r
  AnimatingPart\r
    ImagePart\r
      Position X:1 Y:2\r
      Size X:3 Y:4\r
      ImageName SAFront\r
      Layer 4\r
    End\r
    Duration 100\r
  End\r
  ImagePart\r
    Position X:0 Y:400\r
    Size X:800 Y:8\r
    ImageName SAFront\r
    Layer 1\r
  End\r
  ImagePart\r
    Position X:10 Y:20\r
    Size X:30 Y:40\r
    ImageName SAOptionsH\r
    Layer 9\r
  End\r
End\r
ControlBarScheme Observer8x6\r
  ScreenCreationRes X:800 Y:600\r
  Side Observer\r
End\r
";
}

#[cfg(test)]
mod tests;
