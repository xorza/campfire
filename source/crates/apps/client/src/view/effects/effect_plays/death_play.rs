use campfire_client_files::DeathLook;
use campfire_combat::DeathWayId;
use campfire_common::ErrorReport;
use campfire_names::{Filter, MatchNames};
use campfire_values::{Bits256, DeathKind, NameId, PackageIndex, TagSet};
use tracing::error;

use crate::view::dying::dying_play::DyingPlay;
use crate::view::effects::effect_book::{EffectBook, ListId};
use crate::view::effects::fall_run::FallPlay;
use crate::view::effects::wreck_run::WreckPlay;

/// What a type's death plays, each name resolved once: each way's, by the way's place among its
/// type's ways (04-capabilities/combat.md, A death takes a way of its type), and its dies, which
/// play as a death of their kinds starts (02-engine-core.md, A death plays by its kind).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct DeathPlay {
    pub(crate) ways: Box<[WayPlay]>,
    pub(crate) dies: Box<[DiePlay]>,
}

/// What a way of a type's death plays: one list drawn of each of its phases' as its unit dies, at
/// its middle and as it goes, of those the book holds (02-engine-core.md, A death plays its
/// phases); one wreck list drawn of each phase's (02-engine-core.md, A death names its wrecks by
/// phase); its fall (02-engine-core.md, An aircraft's death falls as a wreck); and how its
/// drawing moves as it dies (02-engine-core.md, A dying look may sink, collapse or fall).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct WayPlay {
    pub(crate) start: Vec<ListId>,
    pub(crate) middle: Vec<ListId>,
    pub(crate) end: Vec<ListId>,
    pub(crate) wrecks: [Vec<Vec<WreckPlay>>; 3],
    pub(crate) fall: Option<FallPlay>,
    pub(crate) dying: Option<DyingPlay>,
}

/// What a die plays as a death of its kinds whose unit's tags pass its test starts: one of its
/// lists and one of its wreck lists, each drawn.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DiePlay {
    pub(crate) deaths: Bits256,
    pub(crate) when: Option<Filter>,
    pub(crate) effects: Vec<ListId>,
    pub(crate) wrecks: Vec<Vec<WreckPlay>>,
}

impl DeathPlay {
    /// The play of `look`, of `book`'s lists and `names`' death kinds and tags, its wrecks of the
    /// mode's own package's models: a die of a kind or a tag of no name plays not, logged.
    pub(crate) fn of(look: &DeathLook, book: &EffectBook, names: &MatchNames) -> Self {
        let lists = |names: &[_]| names.iter().filter_map(|name| book.list_id(name)).collect();
        let throws = |lists| WreckPlay::lists(lists, PackageIndex::MODE);
        let ways = look.ways.iter().map(|way| WayPlay {
            start: lists(&way.start),
            middle: lists(&way.middle),
            end: lists(&way.end),
            wrecks: [
                throws(&way.wrecks.start),
                throws(&way.wrecks.middle),
                throws(&way.wrecks.end),
            ],
            fall: (way.fall.as_ref()).map(|fall| FallPlay::of(fall, book)),
            dying: way.motion.as_ref().map(DyingPlay::of),
        });
        let dies = look.dies.iter().filter_map(|die| {
            let mut deaths = if die.deaths.is_empty() {
                Bits256::ALL
            } else {
                Bits256::NONE
            };
            for name in &die.deaths {
                let Some(kind) = names.named::<DeathKind>(name.as_str()) else {
                    error!(kind = %name, "a look's die plays a death kind of no name");
                    return None;
                };
                deaths = deaths.with(kind.index());
            }
            let when = die
                .when
                .as_ref()
                .map(|when| Filter::resolve(when.filter(), names.tags()));
            let when = match when.transpose() {
                Ok(when) => when,
                Err(unknown) => {
                    error!(error = %ErrorReport::of(&unknown), "a look's die tests a tag of no name");
                    return None;
                }
            };
            Some(DiePlay {
                deaths,
                when,
                effects: lists(&die.effects),
                wrecks: throws(&die.wrecks),
            })
        });
        Self {
            ways: ways.collect(),
            dies: dies.collect(),
        }
    }

    /// Whether it plays nothing.
    pub(crate) fn is_empty(&self) -> bool {
        self.ways.iter().all(|way| *way == WayPlay::default()) && self.dies.is_empty()
    }

    /// What the way `way` plays; none of a way its look gives nothing.
    pub(crate) fn way(&self, way: DeathWayId) -> Option<&WayPlay> {
        self.ways.get(way.index())
    }

    /// The dies a death of `kind` plays, of a unit of `tags` as it died.
    pub(crate) fn dies(&self, kind: DeathKind, tags: TagSet) -> impl Iterator<Item = &DiePlay> {
        self.dies.iter().filter(move |die| {
            die.deaths.contains(kind.index()) && die.when.is_none_or(|when| when.selects_tags(tags))
        })
    }
}
