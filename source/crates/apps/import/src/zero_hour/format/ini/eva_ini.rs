use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{IniLine, IniText};

/// What the import reads of Zero Hour's `Eva.ini`, as `Eva::init` reads it: each `EvaEvent`, in the
/// order the files give them, the first of a name kept, as `newEvaCheckInfo` refuses a message it
/// holds.
#[derive(Debug, Default)]
pub(crate) struct EvaIni {
    events: Vec<IniEvaEvent>,
}

/// A message's fields (`EvaCheckInfo::s_evaEventInfo`): its name, the case the file gives; its
/// `Priority`, 1 by default; its `TimeBetweenChecksMS`, 30 s by default, one below 0 as far as the
/// unsigned scan wraps it; its `ExpirationTimeMS`, 5 s by default, none for one below 0, which the
/// scan wraps past any match; and its `SideSounds`, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniEvaEvent {
    pub(crate) name: String,
    pub(crate) priority: u32,
    pub(crate) pause_ms: u32,
    pub(crate) expiry_ms: Option<u32>,
    pub(crate) sides: Vec<IniSideSounds>,
}

/// A side's sounds of a message (`EvaSideSounds`): its `Side`, and its `Sounds`, one drawn as the
/// message plays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniSideSounds {
    pub(crate) side: String,
    pub(crate) sounds: Vec<String>,
}

impl EvaIni {
    /// Reads one INI file of `EvaEvent` blocks, each of `SideSounds` blocks; an error for a line
    /// outside a message, an `End` that closes nothing, or a block the file ends inside.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let lines = text.lines();
        let mut event: Option<IniEvaEvent> = None;
        let mut side: Option<IniSideSounds> = None;
        for line in lines.iter() {
            let word = line.word();
            match (&mut event, &mut side) {
                (None, _) if word == "evaevent" => {
                    event = Some(IniEvaEvent {
                        name: Self::name(&line)?.to_owned(),
                        priority: 1,
                        pause_ms: 30_000,
                        expiry_ms: Some(5000),
                        sides: Vec::new(),
                    });
                }
                (None, _) if word == "end" => return Err(IniError::StrayEnd { line: line.number }),
                (None, _) => return Err(IniError::NotBlock { line: line.number }),
                (Some(open), Some(sounds)) => match word {
                    "end" => open.sides.extend(side.take()),
                    "side" => line.value()?.clone_into(&mut sounds.side),
                    "sounds" => sounds.sounds = line.sounds(),
                    _ => {}
                },
                (Some(open), None) => match word {
                    "end" => {
                        let done = event.take().expect("a message open");
                        let known = self
                            .events
                            .iter()
                            .any(|known| known.name.eq_ignore_ascii_case(&done.name));
                        if !known {
                            self.events.push(done);
                        }
                    }
                    "sidesounds" => side = Some(IniSideSounds::default()),
                    "priority" => {
                        open.priority = u32::try_from(line.int()?)
                            .map_err(|_| IniError::Range { line: line.number })?;
                    }
                    "timebetweenchecksms" => {
                        open.pause_ms = u32::try_from(line.int()?).unwrap_or(u32::MAX);
                    }
                    "expirationtimems" => open.expiry_ms = u32::try_from(line.int()?).ok(),
                    _ => {}
                },
            }
        }
        if event.is_some() {
            return Err(IniError::Unclosed);
        }
        Ok(())
    }

    /// Its messages, in order.
    pub(crate) fn events(&self) -> &[IniEvaEvent] {
        &self.events
    }

    /// The name of the block `head` opens.
    fn name<'a>(head: &IniLine<'a>) -> Result<&'a str, IniError> {
        head.tokens
            .get(1)
            .copied()
            .ok_or(IniError::NoName { line: head.number })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_takes_its_priority_times_and_each_sides_sounds_the_first_of_a_name_kept() {
        let text = b"EvaEvent LowPower
  Priority = 2
  TimeBetweenChecksMS = 120000   ; 2 minutes
  ExpirationTimeMS  = 5000
  SideSounds
    Side = America
    Sounds = EvaUSA_LowPower
  End
  SideSounds
    Side = China
    Sounds = EvaChina_LowPower, EvaChina_LowPower2
  End
End
EvaEvent BeaconDetected
  ExpirationTimeMS = -1
  SideSounds
    Side = GLA
  End
End
EvaEvent lowpower
  Priority = 9
End
";
        let mut ini = EvaIni::default();
        ini.read(text).unwrap();
        let side = |side: &str, sounds: &[&str]| IniSideSounds {
            side: side.to_owned(),
            sounds: sounds.iter().map(|&sound| sound.to_owned()).collect(),
        };
        assert_eq!(
            ini.events(),
            [
                IniEvaEvent {
                    name: "LowPower".to_owned(),
                    priority: 2,
                    pause_ms: 120_000,
                    expiry_ms: Some(5000),
                    sides: vec![
                        side("America", &["EvaUSA_LowPower"]),
                        side("China", &["EvaChina_LowPower", "EvaChina_LowPower2"]),
                    ],
                },
                // The defaults, an expiry below 0 none, and a side of no sounds.
                IniEvaEvent {
                    name: "BeaconDetected".to_owned(),
                    priority: 1,
                    pause_ms: 30_000,
                    expiry_ms: None,
                    sides: vec![side("GLA", &[])],
                },
            ]
        );
        // A line outside a message, a stray `End` and a message the file ends inside fail.
        let failed = |text: &[u8]| EvaIni::default().read(text).unwrap_err();
        assert_eq!(failed(b"Priority = 1\n"), IniError::NotBlock { line: 1 });
        assert_eq!(failed(b"End\n"), IniError::StrayEnd { line: 1 });
        assert_eq!(
            failed(b"EvaEvent A\n SideSounds\n End\n"),
            IniError::Unclosed
        );
        assert_eq!(failed(b"EvaEvent\nEnd\n"), IniError::NoName { line: 1 });
    }
}
