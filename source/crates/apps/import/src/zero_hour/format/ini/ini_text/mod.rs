use std::iter;
use std::ops::Range;

use campfire_client_files::Spread;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::latin_1;

/// An INI file's text, as the game reads it: bytes as Latin-1 chars, each kept as one, and the
/// same folded to ASCII lowercase, at the same offsets, as the game matches a keyword.
#[derive(Debug)]
pub(crate) struct IniText {
    text: String,
    lower: String,
}

/// An INI file's lines that hold a token, read once: every token in one list, and each line its
/// run of them, so a line allocates nothing.
#[derive(Debug)]
pub(crate) struct IniLines<'a> {
    tokens: Vec<&'a str>,
    lines: Vec<LineTokens<'a>>,
}

/// A line's number, its run in its file's tokens, and its first token folded to lowercase.
#[derive(Debug, Clone)]
struct LineTokens<'a> {
    number: usize,
    tokens: Range<usize>,
    word: &'a str,
}

/// A field's list of flags, as `INI::parseBitString32` and `KindOf` read it: `NONE`, which clears
/// every flag and ends the list; names, which clear every flag and set those; or names of `+` and
/// `-`, which set and clear those and keep the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FlagList<'a> {
    Clear,
    Only(Vec<&'a str>),
    Change(Vec<FlagChange<'a>>),
}

/// A set of flags a field's list changes, as `IniLine::set_flags` changes it: it empties, and it
/// sets or clears one flag by its name, of either case, false for a name it refuses.
pub(crate) trait FlagSet {
    fn clear(&mut self);
    fn set(&mut self, name: &str, on: bool) -> bool;
}

/// A flag a list of `+` and `-` sets, or clears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FlagChange<'a> {
    pub(crate) name: &'a str,
    pub(crate) set: bool,
}

/// A block at an INI file's top, as the game's `INI::load` reads one: its first line, which
/// names its kind and, but for a block of one instance, its name, and its lines up to its
/// `End`.
#[derive(Debug)]
pub(crate) struct IniBlock<'a> {
    pub(crate) head: IniLine<'a>,
    pub(crate) fields: Vec<IniLine<'a>>,
}

/// A list of a file of lists, as the effect lists' and the creation lists' are: its name, its
/// head's second token, and its nuggets, each a block of a head word and its fields.
#[derive(Debug)]
pub(crate) struct IniList<'a> {
    pub(crate) name: &'a str,
    pub(crate) nuggets: Vec<IniBlock<'a>>,
}

/// Which blocks a file's top holds: blocks of one kind alone, so any other line there is an
/// error, or blocks of any kind, as a file of several kinds holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockKinds<'k> {
    /// The kind, folded to lowercase.
    One(&'k str),
    Any,
}

/// A line of an INI file that holds a token: its number, from 1, and its tokens, as the game's
/// reader splits them: the text before a `;`, cut at every `=` and every char up to a space.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IniLine<'a> {
    pub(crate) number: usize,
    pub(crate) tokens: &'a [&'a str],
    word: &'a str,
}

impl IniText {
    pub(crate) fn of(bytes: &[u8]) -> Self {
        let text = latin_1::text(bytes);
        let lower = text.to_ascii_lowercase();
        Self { text, lower }
    }

    /// Its lines that hold a token, in order. The lowercase text splits as the text does, as
    /// folding changes no byte the split reads.
    pub(crate) fn lines(&self) -> IniLines<'_> {
        let mut tokens = Vec::new();
        let mut lines = Vec::new();
        let split = Self::split(&self.text).zip(Self::split(&self.lower));
        for (at, (raw, lower)) in split.enumerate() {
            let start = tokens.len();
            tokens.extend(raw);
            let mut lower = lower;
            if let Some(word) = lower.next() {
                lines.push(LineTokens {
                    number: at + 1,
                    tokens: start..tokens.len(),
                    word,
                });
            }
        }
        IniLines { tokens, lines }
    }

    /// The tokens of each line of `text`, as the game's reader splits them.
    fn split(text: &str) -> impl Iterator<Item = impl Iterator<Item = &str>> {
        text.split('\n').map(|raw| {
            let content = raw.split(';').next().unwrap_or_default();
            content
                .split(|c: char| c <= ' ' || c == '=')
                .filter(|token| !token.is_empty())
        })
    }
}

impl IniLines<'_> {
    /// Its lines, in order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = IniLine<'_>> {
        self.lines.iter().map(|line| IniLine {
            number: line.number,
            tokens: &self.tokens[line.tokens.clone()],
            word: line.word,
        })
    }

    /// Its blocks of `kinds`, in order, each up to its next line of `End`, until the first
    /// error: an `End` at the top, a line there of a kind `kinds` does not hold, or a block the
    /// file ends inside.
    pub(crate) fn blocks(
        &self,
        kinds: BlockKinds<'_>,
    ) -> impl Iterator<Item = Result<IniBlock<'_>, IniError>> {
        let mut lines = self.iter();
        let mut failed = false;
        iter::from_fn(move || {
            if failed {
                return None;
            }
            let block = block(lines.next()?, &mut lines, kinds);
            failed = block.is_err();
            Some(block)
        })
    }
}

impl<'a> IniLines<'a> {
    /// The fields of each block whose head's word is `word`, wherever it stands, up to its next
    /// `End`, in order, as the game finds a block of a map's `map.ini` among others whose modules
    /// it does not read: no other block's line holds the word.
    pub(crate) fn found_blocks(&'a self, word: &'a str) -> impl Iterator<Item = Vec<IniLine<'a>>> {
        let mut lines = self.iter();
        iter::from_fn(move || {
            lines.by_ref().find(|line| line.word() == word)?;
            Some(
                lines
                    .by_ref()
                    .take_while(|line| line.word() != "end")
                    .collect(),
            )
        })
    }

    /// Its lists of the head word `kind`, in order, each of nuggets, each a block up to its
    /// `End`, until the first error: an `End` or another line outside a list, a list's head of
    /// no name, or a list the file ends inside. A line inside a nugget for which `inner` holds
    /// opens a block of its own, whose head and `End` are dropped and whose lines stay its
    /// nugget's fields.
    pub(crate) fn lists(
        &'a self,
        kind: &str,
        inner: fn(&IniLine<'_>) -> bool,
    ) -> impl Iterator<Item = Result<IniList<'a>, IniError>> {
        let mut lines = self.iter();
        let mut failed = false;
        iter::from_fn(move || {
            if failed {
                return None;
            }
            let list = list(lines.next()?, &mut lines, kind, inner);
            failed = list.is_err();
            Some(list)
        })
    }
}

impl IniBlock<'_> {
    /// Its name, its first line's second token.
    pub(crate) fn name(&self) -> Result<&str, IniError> {
        self.head.tokens.get(1).copied().ok_or(IniError::NoName {
            line: self.head.number,
        })
    }
}

impl<'a> IniLine<'a> {
    /// Its first token, folded to lowercase, as the game matches a keyword.
    pub(crate) const fn word(&self) -> &'a str {
        self.word
    }

    /// The value of a field of yes or no, of either case, as `INI::scanBool` reads it.
    pub(crate) fn yes(&self) -> Result<bool, IniError> {
        let value = self.value()?;
        if value.eq_ignore_ascii_case("yes") {
            Ok(true)
        } else if value.eq_ignore_ascii_case("no") {
            Ok(false)
        } else {
            Err(IniError::Bool { line: self.number })
        }
    }

    /// The value of a field of a whole number: its longest prefix of one, as `sscanf`'s `%d`
    /// reads it, the rest of the token ignored.
    pub(crate) fn int(&self) -> Result<i32, IniError> {
        IniLine::int_of(self.value()?, self.number)
    }

    /// `value`'s longest prefix of a whole number, as `int` reads a field's, of the line `line`.
    fn int_of(value: &str, line: usize) -> Result<i32, IniError> {
        let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
        let end = value.len() - digits.len() + IniLine::digits(digits);
        value[..end]
            .parse()
            .map_err(|error| IniError::Number { line, error })
    }

    /// The value of a field of a real number: its longest prefix of one, as `sscanf`'s `%f` and
    /// the game's `from_chars` read it, the rest of the token ignored, so a token of `40v.0` is
    /// 40; or the whole token, for one of infinity or of no number.
    pub(crate) fn real(&self) -> Result<f32, IniError> {
        IniLine::real_of(self.value()?, self.number)
    }

    /// The value of a field of a percent as a fraction of 1, as `parsePercentToReal` reads `90`
    /// and `90%`.
    pub(crate) fn percent(&self) -> Result<f32, IniError> {
        Ok(self.real()? / 100.0)
    }

    /// The percent of its token at `at` as a fraction of 1, as `percent` reads a field's value.
    pub(crate) fn percent_at(&self, at: usize) -> Result<f32, IniError> {
        Ok(self.real_at(at)? / 100.0)
    }

    /// The whole number of its token at `at`, as `int` reads a field's value.
    pub(crate) fn int_at(&self, at: usize) -> Result<i32, IniError> {
        let token = self
            .tokens
            .get(at)
            .ok_or(IniError::NoValue { line: self.number })?;
        IniLine::int_of(token, self.number)
    }

    /// The real number of its token at `at`, as `real` reads a field's value.
    pub(crate) fn real_at(&self, at: usize) -> Result<f32, IniError> {
        let token = self
            .tokens
            .get(at)
            .ok_or(IniError::NoValue { line: self.number })?;
        IniLine::real_of(token, self.number)
    }

    /// The value of a field of a coordinate, as `INI::parseCoord3D` reads it: each of `labels` in
    /// order, of either case, then its real number, its tokens cut at every `:` as well, as
    /// `INI::getNextSubToken` cuts them, so `X:-18.0` and `X: -18.0` are alike.
    pub(crate) fn coord<const N: usize>(&self, labels: [&str; N]) -> Result<[f32; N], IniError> {
        self.labelled(labels, IniLine::real_of)
    }

    /// The value of a field of whole numbers by label, as `INI::parseRGBColor` reads `R:100
    /// G:114 B:245`: the labels as `coord` reads them, each number as `scanInt` reads it.
    pub(crate) fn int_coord<const N: usize>(
        &self,
        labels: [&str; N],
    ) -> Result<[i32; N], IniError> {
        self.labelled(labels, IniLine::int_of)
    }

    /// The value of a color field of whole numbers, as `INI::parseColorInt` reads `R:0 G:0 B:0
    /// A:160`: the labels as `coord` reads them, its alpha 255 when the line ends before `A`, each
    /// channel from 0 to 255.
    pub(crate) fn color_int(&self) -> Result<[u8; 4], IniError> {
        let parts = (self.tokens[1..].iter())
            .flat_map(|&token| token.split(':'))
            .filter(|part| !part.is_empty())
            .count();
        let channels = if parts <= 6 {
            let [red, green, blue] = self.int_coord(["R", "G", "B"])?;
            [red, green, blue, 255]
        } else {
            self.int_coord(["R", "G", "B", "A"])?
        };
        let mut color = [0; 4];
        for (at, channel) in color.iter_mut().zip(channels) {
            *at = u8::try_from(channel).map_err(|_| IniError::Range { line: self.number })?;
        }
        Ok(color)
    }

    /// The value of a color field of three channels, as `INI::parseRGBColor` reads `R:255 G:200
    /// B:0`: each a whole number from 0 to 255; `Range` for one past them.
    pub(crate) fn rgb(&self) -> Result<[u8; 3], IniError> {
        let channels = self.int_coord(["R", "G", "B"])?;
        let mut color = [0; 3];
        for (at, channel) in color.iter_mut().zip(channels) {
            *at = u8::try_from(channel).map_err(|_| IniError::Range { line: self.number })?;
        }
        Ok(color)
    }

    /// The value of a field of names by label, as `parseFactionObjectCreationList` reads
    /// `Faction:America OCL:OCL_Pad`: the labels as `coord` reads them, each name as it stands.
    pub(crate) fn names_by<const N: usize>(
        &self,
        labels: [&str; N],
    ) -> Result<[&'a str; N], IniError> {
        self.labelled(labels, |name, _| Ok(name))
    }

    /// Each of `labels` in order, of either case, then its value, read by `read`, its tokens
    /// cut at every `:` as well.
    fn labelled<T: Copy + Default, const N: usize>(
        &self,
        labels: [&str; N],
        read: fn(&'a str, usize) -> Result<T, IniError>,
    ) -> Result<[T; N], IniError> {
        let mut parts = self.tokens[1..]
            .iter()
            .flat_map(|&token| token.split(':'))
            .filter(|part| !part.is_empty());
        let mut values = [T::default(); N];
        for (label, at) in labels.iter().zip(&mut values) {
            let labelled = parts
                .next()
                .is_some_and(|part| part.eq_ignore_ascii_case(label));
            let value = parts.next().filter(|_| labelled);
            *at = read(
                value.ok_or(IniError::Coord { line: self.number })?,
                self.number,
            )?;
        }
        Ok(values)
    }

    /// `value` as a real number, as `real` reads a field's, of the line `line`.
    pub(crate) fn real_of(value: &str, line: usize) -> Result<f32, IniError> {
        let real = value
            .parse()
            .or_else(|_| value[..IniLine::real_prefix(value)].parse());
        real.map_err(|error| IniError::Real { line, error })
    }

    /// The length of `text`'s longest prefix of a decimal real: a sign, digits with a point
    /// among them or after them, and an exponent of digits.
    fn real_prefix(text: &str) -> usize {
        let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
        let mut at = text.len() - unsigned.len();
        let whole = IniLine::digits(&text[at..]);
        at += whole;
        let mut fraction = 0;
        if let Some(rest) = text[at..].strip_prefix('.') {
            fraction = IniLine::digits(rest);
            at += 1 + fraction;
        }
        if whole + fraction == 0 {
            return 0;
        }
        if let Some(rest) = text[at..].strip_prefix(['e', 'E']) {
            let exponent = rest.strip_prefix(['+', '-']).unwrap_or(rest);
            let digits = IniLine::digits(exponent);
            if digits > 0 {
                at += 1 + rest.len() - exponent.len() + digits;
            }
        }
        at
    }

    /// The count of ASCII digits `text` starts with.
    fn digits(text: &str) -> usize {
        text.bytes().take_while(u8::is_ascii_digit).count()
    }

    /// The list of flags its tokens from the second give; an error for a list that mixes names
    /// with names of `+` or `-`, or `NONE` with either.
    pub(crate) fn flags(&self) -> Result<FlagList<'_>, IniError> {
        let mixed = IniError::MixedFlags { line: self.number };
        let mut only = Vec::new();
        let mut changes = Vec::new();
        for &flag in &self.tokens[1..] {
            if flag.eq_ignore_ascii_case("none") {
                if !only.is_empty() || !changes.is_empty() {
                    return Err(mixed);
                }
                return Ok(FlagList::Clear);
            }
            let change = match flag.split_at_checked(1) {
                Some(("+", name)) => Some(FlagChange { name, set: true }),
                Some(("-", name)) => Some(FlagChange { name, set: false }),
                _ => None,
            };
            match change {
                Some(_) if !only.is_empty() => return Err(mixed),
                Some(change) => changes.push(change),
                None if !changes.is_empty() => return Err(mixed),
                None => only.push(flag),
            }
        }
        Ok(if only.is_empty() {
            FlagList::Change(changes)
        } else {
            FlagList::Only(only)
        })
    }

    /// Changes `flags` by its list, as the game's reader does: `NONE` empties them, a list of
    /// names empties them and sets those, and names of `+` and `-` set and clear those and keep
    /// the others; an error for a list `flags` refuses a name of.
    pub(crate) fn set_flags(&self, flags: &mut impl FlagSet) -> Result<(), IniError> {
        let taken = match self.flags()? {
            FlagList::Clear => {
                flags.clear();
                true
            }
            FlagList::Only(names) => {
                flags.clear();
                names.iter().all(|name| flags.set(name, true))
            }
            FlagList::Change(changes) => changes
                .iter()
                .all(|change| flags.set(change.name, change.set)),
        };
        if taken {
            Ok(())
        } else {
            Err(IniError::NotListed { line: self.number })
        }
    }

    /// The value of a field of a random variable, as `INI::parseGameClientRandomVariable` reads
    /// it: its low, its high, and its distribution, uniform when it names none; one the game
    /// draws as 0, `GAUSSIAN`, `TRIANGULAR`, `LOW_BIAS` or `HIGH_BIAS`, is 0
    /// (`GameClientRandomVariable::getValue`).
    pub(crate) fn random(&self) -> Result<Spread, IniError> {
        let spread = Spread {
            low: self.real_at(1)?,
            high: self.real_at(2)?,
        };
        let Some(distribution) = self.tokens.get(3) else {
            return Ok(spread);
        };
        let drawn = |name: &str| distribution.eq_ignore_ascii_case(name);
        if ["CONSTANT", "UNIFORM"].into_iter().any(drawn) {
            Ok(spread)
        } else if ["GAUSSIAN", "TRIANGULAR", "LOW_BIAS", "HIGH_BIAS"]
            .into_iter()
            .any(drawn)
        {
            Ok(Spread::ZERO)
        } else {
            Err(IniError::NotListed { line: self.number })
        }
    }

    /// A field's value, its second token.
    pub(crate) fn value(&self) -> Result<&'a str, IniError> {
        self.tokens
            .get(1)
            .copied()
            .ok_or(IniError::NoValue { line: self.number })
    }

    /// Its value as one of `names`, in either case, with no copy of it: what the name stands
    /// for; `NotListed` for a value of another name.
    pub(crate) fn listed<T: Copy>(&self, names: &[(&str, T)]) -> Result<T, IniError> {
        self.listed_at(1, names)
    }

    /// Its list of the flags `names` names, as `INI::parseDeathTypeFlags` and
    /// `INI::parseVeterancyLevelFlags` read it, a bit by each name's place: from all of them,
    /// `ALL` all, `NONE` none, `+` one more and `-` one less, each name of either case; any other
    /// token fails the read.
    pub(crate) fn flags_from_all(&self, names: &[&str]) -> Result<u32, IniError> {
        debug_assert!(names.len() < 32);
        let all = (1 << names.len()) - 1;
        let mut flags = all;
        for &token in &self.tokens[1..] {
            if token.eq_ignore_ascii_case("all") {
                flags = all;
                continue;
            }
            if token.eq_ignore_ascii_case("none") {
                flags = 0;
                continue;
            }
            let (set, name) = match token.split_at_checked(1) {
                Some(("+", name)) => (true, name),
                Some(("-", name)) => (false, name),
                _ => return Err(IniError::NotListed { line: self.number }),
            };
            let at = names
                .iter()
                .position(|known| name.eq_ignore_ascii_case(known));
            let at = at.ok_or(IniError::NotListed { line: self.number })?;
            if set {
                flags |= 1 << at;
            } else {
                flags &= !(1 << at);
            }
        }
        Ok(flags)
    }

    /// Its token at `at` as one of `names`, as `listed` reads its value.
    pub(crate) fn listed_at<T: Copy>(&self, at: usize, names: &[(&str, T)]) -> Result<T, IniError> {
        let line = self.number;
        let token = self.tokens.get(at).ok_or(IniError::NoValue { line })?;
        let named = names
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(token));
        named
            .map(|&(_, listed)| listed)
            .ok_or(IniError::NotListed { line })
    }

    /// Its value as one of `names`, as `listed` reads it, or `other` for a value of another name,
    /// where the game's list is longer than the names the import tells apart.
    pub(crate) fn listed_or<T: Copy>(&self, names: &[(&str, T)], other: T) -> Result<T, IniError> {
        match self.listed(names) {
            Err(IniError::NotListed { .. }) => Ok(other),
            read => read,
        }
    }

    /// Its value, a name; none for `NONE`, in either case, which names nothing.
    pub(crate) fn named(&self) -> Result<Option<&'a str>, IniError> {
        let value = self.value()?;
        Ok((!value.eq_ignore_ascii_case("none")).then_some(value))
    }

    /// The names of a field of sounds, as `parseSoundsList` reads them, cut at every space, tab,
    /// `,` and `=`.
    pub(crate) fn sounds(&self) -> Vec<String> {
        let tokens = self.tokens[1..].iter().flat_map(|token| token.split(','));
        tokens
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

/// The list of the head word `kind` whose first line is `head`, its nuggets' lines the next of
/// `lines`.
fn list<'a>(
    head: IniLine<'a>,
    lines: &mut impl Iterator<Item = IniLine<'a>>,
    kind: &str,
    inner: fn(&IniLine<'_>) -> bool,
) -> Result<IniList<'a>, IniError> {
    let line = head.number;
    match head.word() {
        "end" => return Err(IniError::StrayEnd { line }),
        word if word != kind => return Err(IniError::NotBlock { line }),
        _ => {}
    }
    let name = head.tokens.get(1).ok_or(IniError::NoName { line })?;
    let mut nuggets = Vec::new();
    let mut nugget: Option<IniBlock<'a>> = None;
    // The blocks open within the nugget.
    let mut depth = 0_u32;
    for line in lines {
        let ends = line.word() == "end";
        match &mut nugget {
            None if ends => return Ok(IniList { name, nuggets }),
            None => {
                nugget = Some(IniBlock {
                    head: line,
                    fields: Vec::new(),
                });
            }
            Some(_) if inner(&line) => depth += 1,
            Some(_) if ends && depth > 0 => depth -= 1,
            Some(_) if ends => nuggets.extend(nugget.take()),
            Some(open) => open.fields.push(line),
        }
    }
    Err(IniError::Unclosed)
}

/// The block whose first line is `head`, its lines the next of `lines`.
fn block<'a>(
    head: IniLine<'a>,
    lines: &mut impl Iterator<Item = IniLine<'a>>,
    kinds: BlockKinds<'_>,
) -> Result<IniBlock<'a>, IniError> {
    let word = head.word();
    if word == "end" {
        return Err(IniError::StrayEnd { line: head.number });
    }
    if let BlockKinds::One(kind) = kinds
        && word != kind
    {
        return Err(IniError::NotBlock { line: head.number });
    }
    let mut fields = Vec::new();
    for line in lines {
        if line.word() == "end" {
            return Ok(IniBlock { head, fields });
        }
        fields.push(line);
    }
    Err(IniError::Unclosed)
}

#[cfg(test)]
mod tests;
