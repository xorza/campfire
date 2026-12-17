use std::collections::BTreeSet;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniText;

/// What the import reads of Zero Hour's `ChallengeMode.ini`, its one `ChallengeGenerals` block of
/// a `GeneralPersona<n>` each: the templates it locks, those of a persona whose `StartsEnabled`
/// is not yes, as a persona starts locked, which no setup lists and no random faction draws.
#[derive(Debug, Default)]
pub(crate) struct ChallengeIni {
    locked: BTreeSet<String>,
}

/// A `GeneralPersona<n>`, as far as it is read.
#[derive(Debug, Default)]
struct Persona {
    template: Option<String>,
    open: bool,
}

impl ChallengeIni {
    /// Reads one INI file, adding the templates it locks to those read before.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let lines = text.lines();
        let mut in_block = false;
        let mut persona: Option<Persona> = None;
        for line in lines.iter() {
            match (line.word(), persona.as_mut()) {
                ("end", Some(_)) => {
                    let ended = persona.take().expect("a persona is read");
                    if !ended.open {
                        self.locked.extend(ended.template);
                    }
                }
                ("end", None) if in_block => in_block = false,
                ("end", None) => return Err(IniError::StrayEnd { line: line.number }),
                ("playertemplate", Some(persona)) => {
                    persona.template = Some(line.value()?.to_owned());
                }
                ("startsenabled", Some(persona)) => persona.open = line.yes()?,
                (_, Some(_)) => {}
                ("challengegenerals", None) if !in_block => in_block = true,
                (word, None) if in_block && word.starts_with("generalpersona") => {
                    persona = Some(Persona::default());
                }
                (_, None) => return Err(IniError::NotBlock { line: line.number }),
            }
        }
        if in_block || persona.is_some() {
            return Err(IniError::Unclosed);
        }
        Ok(())
    }

    /// Whether it locks the template `name`, of its case.
    pub(crate) fn locks(&self, name: &str) -> bool {
        self.locked.contains(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_persona_locks_its_template_unless_it_starts_enabled() {
        let mut ini = ChallengeIni::default();
        ini.read(
            b"ChallengeGenerals\r\n GeneralPersona0\r\n  PlayerTemplate = FactionOpen\r\n  \
              StartsEnabled = yes\r\n  BioRankString = GUI:Rank\r\n END\r\n GeneralPersona1\r\n  \
              PlayerTemplate = FactionBoss\r\n  StartsEnabled = no\r\n END\r\n \
              GeneralPersona2\r\n  PlayerTemplate = FactionUnsaid\r\n END\r\n \
              GeneralPersona3\r\n  StartsEnabled = no\r\n END\r\nEND\r\n",
        )
        .unwrap();
        let locks = [
            "FactionOpen",
            "FactionBoss",
            "FactionUnsaid",
            "FactionAmerica",
        ]
        .map(|name| ini.locks(name));
        assert_eq!(locks, [false, true, true, false]);
        let fails = |text: &str| ChallengeIni::default().read(text.as_bytes()).unwrap_err();
        assert_eq!(fails("End\n"), IniError::StrayEnd { line: 1 });
        assert_eq!(
            fails("ChallengeGenerals\n Campaign = A\nEnd\n"),
            IniError::NotBlock { line: 2 }
        );
        assert_eq!(
            fails("GeneralPersona0\nEnd\n"),
            IniError::NotBlock { line: 1 }
        );
        assert_eq!(
            fails("ChallengeGenerals\n GeneralPersona0\n End\n"),
            IniError::Unclosed
        );
    }
}
