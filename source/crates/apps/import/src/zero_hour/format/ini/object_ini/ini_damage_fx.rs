use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `TransitionDamageFX` or `BoneFXUpdate`, as its lines write it: its kind, its
/// effects, each by its body state, its kind of play and its slot, a later line of a slot
/// replacing an earlier one, and the damage types its `DamageFXTypes`, `DamageOCLTypes` and
/// `DamageParticleTypes` each refuse, by that order, a later line of one replacing an earlier.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniDamageFx {
    pub(crate) kind: DamageFxKind,
    pub(crate) effects: Vec<DamageFxEffect>,
    pub(crate) refused: [Vec<DamageType>; 3],
}

/// Which module plays the effects: `TransitionDamageFX`, as its object's body state worsens to
/// theirs, or `BoneFXUpdate`, after their delays in their state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DamageFxKind {
    Transition,
    Bones,
}

/// An object's body state, as `BodyDamageType` names it, from the least hurt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum BodyState {
    Pristine,
    Damaged,
    ReallyDamaged,
    Rubble,
}

/// An effect of a body state: its state, its slot, what it plays, where and when.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DamageFxEffect {
    pub(crate) state: BodyState,
    pub(crate) slot: DamageFxSlot,
    pub(crate) play: DamageFxPlay,
    pub(crate) at: DamageFxAt,
    pub(crate) when: DamageFxWhen,
}

/// A field of an effect: the kind of what it plays and its number from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DamageFxSlot {
    kind: PlayKind,
    number: u8,
}

/// The kind of what an effect's field plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayKind {
    List,
    Creation,
    System,
}

/// What an effect plays, by its name: an FX list, an object creation list, or a particle system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DamageFxPlay {
    List(String),
    Creation(String),
    System(String),
}

/// Where an effect plays: at a place of its object's frame, `Loc`, on W3D's axes; at a bone of
/// its name; or at one drawn of the bones of its name and a number from 01, `RandomBone`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DamageFxAt {
    Loc([f32; 3]),
    Bone(String),
    RandomBone(String),
}

/// When an effect plays: as its object's body state worsens to its own, of a
/// `TransitionDamageFX`; or once, or again and again, after a delay in milliseconds drawn
/// between two, of a `BoneFXUpdate`'s `OnlyOnce`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DamageFxWhen {
    Worsens,
    Once([f32; 2]),
    Again([f32; 2]),
}

/// A field's value cut at every space and every `:`, as it is read: its parts, the place of the
/// next, and its line.
#[derive(Debug)]
struct FieldParts<'a> {
    parts: Vec<&'a str>,
    at: usize,
    line: usize,
}

impl<'a> FieldParts<'a> {
    fn next(&mut self) -> Result<&'a str, IniError> {
        let part = self.parts.get(self.at).copied();
        self.at += 1;
        part.ok_or(IniError::NoValue { line: self.line })
    }

    /// Reads the label `name`, of either case; `NotListed` for another part.
    fn label(&mut self, name: &str) -> Result<(), IniError> {
        if self.next()?.eq_ignore_ascii_case(name) {
            Ok(())
        } else {
            Err(IniError::NotListed { line: self.line })
        }
    }

    /// Reads a yes or a no, of either case, as `INI::parseBool` does.
    fn yes(&mut self) -> Result<bool, IniError> {
        let part = self.next()?;
        if part.eq_ignore_ascii_case("yes") {
            Ok(true)
        } else if part.eq_ignore_ascii_case("no") {
            Ok(false)
        } else {
            Err(IniError::NotListed { line: self.line })
        }
    }

    fn real(&mut self) -> Result<f32, IniError> {
        IniLine::real_of(self.next()?, self.line)
    }
}

impl BodyState {
    /// Its place among the states, from the least hurt.
    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

impl IniDamageFx {
    /// The most effects of a play's kind in a body state, `DAMAGE_MODULE_MAX_FX` of a
    /// `TransitionDamageFX` and `BONE_FX_MAX_BONES` of a `BoneFXUpdate`.
    const fn most(kind: DamageFxKind) -> u8 {
        match kind {
            DamageFxKind::Transition => 12,
            DamageFxKind::Bones => 8,
        }
    }

    pub(crate) const fn new(kind: DamageFxKind) -> Self {
        Self {
            kind,
            effects: Vec::new(),
            refused: [Vec::new(), Vec::new(), Vec::new()],
        }
    }

    /// The names of the particle systems its effects play.
    pub(crate) fn systems(&self) -> impl Iterator<Item = &str> {
        self.effects.iter().filter_map(|effect| match &effect.play {
            DamageFxPlay::System(name) => Some(name.as_str()),
            DamageFxPlay::List(_) | DamageFxPlay::Creation(_) => None,
        })
    }

    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let filters = ["damagefxtypes", "damageocltypes", "damageparticletypes"];
        if let Some(filter) = filters.iter().position(|filter| *filter == word) {
            self.refused[filter] = Self::refused(at)?;
            return Ok(true);
        }
        let Some((state, slot)) = Self::slot(word, self.kind) else {
            return Ok(false);
        };
        let effect = self.effect(state, slot, at)?;
        let held = self
            .effects
            .iter_mut()
            .find(|held| held.state == state && held.slot == slot);
        match held {
            Some(held) => *held = effect,
            None => self.effects.push(effect),
        }
        Ok(true)
    }

    /// The body state and the slot a field's word names, as `<state><FXList|OCL|ParticleSystem>
    /// <number>`; none for another word.
    fn slot(word: &str, kind: DamageFxKind) -> Option<(BodyState, DamageFxSlot)> {
        let states = [
            ("reallydamaged", BodyState::ReallyDamaged),
            ("pristine", BodyState::Pristine),
            ("damaged", BodyState::Damaged),
            ("rubble", BodyState::Rubble),
        ];
        let (state, rest) = states
            .into_iter()
            .find_map(|(name, state)| Some((state, word.strip_prefix(name)?)))?;
        let kinds = [
            ("fxlist", PlayKind::List),
            ("ocl", PlayKind::Creation),
            ("particlesystem", PlayKind::System),
        ];
        let (play, number) = kinds
            .into_iter()
            .find_map(|(name, play)| Some((play, rest.strip_prefix(name)?)))?;
        let number: u8 = number.parse().ok()?;
        (1..=Self::most(kind))
            .contains(&number)
            .then_some((state, DamageFxSlot { kind: play, number }))
    }

    /// The effect of a field of `slot`, as `parseFXLocInfo` and its module's field parsers read
    /// it: `Bone:<name> RandomBone:<yes|no>` or `Loc: X:<x> Y:<y> Z:<z>` of a transition's,
    /// `Bone:<name> OnlyOnce:<yes|no> <least> <most>` of a bone's, then `FXList:`, `OCL:` or
    /// `PSys:` and its name, each token cut at every `:` as well.
    fn effect(
        &self,
        state: BodyState,
        slot: DamageFxSlot,
        at: &IniLine<'_>,
    ) -> Result<DamageFxEffect, IniError> {
        let line = at.number;
        let mut parts = FieldParts {
            parts: at.tokens[1..]
                .iter()
                .flat_map(|&token| token.split(':'))
                .filter(|part| !part.is_empty())
                .collect(),
            at: 0,
            line,
        };
        let first = parts.next()?;
        let (place, when) = match self.kind {
            DamageFxKind::Transition if first.eq_ignore_ascii_case("bone") => {
                let bone = parts.next()?.to_owned();
                parts.label("randombone")?;
                let place = if parts.yes()? {
                    DamageFxAt::RandomBone(bone)
                } else {
                    DamageFxAt::Bone(bone)
                };
                (place, DamageFxWhen::Worsens)
            }
            DamageFxKind::Transition if first.eq_ignore_ascii_case("loc") => {
                let mut coord = [0.0; 3];
                for (axis, value) in ["x", "y", "z"].into_iter().zip(&mut coord) {
                    parts.label(axis)?;
                    *value = parts.real()?;
                }
                (DamageFxAt::Loc(coord), DamageFxWhen::Worsens)
            }
            DamageFxKind::Bones if first.eq_ignore_ascii_case("bone") => {
                let bone = parts.next()?.to_owned();
                parts.label("onlyonce")?;
                let once = parts.yes()?;
                let delay = [parts.real()?, parts.real()?];
                let when = if once {
                    DamageFxWhen::Once(delay)
                } else {
                    DamageFxWhen::Again(delay)
                };
                (DamageFxAt::Bone(bone), when)
            }
            DamageFxKind::Transition | DamageFxKind::Bones => {
                return Err(IniError::NotListed { line });
            }
        };
        let (label_name, play): (&str, fn(String) -> DamageFxPlay) = match slot.kind {
            PlayKind::List => ("fxlist", DamageFxPlay::List),
            PlayKind::Creation => ("ocl", DamageFxPlay::Creation),
            PlayKind::System => ("psys", DamageFxPlay::System),
        };
        parts.label(label_name)?;
        let play = play(parts.next()?.to_owned());
        Ok(DamageFxEffect {
            state,
            slot,
            play,
            at: place,
            when,
        })
    }

    /// The types a filter of damage types refuses, as `INI::parseDamageTypeFlags` reads it: from
    /// all of them, `ALL` all, `NONE` none, `+` one more and `-` one less; `NotListed` for
    /// another word.
    fn refused(at: &IniLine<'_>) -> Result<Vec<DamageType>, IniError> {
        let line = at.number;
        let mut allowed = DamageType::ALL.to_vec();
        for &token in &at.tokens[1..] {
            if token.eq_ignore_ascii_case("all") {
                allowed = DamageType::ALL.to_vec();
                continue;
            }
            if token.eq_ignore_ascii_case("none") {
                allowed.clear();
                continue;
            }
            let (adds, name) = match token.split_at_checked(1) {
                Some(("+", name)) => (true, name),
                Some(("-", name)) => (false, name),
                _ => return Err(IniError::NotListed { line }),
            };
            let named = DamageType::of(name).ok_or(IniError::NotListed { line })?;
            allowed.retain(|held| *held != named);
            if adds {
                allowed.push(named);
            }
        }
        let refused = DamageType::ALL.into_iter();
        Ok(refused.filter(|kind| !allowed.contains(kind)).collect())
    }
}
