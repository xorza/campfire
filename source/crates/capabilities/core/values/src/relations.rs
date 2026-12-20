use std::array;

#[cfg(feature = "ecs")]
use bevy_ecs::component::Component;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::names::NameId;
use crate::relation::Relation;
use crate::team::Team;
use crate::team_set::TeamSet;

/// How the match's teams regard each other, and which friendly pairs share vision: state on the
/// match's entity, which `ctx.set_relation` changes. A pair it does not hold is hostile, and
/// would share vision were it friendly; a team is friendly to itself.
#[cfg_attr(feature = "ecs", derive(Component))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Relations {
    /// The pairs that differ from the default, the lower team first, sorted by their teams.
    pairs: Vec<RelationPair>,
    /// Derived from the pairs, as each change of them derives it again.
    #[serde(skip)]
    roots: VisionRoots,
}

/// The lowest team of each team's vision group, by team index: two teams see as one when their
/// roots are one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VisionRoots([u8; Team::LIMIT]);

/// Each team its own group, as no pair shares vision.
impl Default for VisionRoots {
    fn default() -> Self {
        Self(array::from_fn(|at| {
            u8::try_from(at).expect("a team index fits u8")
        }))
    }
}

/// A pair of teams, `a` below `b`, as they regard each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct RelationPair {
    a: Team,
    b: Team,
    /// How `a` regards `b`, then how `b` regards `a`.
    regards: [Relation; 2],
    vision: VisionShare,
}

impl RelationPair {
    /// The pair of `of` and `other` as it is where none is held.
    fn unheld(of: Team, other: Team) -> Self {
        Self {
            a: of.min(other),
            b: of.max(other),
            regards: [Relation::Hostile; 2],
            vision: VisionShare::Shared,
        }
    }

    /// Whether it is as a pair that is not held: hostile both ways, and would share vision.
    const fn is_default(self) -> bool {
        matches!(self.regards, [Relation::Hostile, Relation::Hostile])
            && matches!(self.vision, VisionShare::Shared)
    }

    /// Whether the two share vision: either regards the other a friend, and neither an enemy
    /// (04-capabilities/vision.md, One friend's regard shares vision).
    fn shares_vision(self) -> bool {
        self.vision == VisionShare::Shared
            && self.regards.contains(&Relation::Friendly)
            && !self.regards.contains(&Relation::Hostile)
    }
}

/// Whether two teams, friends, see as one, sharing what each sees, or each alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisionShare {
    Shared,
    Apart,
}

impl Relations {
    /// How `of` regards `other`, which may regard `of` otherwise.
    pub fn between(&self, of: Team, other: Team) -> Relation {
        if of == other {
            return Relation::Friendly;
        }
        self.find(of, other).ok().map_or(Relation::Hostile, |at| {
            self.pairs[at].regards[usize::from(of > other)]
        })
    }

    /// Sets how the two teams, which differ, regard each other, and whether, friendly, they
    /// share `vision`.
    pub fn set(&mut self, of: Team, other: Team, relation: Relation, vision: VisionShare) {
        self.hold(RelationPair {
            regards: [relation; 2],
            vision,
            ..RelationPair::unheld(of, other)
        });
    }

    /// Sets how `of` alone regards `other`, another team, their vision as it was.
    pub fn regard(&mut self, of: Team, other: Team, relation: Relation) {
        let held = self.find(of, other);
        let mut pair = held.map_or_else(|_| RelationPair::unheld(of, other), |at| self.pairs[at]);
        pair.regards[usize::from(of > other)] = relation;
        self.hold(pair);
    }

    /// Holds `pair` in place of what its teams had, unless it is the default.
    fn hold(&mut self, pair: RelationPair) {
        assert_ne!(pair.a, pair.b, "a team's relation to itself is friendly");
        match (self.find(pair.a, pair.b), pair.is_default()) {
            (Ok(at), true) => drop(self.pairs.remove(at)),
            (Ok(at), false) => self.pairs[at] = pair,
            (Err(at), false) => self.pairs.insert(at, pair),
            (Err(_), true) => {}
        }
        self.roots = self.find_roots();
    }

    /// Each team a pair it holds names, as a restore checks them against the mode's.
    pub fn teams(&self) -> impl Iterator<Item = Team> + '_ {
        self.pairs.iter().flat_map(|pair| [pair.a, pair.b])
    }

    /// Each pair of teams that share vision, the lower team first.
    pub(crate) fn vision_pairs(&self) -> impl Iterator<Item = (Team, Team)> + '_ {
        self.pairs
            .iter()
            .filter(|pair| pair.shares_vision())
            .map(|pair| (pair.a, pair.b))
    }

    /// The teams that see as one with `team`: those it shares vision with, those they share it
    /// with, and so on, but none an enemy of another, `team` among them.
    pub fn vision_group(&self, team: Team) -> TeamSet {
        let roots = &self.roots.0;
        let own = roots[team.index()];
        (0..=u8::MAX)
            .filter(|&at| roots[usize::from(at)] == own)
            .fold(TeamSet::NONE, |group, at| group.with(Team::new(at)))
    }

    /// Whether `of` and `other` see as one, of one vision group.
    pub fn see_as_one(&self, of: Team, other: Team) -> bool {
        self.roots.0[of.index()] == self.roots.0[other.index()]
    }

    /// The lowest team of each team's vision group, by team index.
    pub const fn vision_lowest(&self) -> [u8; Team::LIMIT] {
        self.roots.0
    }

    /// The roots of the pairs, from one pass over those that share vision, in their teams' order:
    /// each joins its teams' groups but where the join would hold a team and one it or that
    /// regards an enemy, so a group holds no enemy (04-capabilities/vision.md, A vision group holds
    /// no enemy).
    fn find_roots(&self) -> VisionRoots {
        let VisionRoots(mut root) = VisionRoots::default();
        let find = |root: &mut [u8; Team::LIMIT], mut at: usize| {
            while usize::from(root[at]) != at {
                let up = usize::from(root[at]);
                root[at] = root[up];
                at = up;
            }
            at
        };
        let team = |at: usize| Team::new(u8::try_from(at).expect("a team index fits u8"));
        // By a group's root: its teams, and the teams at peace with each of them, neither
        // regarding the other an enemy.
        let mut members: [TeamSet; Team::LIMIT] = array::from_fn(|at| TeamSet::NONE.with(team(at)));
        let mut peace = members;
        for pair in self
            .pairs
            .iter()
            .filter(|pair| !pair.regards.contains(&Relation::Hostile))
        {
            peace[pair.a.index()] = peace[pair.a.index()].with(pair.b);
            peace[pair.b.index()] = peace[pair.b.index()].with(pair.a);
        }
        for (a, b) in self.vision_pairs() {
            let (a, b) = (find(&mut root, a.index()), find(&mut root, b.index()));
            if a == b || peace[a].common(members[b]) != members[b] {
                continue;
            }
            let (low, high) = (a.min(b), a.max(b));
            root[high] = u8::try_from(low).expect("a team index fits u8");
            members[low] = members[low].union(members[high]);
            peace[low] = peace[low].common(peace[high]);
        }
        // Every link points to a lower team, so in order each team's link is final already.
        for at in 0..Team::LIMIT {
            root[at] = root[usize::from(root[at])];
        }
        VisionRoots(root)
    }

    fn find(&self, of: Team, other: Team) -> Result<usize, usize> {
        let key = (of.min(other), of.max(other));
        self.pairs
            .binary_search_by_key(&key, |pair| (pair.a, pair.b))
    }
}

/// A snapshot is untrusted, so pairs out of order, of a team with itself, or that are the
/// default fail to decode.
impl<'de> Deserialize<'de> for Relations {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let pairs = Vec::<RelationPair>::deserialize(deserializer)?;
        let ordered = pairs
            .windows(2)
            .all(|two| (two[0].a, two[0].b) < (two[1].a, two[1].b));
        let held = |pair: &RelationPair| pair.a < pair.b && !pair.is_default();
        if !ordered || !pairs.iter().all(held) {
            return Err(D::Error::custom(
                "relations out of order or held needlessly",
            ));
        }
        let mut relations = Self {
            pairs,
            roots: VisionRoots::default(),
        };
        relations.roots = relations.find_roots();
        Ok(relations)
    }
}

#[cfg(feature = "ecs")]
mod ecs {
    use bevy_ecs::entity::Entity;
    use bevy_ecs::world::World;
    use campfire_sim::{OnAny, SimComponent};
    use campfire_states::{Replication, SentOnChange};
    use campfire_visibility::DataKind;

    use crate::relations::Relations;

    impl SimComponent for Relations {
        const NAME: &'static str = "units.relations";
        type Host = OnAny;

        // `units` declares its host, the match's entity, and checks its teams against the mode's.
        fn check(&self, _: &World, _: Entity) -> bool {
            true
        }
    }

    impl Replication for Relations {
        const KIND: DataKind = DataKind::Match;
        type Sending = SentOnChange;
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::{Binary, BinaryError};

    use super::*;

    #[test]
    fn a_regard_is_one_team_s_and_a_friend_s_shares_vision_unless_either_is_an_enemy() {
        let [a, b] = [3, 7].map(Team::new);
        // Each case: how `a` is set to regard `b`, how `b` regards `a`, and whether they see as
        // one.
        let cases = [
            (Relation::Hostile, Relation::Hostile, false),
            (Relation::Hostile, Relation::Neutral, false),
            (Relation::Hostile, Relation::Friendly, false),
            (Relation::Neutral, Relation::Hostile, false),
            (Relation::Neutral, Relation::Neutral, false),
            (Relation::Neutral, Relation::Friendly, true),
            (Relation::Friendly, Relation::Hostile, false),
            (Relation::Friendly, Relation::Neutral, true),
            (Relation::Friendly, Relation::Friendly, true),
        ];
        let mut relations = Relations::default();
        for (of_a, of_b, one) in cases {
            relations.regard(a, b, of_a);
            relations.regard(b, a, of_b);
            assert_eq!(relations.between(a, b), of_a);
            assert_eq!(relations.between(b, a), of_b);
            assert_eq!(relations.see_as_one(a, b), one, "{of_a:?} {of_b:?}");
            // A pair hostile both ways is the default, so not held.
            let held = of_a != Relation::Hostile || of_b != Relation::Hostile;
            assert_eq!(relations.pairs.len(), usize::from(held));
        }
    }

    #[test]
    fn a_vision_group_takes_a_friend_s_friend_only_at_peace_with_each_of_its_teams() {
        let [a, b, c, d] = [0, 1, 2, 200].map(Team::new);
        let mut relations = Relations::default();
        // `d` the friend of `a` and of `b`, which are enemies: the pair of `a` comes first, so
        // `d` sees with `a`, and `b` alone.
        relations.set(a, d, Relation::Friendly, VisionShare::Shared);
        relations.set(b, d, Relation::Friendly, VisionShare::Shared);
        assert_eq!(relations.vision_group(a), TeamSet::NONE.with(a).with(d));
        assert_eq!(relations.vision_group(b), TeamSet::NONE.with(b));
        // One regard of an enemy is enough: `b` neutral to `a` while `a` holds `b` an enemy.
        relations.regard(b, a, Relation::Neutral);
        assert_eq!(relations.vision_group(b), TeamSet::NONE.with(b));
        // At peace both ways, the three see as one.
        relations.regard(a, b, Relation::Neutral);
        let three = TeamSet::NONE.with(a).with(b).with(d);
        assert_eq!(relations.vision_group(b), three);
        // `c` the friend of `b`, an enemy of `a` and of `d`: the pair of `b` and `c` comes before
        // that of `b` and `d`, so `b` sees with `c`, and `a` with `d`; at peace with `a` but an
        // enemy of `d`, likewise; at peace with both, the four see as one.
        relations.set(b, c, Relation::Friendly, VisionShare::Shared);
        let pairs = [TeamSet::NONE.with(a).with(d), TeamSet::NONE.with(b).with(c)];
        assert_eq!([a, c].map(|team| relations.vision_group(team)), pairs);
        relations.set(a, c, Relation::Neutral, VisionShare::Shared);
        assert_eq!([a, c].map(|team| relations.vision_group(team)), pairs);
        relations.set(c, d, Relation::Neutral, VisionShare::Shared);
        assert_eq!(relations.vision_group(a), three.with(c));
    }

    #[test]
    fn a_pair_is_hostile_until_set_and_only_friends_share_vision() {
        let [a, b, c] = [0, 1, 200].map(Team::new);
        let mut relations = Relations::default();
        assert_eq!(relations.between(a, a), Relation::Friendly);
        assert_eq!(relations.between(a, b), Relation::Hostile);
        assert_eq!(relations.vision_pairs().count(), 0);
        // Set either way round, a pair reads the same both ways.
        relations.set(c, a, Relation::Friendly, VisionShare::Shared);
        relations.set(b, a, Relation::Neutral, VisionShare::Shared);
        assert_eq!(relations.between(a, c), Relation::Friendly);
        assert_eq!(relations.between(b, a), Relation::Neutral);
        assert_eq!(relations.vision_pairs().collect::<Vec<_>>(), [(a, c)]);
        // `a` and `c` share vision, so see as one; `b`, neutral, sees alone.
        assert!(relations.see_as_one(c, a) && !relations.see_as_one(a, b));
        assert_eq!(relations.vision_group(c), TeamSet::NONE.with(a).with(c));
        // Vision off holds through a change of relation; back to hostile with vision on, the pair
        // is the default and no longer held.
        relations.set(a, c, Relation::Friendly, VisionShare::Apart);
        relations.regard(c, a, Relation::Neutral);
        relations.regard(c, a, Relation::Friendly);
        assert_eq!(relations.vision_pairs().count(), 0);
        assert!(!relations.see_as_one(a, c));
        relations.set(a, b, Relation::Hostile, VisionShare::Shared);
        assert_eq!(relations.pairs.len(), 1);
        assert_eq!(relations.between(a, b), Relation::Hostile);
        assert_eq!(relations.between(b, b), Relation::Friendly);
        // A snapshot that holds a default pair fails to decode.
        let bytes = Binary::encode(&vec![(a, b, [Relation::Hostile; 2], VisionShare::Shared)]);
        assert_eq!(
            Binary::decode::<Relations>(&bytes).err(),
            Some(BinaryError::REFUSED)
        );
        // A decode derives the groups again: `a` and `c`, friends sharing vision, see as one.
        relations.set(a, c, Relation::Friendly, VisionShare::Shared);
        let bytes = Binary::encode(&relations);
        let decoded = Binary::decode::<Relations>(&bytes).unwrap();
        assert!(decoded.see_as_one(a, c));
        assert_eq!(decoded, relations);
    }
}
