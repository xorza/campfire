use bevy::asset::{Assets, Handle, uuid_handle};
use bevy::color::{Color, ColorToComponents, LinearRgba};
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::query::Allow;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::mesh::MeshTag;
use bevy::render::storage::ShaderBuffer;
use campfire_client_files::{ColorsFile, MapColors, MarkTint};
use campfire_common::DeclaredName;
use campfire_mode::MatchPicks;
use campfire_players::Player;
use campfire_sim::Unpredicted;
use campfire_values::{TagSet, Team};
use campfire_vision::Vision;

use crate::client_packages::ClientPackages;
use crate::view::float_num::FloatNum;
use crate::view::wearer::Wearer;

/// The colors the models are painted by, in one buffer every file material reads: each team's and
/// each player's, then each tint, in linear light: the build preview's, then each step of the fade
/// of each tag mark's and of the selection flash's tint, from its first to its whole tint, of each
/// wearer's color for a tint of the color its unit wears. A mesh's tag names its wearer's place and its tint's in it, so one material serves
/// every player, and a player's new color repaints no mesh (02-engine-core.md, Match colors in the
/// one material; 02-engine-core.md, A tag marks its unit).
#[derive(Resource, Debug, Clone, PartialEq)]
pub(crate) struct MatchColors {
    file: ColorsFile,
    /// The color each player slot of the match wears, by its index: the map's, its pick's, or its
    /// team's.
    players: Vec<[u8; 3]>,
    /// The player slots, from the first, whose colors the map gives, which no pick changes.
    fixed: usize,
    marks: Vec<MarkColors>,
}

/// What a match's colors are made of: the mode's colors file, the map's, the match's player
/// slots, and the faded tints, as `HudFile::tints` gives them.
#[derive(Debug, Default)]
pub(crate) struct ColorSources {
    pub(crate) file: ColorsFile,
    pub(crate) map: MapColors,
    pub(crate) player_slots: usize,
    pub(crate) tints: Vec<MarkTint>,
}

/// A faded tint's steps in the buffer, a tag mark's or the selection flash's: what it tints by,
/// and the place of its first step among the tints.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MarkColors {
    tint: MarkTint,
    start: usize,
}

/// How a model is painted: in its unit's wearer's color, none for a model of no unit's, by its
/// tint, and how much of it shows.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Paint {
    pub(crate) wearer: Option<Wearer>,
    pub(crate) tint: Option<Tint>,
    pub(crate) opacity: Opacity,
}

/// How much of a model shows: all of it, or half, every other pixel of it, as a unit that hides
/// draws (02-engine-core.md, A hiding unit draws translucent).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Opacity {
    #[default]
    Full,
    Half,
}

/// A tint over a whole model, which adds to its light: red over a build that may not stand there,
/// as Zero Hour's `IllegalBuildColor` tints its placement's drawable; or the step `step`, from 0,
/// of the fade of the tint at `mark` of the HUD file's `HudFile::tints`, a tag mark's by its place
/// or, past them, the selection flash's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tint {
    Blocked,
    Mark { mark: u8, step: u8 },
}

impl MatchColors {
    /// The buffer every file material reads, as the client starts.
    pub(crate) const BUFFER: Handle<ShaderBuffer> =
        uuid_handle!("6e3a3a5c-58f1-4a39-9d0e-0b8a2f6c7d41");

    /// The steps of a mark's fade, as Zero Hour's tint envelope steps its fade by its frames, 30
    /// in a second.
    pub(crate) const FADE_STEPS: u8 = 30;

    /// The bit of a mesh's tag that draws it at half opacity, above the tint's place.
    const HALF: u32 = 1 << 31;

    /// The colors of `sources`: each player slot's the map's, or in its team's order's until its
    /// own is known (campaign.md, A map's player wears its side's color).
    pub(crate) fn new(sources: ColorSources) -> Self {
        let ColorSources {
            file,
            map,
            player_slots,
            tints,
        } = sources;
        let teams = file.teams();
        let worn = teams.len() + player_slots;
        // The build preview's tint is the first.
        let mut start = 1;
        let marks = tints.iter().map(|&tint| {
            let colors = MarkColors { tint, start };
            start += usize::from(Self::FADE_STEPS)
                * match tint {
                    MarkTint::Color(_) => 1,
                    MarkTint::Worn => worn,
                };
            colors
        });
        Self {
            marks: marks.collect(),
            players: (0..player_slots)
                .map(|at| (map.players.get(at)).map_or(teams[at % teams.len()], |&color| color))
                .collect(),
            fixed: map.players.len().min(player_slots),
            file,
        }
    }

    /// Gives each player whose color the map does not give the color of the value it holds of the
    /// mode's choice of colors, or its team's, as the match's picks or a player's team change.
    pub(crate) fn wear(
        picks: Query<'_, '_, Ref<'_, MatchPicks>, Allow<Unpredicted>>,
        players: Query<'_, '_, (&Player, Ref<'_, Team>), Allow<Unpredicted>>,
        packages: Res<'_, ClientPackages>,
        mut colors: ResMut<'_, Self>,
    ) {
        let picks = picks.single().ok();
        let picked = picks.as_ref().is_some_and(DetectChanges::is_changed);
        if !picked && !players.iter().any(|(_, team)| team.is_changed()) {
            return;
        }
        let picks = picks.as_deref();
        let choices = &packages.packages.data().choices;
        for (player, team) in &players {
            let team = *team;
            let player_slot = player.player_slot();
            if player_slot.index() < colors.fixed {
                continue;
            }
            let color = colors.color_of(team, |choice| picks?.value(choices, player_slot, choice));
            if colors.players[player_slot.index()] != color {
                colors.players[player_slot.index()] = color;
            }
        }
    }

    /// The color of a player of `team`: that of the value `held` gives of the choice of colors, or
    /// its team's.
    fn color_of<'c>(
        &self,
        team: Team,
        held: impl FnOnce(&DeclaredName) -> Option<&'c DeclaredName>,
    ) -> [u8; 3] {
        (self.file.players())
            .and_then(|own| own.values.get(held(&own.choice)?))
            .copied()
            .unwrap_or_else(|| self.file.teams()[self.file.place(team)])
    }

    /// Puts the colors in the buffer.
    pub(crate) fn upload(colors: Res<'_, Self>, mut buffers: ResMut<'_, Assets<ShaderBuffer>>) {
        buffers
            .insert(Self::BUFFER.id(), ShaderBuffer::from(colors.linear()))
            .expect("the buffer's handle is its own");
    }

    /// The place of `wearer`'s color among the teams' and the players'.
    pub(crate) fn place(&self, wearer: Wearer) -> usize {
        match wearer {
            Wearer::Team(team) => self.file.place(team),
            Wearer::Player(player_slot) => self.file.teams().len() + player_slot.index(),
        }
    }

    /// The sRGB colors of the teams, then of the players, by their places.
    pub(crate) fn worn(&self) -> impl Iterator<Item = [u8; 3]> {
        self.file.teams().iter().chain(&self.players).copied()
    }

    /// The sRGB color of `wearer`.
    pub(crate) fn rgb(&self, wearer: Wearer) -> [u8; 3] {
        match wearer {
            Wearer::Team(team) => self.file.teams()[self.file.place(team)],
            Wearer::Player(player_slot) => self.players[player_slot.index()],
        }
    }

    /// The color of `wearer`.
    pub(crate) fn color(&self, wearer: Wearer) -> Color {
        let [r, g, b] = self.rgb(wearer);
        Color::srgb_u8(r, g, b)
    }

    /// The colors, in linear light, in the buffer's order.
    fn linear(&self) -> Vec<[f32; 4]> {
        let mut colors: Vec<[f32; 4]> = self
            .worn()
            .map(|[r, g, b]| Color::srgb_u8(r, g, b).to_linear().to_f32_array())
            .collect();
        let worn = colors.len();
        colors.push(LinearRgba::RED.to_f32_array());
        let steps = |[r, g, b]: [f32; 3]| {
            (1..=Self::FADE_STEPS).map(move |step| {
                let share = f32::from(step) / f32::from(Self::FADE_STEPS);
                [r * share, g * share, b * share, 1.0]
            })
        };
        for mark in &self.marks {
            debug_assert_eq!(colors.len(), worn + mark.start, "a mark's first step");
            match mark.tint {
                MarkTint::Color(tint) => colors.extend(steps(tint.map(FloatNum::float))),
                MarkTint::Worn => {
                    for at in 0..worn {
                        let [r, g, b, _] = colors[at];
                        colors.extend(steps([r, g, b]));
                    }
                }
            }
        }
        colors
    }

    /// The tag of a mesh of `paint`: its wearer's place, from 1, in its low 16 bits, and its
    /// tint's, from 1, in its high 16, each 0 for none.
    pub(crate) fn tag(&self, paint: Paint) -> MeshTag {
        let worn = self.file.teams().len() + self.players.len();
        let wearer = paint.wearer.map_or(0, |wearer| self.place(wearer) + 1);
        debug_assert!(wearer <= worn, "a player of the match");
        let tint = paint
            .tint
            .and_then(|tint| self.tint_place(tint, paint.wearer));
        let tint = tint.map_or(0, |place| worn + place + 1);
        debug_assert!(
            tint < 1 << 15,
            "a tint's place below the bit of half opacity"
        );
        let tag = u32::try_from(wearer | (tint << 16)).expect("at most 2^15 colors");
        let half = match paint.opacity {
            Opacity::Full => 0,
            Opacity::Half => Self::HALF,
        };
        MeshTag::new(tag | half)
    }
}

impl MatchColors {
    /// The place among the tints of `tint` over a model of `wearer`'s; none for a mark of the color
    /// worn over a model of no wearer.
    fn tint_place(&self, tint: Tint, wearer: Option<Wearer>) -> Option<usize> {
        let (mark, step) = match tint {
            Tint::Blocked => return Some(0),
            Tint::Mark { mark, step } => (self.marks[usize::from(mark)], step),
        };
        debug_assert!(step < Self::FADE_STEPS, "a step of the fade");
        let color = match mark.tint {
            MarkTint::Color(_) => 0,
            MarkTint::Worn => self.place(wearer?),
        };
        Some(mark.start + color * usize::from(Self::FADE_STEPS) + usize::from(step))
    }
}

impl Paint {
    /// The paint of a model of a unit that wears `wearer`'s color and holds `tags`, of no tint.
    pub(crate) const fn of(wearer: Wearer, tags: TagSet) -> Self {
        Self {
            wearer: Some(wearer),
            tint: None,
            opacity: Opacity::of(tags),
        }
    }
}

impl Opacity {
    /// How much shows of a unit that holds `tags`: half while it hides.
    pub(crate) const fn of(tags: TagSet) -> Self {
        if tags.contains(Vision::HIDING.tag()) {
            Self::Half
        } else {
            Self::Full
        }
    }
}

#[cfg(test)]
mod tests;
