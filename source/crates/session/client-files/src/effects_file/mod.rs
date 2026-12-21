use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_values::PackagePath;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;
use crate::effect_list::EffectList;
use crate::error::EffectsError;
use crate::particle_system::ParticleSystem;
use crate::ride_physics::RidePhysics;
use crate::scorch_marks::ScorchMarks;
use crate::shake_carry::ShakeCarry;
use crate::sound_event::SoundEvent;
use crate::track_marks::TrackMarks;
use crate::tread_dust::TreadDust;
use crate::wreck_ground::WreckGround;

/// A package's `client/effects.toml`: the particle systems, the sounds and the effects of lists of
/// them that its looks name, by name (12-client.md, A sound is an effect); the length of the
/// step every system counts in, in seconds; the most particles alive at once, past which a new one
/// removes the oldest of a lower rank (12-client.md, Effects are a format of the engine); how
/// a wreck meets the ground (12-client.md, Wrecks move by the client's step); how a chassis rides
/// (12-client.md, A chassis rides its locomotor's way); how a tread
/// throws its dust and lays its track (12-client.md, A tread throws dust while it drives;
/// 12-client.md, A tread lays track marks); how a shake of the view carries
/// (12-client.md, A shake is an effect's); the most light pulses alive at once
/// (12-client.md, A light pulse is a Bevy point light); and how its scorches mark the ground,
/// none for a file of no scorch (12-client.md, A scorch is a mark of the ground).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EffectsFile {
    step_s: f32,
    #[serde(skip_serializing_if = "is_default")]
    wrecks: WreckGround,
    #[serde(skip_serializing_if = "is_default")]
    rides: RidePhysics,
    #[serde(skip_serializing_if = "is_default")]
    treads: TreadDust,
    #[serde(skip_serializing_if = "Option::is_none")]
    tracks: Option<TrackMarks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shakes: Option<ShakeCarry>,
    #[serde(skip_serializing_if = "is_zero")]
    pulses: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    scorches: Option<ScorchMarks>,
    cap: u32,
    systems: BTreeMap<DeclaredName, ParticleSystem>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    sounds: BTreeMap<DeclaredName, SoundEvent>,
    lists: BTreeMap<DeclaredName, EffectList>,
}

/// What an effects file is made of, unchecked, as its text holds it and as a writer gives it:
/// the one way in is `EffectsFile::new`, which checks the parts together.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectsFields {
    pub step_s: f32,
    #[serde(default)]
    pub wrecks: WreckGround,
    #[serde(default)]
    pub rides: RidePhysics,
    #[serde(default)]
    pub treads: TreadDust,
    #[serde(default)]
    pub tracks: Option<TrackMarks>,
    #[serde(default)]
    pub shakes: Option<ShakeCarry>,
    #[serde(default)]
    pub pulses: u16,
    #[serde(default)]
    pub scorches: Option<ScorchMarks>,
    pub cap: u32,
    #[serde(default)]
    pub systems: BTreeMap<DeclaredName, ParticleSystem>,
    #[serde(default)]
    pub sounds: BTreeMap<DeclaredName, SoundEvent>,
    #[serde(default)]
    pub lists: BTreeMap<DeclaredName, EffectList>,
}

impl EffectsFields {
    /// The fields of a file of steps of `step_s` seconds and at most `cap` particles, which names
    /// nothing and meets no ground.
    pub fn new(step_s: f32, cap: u32) -> Self {
        Self {
            step_s,
            wrecks: WreckGround::default(),
            rides: RidePhysics::default(),
            treads: TreadDust::default(),
            tracks: None,
            shakes: None,
            pulses: 0,
            scorches: None,
            cap,
            systems: BTreeMap::new(),
            sounds: BTreeMap::new(),
            lists: BTreeMap::new(),
        }
    }
}

impl EffectsFile {
    /// The effects of `fields`; refused for a step not above 0 or not finite, a system or a
    /// list's entry of a number not finite or of keys out of order, a list's shake, pulse or
    /// scorch that does not hold, a sound that does not hold, a name of a system or a sound it does not hold,
    /// or a ground, a ride, a dust, tracks, a shake's carry or scorch marks that do not hold, as a read
    /// refuses it.
    pub fn new(fields: EffectsFields) -> Result<Self, EffectsError> {
        let EffectsFields {
            step_s,
            wrecks,
            rides,
            treads,
            tracks,
            shakes,
            pulses,
            scorches,
            cap,
            systems,
            sounds,
            lists,
        } = fields;
        if !(step_s > 0.0 && step_s.is_finite()) {
            return Err(EffectsError::Step);
        }
        if let Some((name, _)) = systems.iter().find(|(_, system)| !system.holds()) {
            return Err(EffectsError::System(name.clone()));
        }
        let cells = scorches.as_ref().map_or(0, |scorches| scorches.cells.len());
        if let Some((name, _)) = lists.iter().find(|(_, list)| !list.holds(cells)) {
            return Err(EffectsError::List(name.clone()));
        }
        let entries = lists
            .iter()
            .flat_map(|(name, list)| list.systems.iter().map(move |entry| (name, entry)));
        for (list, entry) in entries {
            if !entry.is_finite() {
                return Err(EffectsError::List(list.clone()));
            }
            if !systems.contains_key(&entry.system) {
                return Err(EffectsError::Unknown(entry.system.clone()));
            }
        }
        let named = systems.values().flat_map(ParticleSystem::names);
        if let Some(name) = named.into_iter().find(|name| !systems.contains_key(*name)) {
            return Err(EffectsError::Unknown(name.clone()));
        }
        if let Some((name, _)) = sounds.iter().find(|(_, sound)| !sound.holds()) {
            return Err(EffectsError::Sound(name.clone()));
        }
        let heard = lists.values().flat_map(|list| &list.sounds);
        if let Some(name) = heard.into_iter().find(|name| !sounds.contains_key(*name)) {
            return Err(EffectsError::UnknownSound(name.clone()));
        }
        if !wrecks.holds() {
            return Err(EffectsError::Wrecks);
        }
        if !rides.holds() {
            return Err(EffectsError::Rides);
        }
        if !treads.holds() {
            return Err(EffectsError::Treads);
        }
        if tracks.is_some_and(|tracks| !tracks.holds()) {
            return Err(EffectsError::Tracks);
        }
        if shakes.is_some_and(|shakes| !shakes.holds()) {
            return Err(EffectsError::Shakes);
        }
        if scorches.as_ref().is_some_and(|scorches| !scorches.holds()) {
            return Err(EffectsError::Scorches);
        }
        Ok(Self {
            step_s,
            wrecks,
            rides,
            treads,
            tracks,
            shakes,
            pulses,
            scorches,
            cap,
            systems,
            sounds,
            lists,
        })
    }

    /// How a wreck meets the ground.
    pub const fn wrecks(&self) -> WreckGround {
        self.wrecks
    }

    /// How a chassis rides.
    pub const fn rides(&self) -> RidePhysics {
        self.rides
    }

    /// How a tread throws its dust.
    pub const fn treads(&self) -> TreadDust {
        self.treads
    }

    /// How a tread lays its track; none when no tread lays one.
    pub const fn tracks(&self) -> Option<TrackMarks> {
        self.tracks
    }

    /// How a shake of the view carries; none when no effect shakes the view.
    pub const fn shakes(&self) -> Option<ShakeCarry> {
        self.shakes
    }

    /// The most light pulses alive at once.
    pub const fn pulses(&self) -> u16 {
        self.pulses
    }

    /// How its scorches mark the ground, none for a file of no scorch.
    pub const fn scorches(&self) -> Option<&ScorchMarks> {
        self.scorches.as_ref()
    }

    /// Where a package holds it.
    pub fn path() -> PackagePath {
        client_path::parse("client/effects.toml")
    }

    /// The seconds each step lasts.
    pub const fn step_s(&self) -> f32 {
        self.step_s
    }

    /// The most particles alive at once.
    pub const fn cap(&self) -> u32 {
        self.cap
    }

    pub const fn systems(&self) -> &BTreeMap<DeclaredName, ParticleSystem> {
        &self.systems
    }

    pub const fn sounds(&self) -> &BTreeMap<DeclaredName, SoundEvent> {
        &self.sounds
    }

    pub const fn lists(&self) -> &BTreeMap<DeclaredName, EffectList> {
        &self.lists
    }
}

impl ClientFile for EffectsFile {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

/// Whether `count` is 0, which the file leaves out.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` passes a reference"
)]
const fn is_zero(count: &u16) -> bool {
    *count == 0
}

/// Whether `part` is its default, which the file leaves out.
fn is_default<T: Default + PartialEq>(part: &T) -> bool {
    *part == T::default()
}

/// A package's file is untrusted, so one `new` refuses fails to read.
impl<'de> Deserialize<'de> for EffectsFile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(EffectsFields::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
