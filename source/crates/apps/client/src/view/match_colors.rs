use bevy::asset::{Assets, Handle, uuid_handle};
use bevy::color::{Color, ColorToComponents, LinearRgba};
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::query::Allow;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::mesh::MeshTag;
use bevy::render::storage::ShaderBuffer;
use campfire_client_files::{ColorsFile, MarkTint};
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
    /// The color each player slot of the match wears, by its index: its pick's, or its team's.
    players: Vec<[u8; 3]>,
    marks: Vec<MarkColors>,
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

    /// The colors of `file`, for `player_slots` player slots, each in its team's order's until its
    /// own is known, and of the faded `tints`, as `HudFile::tints` gives them.
    pub(crate) fn new(
        file: ColorsFile,
        player_slots: usize,
        tints: impl IntoIterator<Item = MarkTint>,
    ) -> Self {
        let teams = file.teams();
        let worn = teams.len() + player_slots;
        // The build preview's tint is the first.
        let mut start = 1;
        let marks = tints.into_iter().map(|tint| {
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
                .map(|at| teams[at % teams.len()])
                .collect(),
            file,
        }
    }

    /// Gives each player the color of the value it holds of the mode's choice of colors, or its
    /// team's, as the match's picks or a player's team change.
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
mod tests {
    use std::collections::BTreeMap;

    use campfire_client_files::{PlayerColors, TagMark};
    use campfire_common::PlayerSlot;
    use campfire_math::Num;

    use super::*;

    #[test]
    fn a_tag_names_its_wearer_s_place_low_and_its_tint_s_high_each_from_one() {
        // Two teams' colors and no player's, then the one tint: team 3 is the second's place, 2,
        // and the tint is third, so 3 in the high half.
        let file = || ColorsFile::new(vec![[255, 0, 0], [0, 0, 255]], None).unwrap();
        let colors = MatchColors::new(file(), 0, []);
        let tag = |team: Option<u8>, tint| {
            colors
                .tag(Paint {
                    wearer: team.map(|team| Wearer::Team(Team::new(team))),
                    tint,
                    opacity: Opacity::Full,
                })
                .value
        };
        assert_eq!(tag(None, None), 0);
        assert_eq!(tag(Some(0), None), 1);
        assert_eq!(tag(Some(3), None), 2);
        assert_eq!(tag(Some(3), Some(Tint::Blocked)), 2 | (3 << 16));
        assert_eq!(tag(None, Some(Tint::Blocked)), 3 << 16);
        // Half opacity is the top bit, beside the team's and the tint's places.
        let half = |team: Option<u8>, tint| {
            let opacity = Opacity::Half;
            let wearer = team.map(|team| Wearer::Team(Team::new(team)));
            colors
                .tag(Paint {
                    wearer,
                    tint,
                    opacity,
                })
                .value
        };
        assert_eq!(half(None, None), 1 << 31);
        assert_eq!(
            half(Some(3), Some(Tint::Blocked)),
            2 | (3 << 16) | (1 << 31)
        );
        assert_eq!(Opacity::of(TagSet::default()), Opacity::Full);
        assert_eq!(
            Opacity::of(TagSet::from([Vision::HIDING.tag()])),
            Opacity::Half
        );
        // The buffer's colors, in linear light: sRGB's full red and blue are full, and the tint
        // red.
        assert_eq!(
            colors.linear(),
            [
                [1.0, 0.0, 0.0, 1.0],
                [0.0, 0.0, 1.0, 1.0],
                [1.0, 0.0, 0.0, 1.0]
            ]
        );
        // A mark's tint of −0.5 follows the build's, in 30 steps of its fade: team 3 and the
        // mark's first step, the third color past the two teams', 4, and its last, 33.
        let mark = TagMark {
            tag: DeclaredName::new("disabled").unwrap(),
            tint: MarkTint::Color([-Num::HALF; 3]),
            fade_ms: 1000,
            blink_ms: None,
            stills: true,
            icon: None,
        };
        let worn = TagMark {
            tint: MarkTint::Worn,
            ..mark.clone()
        };
        let colors = MatchColors::new(file(), 0, [mark.tint, worn.tint]);
        // A mark of the color worn follows, 30 steps of each team's: team 3's, the second's, first
        // step is the 30 + 30 + 1st past the build's tint and the two colors, 64. A model of no
        // wearer takes none.
        let worn_tag = |team: Option<u8>| {
            let paint = Paint {
                wearer: team.map(|team| Wearer::Team(Team::new(team))),
                tint: Some(Tint::Mark { mark: 1, step: 0 }),
                opacity: Opacity::Full,
            };
            colors.tag(paint).value
        };
        assert_eq!(worn_tag(Some(3)), 2 | (64 << 16));
        assert_eq!(worn_tag(None), 0);
        let tag = |step| {
            let tint = Some(Tint::Mark { mark: 0, step });
            let opacity = Opacity::Full;
            colors
                .tag(Paint {
                    wearer: None,
                    tint,
                    opacity,
                })
                .value
        };
        assert_eq!(tag(0), 4 << 16);
        assert_eq!(tag(29), 33 << 16);
        let linear = colors.linear();
        assert_eq!(linear.len(), 2 + 1 + 30 + 2 * 30);
        assert_eq!(linear[63], [0.0, 0.0, 1.0 / 30.0, 1.0]);
        assert_eq!(linear[92], [0.0, 0.0, 1.0, 1.0]);
        let first = -0.5 * (1.0 / 30.0);
        assert_eq!(linear[3], [first, first, first, 1.0]);
        assert_eq!(linear[32], [-0.5, -0.5, -0.5, 1.0]);
    }

    #[test]
    fn a_player_wears_the_color_it_holds_or_its_team_s() {
        let name = |text: &str| DeclaredName::new(text).unwrap();
        let own = PlayerColors {
            choice: name("color"),
            values: BTreeMap::from([(name("gold"), [255, 255, 0])]),
        };
        let file = ColorsFile::new(vec![[255, 0, 0], [0, 0, 255]], Some(own)).unwrap();
        let mut colors = MatchColors::new(file, 3, []);
        let player = |player_slot| Wearer::Player(PlayerSlot::new(player_slot));
        // Two teams, then three players, whose places follow the teams'; the tint is the sixth.
        assert_eq!([player(0), player(2)].map(|at| colors.place(at)), [2, 4]);
        let blocked = Paint {
            wearer: Some(player(2)),
            tint: Some(Tint::Blocked),
            opacity: Opacity::Full,
        };
        assert_eq!(colors.tag(blocked).value, 5 | (6 << 16));
        // Until they are known, the teams' in turn.
        assert_eq!(colors.rgb(player(2)), [255, 0, 0]);
        let (gold, rose) = (name("gold"), name("rose"));
        let held = |value| colors.color_of(Team::new(1), |_| value);
        assert_eq!(held(Some(&gold)), [255, 255, 0]);
        assert_eq!(held(None), [0, 0, 255]);
        // A value the file gives no color is its team's too.
        assert_eq!(held(Some(&rose)), [0, 0, 255]);
        colors.players[2] = [255, 255, 0];
        assert_eq!(colors.rgb(player(2)), [255, 255, 0]);
        assert_eq!(colors.linear()[4], [1.0, 1.0, 0.0, 1.0]);
    }
}
