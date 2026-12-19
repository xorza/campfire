use std::collections::BTreeMap;
use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_common::DeclaredName;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, Section};
use campfire_math::Num;
use campfire_stats::{Level, StatBook};
use campfire_units::StatId;
use campfire_values::{NameId, Names, Stat, TrackId};

use crate::error::TrackError;
use crate::tracks::mode_tracks_data::ModeTracksData;
use crate::tracks::track_data::{TrackData, TrackHolder, TrackThresholds};
use crate::tracks::track_set::TrackSet;

/// The tracks a match loaded, by id, each with the experience of its levels. Package data, not
/// state: a restore loads it from the packages, as a new match does. A clone shares the tracks,
/// as the script view reads them.
#[derive(Resource, Debug, Clone)]
#[component(immutable)]
pub struct TrackBook(Arc<Tracks>);

/// The tracks of a `TrackBook`.
#[derive(Debug)]
struct Tracks {
    /// Shared with the script view.
    names: Arc<Names<TrackId>>,
    /// Every track's thresholds, track after track, from `starts[track]` to the next start.
    thresholds: Vec<Num>,
    starts: Vec<u32>,
    /// Who holds each track, by its id.
    holders: Vec<TrackHolder>,
    /// Every track's points from level 1 through each of its levels, track after track, from
    /// `starts[track]` plus the track's index, one more than its thresholds.
    points_through: Vec<u32>,
    /// The points level 1 of every player track gives, in all; none when no player track gives a
    /// point.
    player_start_points: Option<u32>,
    level: Option<TrackId>,
    /// The stat that scales each track's gains, by its id; none for a track of none.
    scales: Vec<Option<StatId>>,
}

impl TrackBook {
    /// The book of `tracks`, each scale resolved by `stat`; an error for more than
    /// `TrackId::LIMIT`, more than one the `level` track, points past a `u32`, of one track or of
    /// the players' tracks in all, so no gain of points overflows: a unit gains its `level`
    /// track's at most, a player its tracks', or a scale `stat` does not resolve or a player's
    /// track holds.
    pub fn new(
        tracks: &BTreeMap<DeclaredName, TrackData>,
        stat: impl Fn(&Stat) -> Option<StatId>,
    ) -> Result<Self, TrackError> {
        if tracks.len() > TrackId::LIMIT {
            return Err(TrackError::TooMany);
        }
        let mut names = Names::default();
        let mut book = Tracks {
            names: Arc::default(),
            thresholds: Vec::new(),
            starts: Vec::with_capacity(tracks.len() + 1),
            points_through: Vec::new(),
            player_start_points: None,
            holders: Vec::with_capacity(tracks.len()),
            level: None,
            scales: Vec::with_capacity(tracks.len()),
        };
        let (mut player_start, mut player_total) = (0_u32, 0_u32);
        for (name, track) in tracks {
            let id = names.add(name.as_str());
            book.starts.push(Tracks::start(book.thresholds.len()));
            let thresholds = track.levels.get().len();
            book.thresholds.extend_from_slice(track.levels.get());
            if !track.modifiers.is_empty() && track.modifiers.len() != thresholds {
                return Err(TrackError::Modifiers {
                    track: name.clone(),
                    given: track.modifiers.len(),
                    levels: thresholds,
                });
            }
            if let Some(points) = &track.points
                && points.len() != thresholds + 1
            {
                return Err(TrackError::Points {
                    track: name.clone(),
                    given: points.len(),
                    levels: thresholds + 1,
                });
            }
            let mut through = 0_u32;
            for level in 0..=thresholds {
                let points = track.points.as_ref().map_or(1, |points| points[level]);
                through = through
                    .checked_add(points)
                    .ok_or_else(|| TrackError::PointsTooMany(name.clone()))?;
                book.points_through.push(through);
            }
            if track.holder == TrackHolder::Player {
                player_total = player_total
                    .checked_add(through)
                    .ok_or(TrackError::PlayerPointsTooMany)?;
                // Level 1 of each gives its total at most, so the starts fit as the totals do.
                player_start += book.points_through[book.points_through.len() - thresholds - 1];
            }
            if track.level && track.holder == TrackHolder::Player {
                return Err(TrackError::PlayerLevel(name.clone()));
            }
            if let Some(points) = &track.points
                && !track.level
                && track.holder == TrackHolder::Unit
                && points.iter().any(|&points| points > 0)
            {
                return Err(TrackError::PointsOffLevel(name.clone()));
            }
            let scale = track.scale.as_ref().map(|scale| {
                if track.holder == TrackHolder::Player {
                    return Err(TrackError::PlayerScale(name.clone()));
                }
                stat(scale).ok_or_else(|| TrackError::Scale {
                    track: name.clone(),
                    stat: scale.clone(),
                })
            });
            book.scales.push(scale.transpose()?);
            book.holders.push(track.holder);
            if track.level {
                if book.level.is_some() {
                    return Err(TrackError::LevelTracks);
                }
                book.level = Some(id);
            }
        }
        book.starts.push(Tracks::start(book.thresholds.len()));
        book.player_start_points = (player_total > 0).then_some(player_start);
        book.names = Arc::new(names);
        Ok(Self(Arc::new(book)))
    }

    /// The tracks' names.
    pub fn names(&self) -> &Arc<Names<TrackId>> {
        &self.0.names
    }

    /// The track that is its units' `level`, if one is.
    pub fn level_track(&self) -> Option<TrackId> {
        self.0.level
    }

    /// How many levels `track` has: 1, and one for each threshold.
    pub fn levels(&self, track: TrackId) -> usize {
        let at = track.index();
        (self.0.starts[at + 1] - self.0.starts[at]) as usize + 1
    }

    /// The last level of `track`.
    pub fn last_level(&self, track: TrackId) -> Level {
        let last = u32::try_from(self.levels(track)).expect("levels fit u32");
        Level::new(last).expect("a track has level 1")
    }

    /// The stat that scales `track`'s gains; none for a track of none.
    pub fn scale(&self, track: TrackId) -> Option<StatId> {
        self.0.scales[track.index()]
    }

    /// Who holds `track`.
    pub fn holder(&self, track: TrackId) -> TrackHolder {
        self.0.holders[track.index()]
    }

    /// The tracks players hold.
    pub fn player_tracks(&self) -> TrackSet {
        let tracks = (0..self.0.holders.len()).map(TrackId::at);
        tracks
            .filter(|&track| self.holder(track) == TrackHolder::Player)
            .collect()
    }

    /// The points `track`'s levels give from level 1 through `level`, one it has.
    pub fn points_to(&self, track: TrackId, level: Level) -> u32 {
        let through = usize::try_from(level.get()).expect("a level fits usize");
        debug_assert!(through <= self.levels(track), "a level the track has");
        let at = track.index();
        self.0.points_through[self.0.starts[at] as usize + at + through - 1]
    }

    /// Whether any of `track`'s levels gives a point: whether all of them give any.
    pub fn gives_points(&self, track: TrackId) -> bool {
        let at = track.index();
        self.0.points_through[self.0.starts[at + 1] as usize + at] > 0
    }

    /// The points a player holds as the match starts, those level 1 of each player track gives;
    /// none in a mode whose player tracks give no point.
    pub fn player_start_points(&self) -> Option<u32> {
        self.0.player_start_points
    }

    /// The thresholds of `track`'s levels from 2.
    pub fn thresholds(&self, track: TrackId) -> TrackThresholds<'_> {
        let at = track.index();
        let start = self.0.starts[at] as usize;
        let end = self.0.starts[at + 1] as usize;
        TrackThresholds::of(&self.0.thresholds[start..end])
    }
}

impl Tracks {
    fn start(at: usize) -> u32 {
        u32::try_from(at).expect("thresholds fit u32")
    }
}

impl Default for TrackBook {
    fn default() -> Self {
        Self::new(&BTreeMap::new(), |_| None).expect("no tracks break no rule")
    }
}

impl Book for TrackBook {
    const SCRIPTS_ONLY: bool = false;
}

impl TrackBook {
    /// The mode's `[tracks]`; an error for more tracks than a match holds, or more than one that
    /// counts the units' level.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let none = BTreeMap::new();
        let tracks = cx.mode_section::<ModeTracksData>();
        let tracks = tracks.map_or(&none, |tracks| &tracks.0);
        let scales = tracks.values().any(|track| track.scale.is_some());
        let stats = scales.then(|| cx.book::<StatBook>()).transpose()?;
        let stat = |stat: &Stat| stats?.named(stat);
        Self::new(tracks, stat).map_err(|error| {
            let at = BookPlace::Section(ModeTracksData::KEY);
            BookAt::mode(at).rule(error)
        })
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::sync::Arc;

    use bevy_ecs::world::World;
    use campfire_common::DeclaredName;
    use campfire_declarations::internals::BookLoad;
    use campfire_math::Num;

    use crate::tracks::track_book::TrackBook;
    use crate::tracks::track_data::{Thresholds, TrackData};

    impl TrackBook {
        /// Puts the names of the book `world` holds in its match's names, as a test that loaded
        /// the book does.
        pub fn share_names(world: &mut World) {
            Self::share_table(world, |book| Arc::clone(book.names()));
        }

        /// The tests' tracks: `level`, its units' level, of levels 2 at 100 and 3 at 300, and
        /// `valor`, of level 2 at 50.
        pub fn sample() -> Self {
            let data = |levels: &[i64], level| {
                let levels = Thresholds::new(levels.iter().map(|&value| Num::int(value)));
                TrackData::new(levels.unwrap(), level)
            };
            let tracks = [
                ("level", data(&[100, 300], true)),
                ("valor", data(&[50], false)),
            ]
            .map(|(name, data)| (DeclaredName::new(name).unwrap(), data));
            Self::new(&tracks.into(), |_| None).unwrap()
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::points::Points;
    use crate::tracks::track_data::Thresholds;

    use super::*;

    fn track(levels: &[i64], level: bool) -> TrackData {
        let levels = Thresholds::new(levels.iter().map(|&value| Num::int(value)));
        TrackData::new(levels.unwrap(), level)
    }

    fn book(
        tracks: impl IntoIterator<Item = (&'static str, TrackData)>,
    ) -> Result<TrackBook, TrackError> {
        let tracks = tracks
            .into_iter()
            .map(|(name, data)| (DeclaredName::new(name).unwrap(), data));
        TrackBook::new(&tracks.collect(), |_| None)
    }

    #[test]
    fn a_track_gives_its_levels_points_and_its_modifiers_one_for_each_level() {
        // A point a level by default: levels 1 to 3 give 1, 2 and 3 in all. `points = [0, 2, 1]`
        // gives 0, 2 and 3; all of none gives no point, and a unit of it holds none.
        let id = TrackId::new(0);
        let default = book([("level", track(&[100, 300], true))]).unwrap();
        let to = |book: &TrackBook, level| book.points_to(id, Level::new(level).unwrap());
        assert_eq!([1, 2, 3].map(|level| to(&default, level)), [1, 2, 3]);
        let given = |points: Vec<u32>| TrackData {
            points: Some(points),
            ..track(&[100, 300], true)
        };
        let some = book([("level", given(vec![0, 2, 1]))]).unwrap();
        assert_eq!([1, 2, 3].map(|level| to(&some, level)), [0, 2, 3]);
        assert_eq!(
            Points::at_spawn(TrackSet::from([id]), &some).map(Points::get),
            Some(0)
        );
        let none = book([("level", given(vec![0, 0, 0]))]).unwrap();
        assert!(default.gives_points(id) && !none.gives_points(id));
        assert_eq!(Points::at_spawn(TrackSet::from([id]), &none), None);
        // Points one for each level, modifiers one for each level from 2, and points on the
        // `level` track alone.
        let name = || DeclaredName::new("level").unwrap();
        assert_eq!(
            book([("level", given(vec![1, 1]))]).err(),
            Some(TrackError::Points {
                track: name(),
                given: 2,
                levels: 3
            })
        );
        let modifiers = TrackData {
            modifiers: vec![DeclaredName::new("veteran").unwrap()],
            ..track(&[100, 300], true)
        };
        assert_eq!(
            book([("level", modifiers)]).err(),
            Some(TrackError::Modifiers {
                track: name(),
                given: 1,
                levels: 2
            })
        );
        let off = TrackData {
            points: Some(vec![1, 1]),
            ..track(&[50], false)
        };
        assert_eq!(
            book([("valor", off)]).err(),
            Some(TrackError::PointsOffLevel(
                DeclaredName::new("valor").unwrap()
            ))
        );
        // A scale resolves by its stat: `drill` to stat 4, read back by its track; `march` no
        // stat of the mode, and no player's track scales.
        let scaled = |stat: &str, holder| TrackData {
            scale: Some(Stat::named(stat).unwrap()),
            holder,
            ..track(&[50], false)
        };
        let stat = |stat: &Stat| (stat.name() == "drill").then_some(StatId::new(4));
        let tracks = |data| [(name(), data)].into();
        let drilled = TrackBook::new(&tracks(scaled("drill", TrackHolder::Unit)), stat).unwrap();
        assert_eq!(drilled.scale(TrackId::new(0)), Some(StatId::new(4)));
        assert_eq!(default.scale(id), None);
        assert_eq!(
            TrackBook::new(&tracks(scaled("march", TrackHolder::Unit)), stat).err(),
            Some(TrackError::Scale {
                track: name(),
                stat: Stat::named("march").unwrap(),
            })
        );
        assert_eq!(
            TrackBook::new(&tracks(scaled("drill", TrackHolder::Player)), stat).err(),
            Some(TrackError::PlayerScale(name()))
        );
    }

    #[test]
    fn a_tracks_points_sum_at_the_load_and_past_a_count_fail_it() {
        let given = |points: &[u32], holder| TrackData {
            points: Some(points.to_vec()),
            holder,
            ..track(&[100, 300][..points.len() - 1], holder == TrackHolder::Unit)
        };
        let name = |name| DeclaredName::new(name).unwrap();
        let id = TrackId::new(0);
        let to = |book: &TrackBook, level| book.points_to(id, Level::new(level).unwrap());
        // 2, 0 and 3 come to 2, 2 and 5 through each level.
        let some = book([("level", given(&[2, 0, 3], TrackHolder::Unit))]).unwrap();
        assert_eq!([1, 2, 3].map(|level| to(&some, level)), [2, 2, 5]);
        assert_eq!(some.player_start_points(), None);
        // The most a count holds loads, and one more fails, where the first level-up summed it.
        let most = book([("level", given(&[u32::MAX - 1, 1], TrackHolder::Unit))]).unwrap();
        assert_eq!(
            [1, 2].map(|level| to(&most, level)),
            [u32::MAX - 1, u32::MAX]
        );
        assert_eq!(
            book([("level", given(&[u32::MAX, 1], TrackHolder::Unit))]).err(),
            Some(TrackError::PointsTooMany(name("level")))
        );
        // A player starts with the points level 1 of each of its tracks gives, 2 and 3, and holds
        // those of every track at most, 2 + 5 + 3, which pass a count for tracks of `u32::MAX`
        // and of 1.
        let players = |first: &[u32], second: &[u32]| {
            book([
                ("fame", given(first, TrackHolder::Player)),
                ("rank", given(second, TrackHolder::Player)),
            ])
        };
        let start = |book: TrackBook| book.player_start_points();
        assert_eq!(players(&[2, 5], &[3, 0]).map(start), Ok(Some(5)));
        assert_eq!(players(&[0, 5], &[0, 0]).map(start), Ok(Some(0)));
        assert_eq!(players(&[0, 0], &[0, 0]).map(start), Ok(None));
        assert_eq!(
            players(&[u32::MAX - 1, 0], &[0, 1]).map(start),
            Ok(Some(u32::MAX - 1))
        );
        assert_eq!(
            players(&[u32::MAX, 0], &[1, 0]).err(),
            Some(TrackError::PlayerPointsTooMany)
        );
    }
}
