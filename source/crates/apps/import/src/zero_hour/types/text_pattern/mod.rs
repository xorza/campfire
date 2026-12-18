use std::fmt::Write as _;

use campfire_common::DeclaredName;

/// A text of the mode's, as a Fluent pattern holds it: runs of text, each shown as it is, and
/// arguments, each the variable of its name (03-game-scripting.md, A text takes its arguments by
/// name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextPattern {
    parts: Vec<PatternPart>,
}

/// A run of text or an argument, of no two runs in a row.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PatternPart {
    Text(String),
    Argument(DeclaredName),
}

/// A conversion's flags, its width's digits and its precision's, and its lengths, `I64`'s among
/// them, which `swprintf` reads before its letter and the client's value carries instead.
const FLAGS: &str = "-+ #0'";
const LENGTHS: &str = "hlLqjztI";

/// The letters of the conversions that take an argument; `%n`, which writes one, and `%p`, an
/// address, take none a text shows.
const CONVERSIONS: &str = "diouxXfFeEgGaAcCsS";

impl TextPattern {
    /// The pattern of `text`, a format string as the game's `UnicodeString::format` hands it to
    /// `vswprintf`: `%%` a percent sign, and each conversion the next of `arguments`, in their
    /// order; none when its conversions are not as many as `arguments`, or one is of a width or a
    /// precision of its own argument, `*`, or of a letter no text shows (09-zero-hour.md, A
    /// format string is a text's arguments).
    pub(crate) fn printf(text: &str, arguments: &[DeclaredName]) -> Option<Self> {
        let mut pattern = Self { parts: Vec::new() };
        let mut arguments = arguments.iter();
        let mut chars = text.chars().peekable();
        while let Some(char) = chars.next() {
            if char != '%' || chars.next_if_eq(&'%').is_some() {
                pattern.push(char);
                continue;
            }
            while chars.next_if(|char| FLAGS.contains(*char)).is_some() {}
            while chars.next_if(char::is_ascii_digit).is_some() {}
            if chars.next_if_eq(&'.').is_some() {
                while chars.next_if(char::is_ascii_digit).is_some() {}
            }
            while chars
                .next_if(|char| LENGTHS.contains(*char) || char.is_ascii_digit())
                .is_some()
            {}
            if !CONVERSIONS.contains(chars.next()?) {
                return None;
            }
            let argument = arguments.next()?.clone();
            pattern.parts.push(PatternPart::Argument(argument));
        }
        arguments.next().is_none().then_some(pattern)
    }

    /// The pattern of `arguments` alone, each apart from the next by a space.
    pub(crate) fn arguments(arguments: &[DeclaredName]) -> Self {
        let mut pattern = Self { parts: Vec::new() };
        for (at, argument) in arguments.iter().enumerate() {
            if at > 0 {
                pattern.push(' ');
            }
            pattern.parts.push(PatternPart::Argument(argument.clone()));
        }
        pattern
    }

    /// Its value in a Fluent message that gives it back: each line past the first indented, each
    /// argument a variable, and as a string literal each of what Fluent reads as syntax or drops:
    /// a brace, a later line's leading `[`, `*` or `.`, the spaces that start or end a line, and
    /// an empty line.
    pub(crate) fn fluent(&self) -> String {
        let mut value = String::new();
        if self.parts.is_empty() {
            push_literal(&mut value, "");
        }
        let last = self.parts.len().saturating_sub(1);
        for (at, part) in self.parts.iter().enumerate() {
            match part {
                PatternPart::Text(run) => push_run(&mut value, run, at == 0, at == last),
                PatternPart::Argument(name) => {
                    write!(value, "{{ ${name} }}").expect("text writes into a string");
                }
            }
        }
        value
    }

    /// Appends `char` to its last run, or to a new one after an argument.
    fn push(&mut self, char: char) {
        if let Some(PatternPart::Text(run)) = self.parts.last_mut() {
            run.push(char);
        } else {
            self.parts.push(PatternPart::Text(char.into()));
        }
    }
}

impl From<&str> for TextPattern {
    fn from(text: &str) -> Self {
        Self::from(text.to_owned())
    }
}

impl From<String> for TextPattern {
    fn from(text: String) -> Self {
        Self {
            parts: vec![PatternPart::Text(text)],
        }
    }
}

/// Pushes the run `run`, the pattern's first part if `first` and its last if `last`: a line
/// starts at its start only if it is the first part, as an argument stands before any other, and
/// ends at its end only if it is the last.
fn push_run(value: &mut String, run: &str, first: bool, last: bool) {
    let count = run.split('\n').count();
    for (at, line) in run.split('\n').enumerate() {
        if at > 0 {
            value.push_str("\n    ");
        }
        let starts = first || at > 0;
        let ends = last || at + 1 < count;
        let lead = if starts {
            line.len() - line.trim_start_matches(' ').len()
        } else {
            0
        };
        let (lead, rest) = line.split_at(lead);
        let trail = if ends {
            rest.len() - rest.trim_end_matches(' ').len()
        } else {
            0
        };
        let (core, trail) = rest.split_at(rest.len() - trail);
        if core.is_empty() && starts && ends {
            push_literal(value, line);
            continue;
        }
        if !lead.is_empty() {
            push_literal(value, lead);
        }
        for (place, char) in core.char_indices() {
            match char {
                '{' | '}' => push_literal(value, &core[place..=place]),
                '[' | '*' | '.' if place == 0 && at > 0 && lead.is_empty() => {
                    push_literal(value, &core[place..=place]);
                }
                _ => value.push(char),
            }
        }
        if !trail.is_empty() {
            push_literal(value, trail);
        }
    }
}

/// Pushes `text`, of no quote or backslash, as a Fluent string literal.
fn push_literal(value: &mut String, text: &str) {
    write!(value, r#"{{"{text}"}}"#).expect("text writes into a string");
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;

    impl TextPattern {
        /// Its text, of a pattern of no argument; none of one of an argument.
        pub(crate) fn text(&self) -> Option<&str> {
            match self.parts.as_slice() {
                [] => Some(""),
                [PatternPart::Text(run)] => Some(run),
                _ => None,
            }
        }
    }
}

#[cfg(test)]
mod tests;
