use campfire_declarations::{BookCx, BookError, NameChecks};
use campfire_names::KindNames;
use campfire_units::PoolId;
use campfire_values::{Article, NameKind, NameScope, Named, ResourceId};

/// What a name of a cost takes from: a pool of the unit, or a resource of its player; the mode's
/// pools and player resources never share a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostTarget {
    Pool(PoolId),
    Resource(ResourceId),
}

impl CostTarget {
    /// What a cost named `name` takes from: one of the pools of `tables`, or else one of its
    /// player resources; `None` for a name neither holds, or a kind it holds no table of.
    pub fn named(tables: &KindNames, name: &str) -> Option<Self> {
        let pool = tables.named::<PoolId>(name).map(CostTarget::Pool);
        pool.or_else(|| tables.named::<ResourceId>(name).map(CostTarget::Resource))
    }

    /// Adds to `checks` how the load checks a cost's name: as one of a pool or a resource.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn name_check(_: &BookCx<'_>, checks: &mut NameChecks) -> Result<(), BookError> {
        checks.resolved(Self::NAMES, |tables, name| {
            Self::named(tables, name).is_some()
        });
        Ok(())
    }
}

impl Named for CostTarget {
    const NAMES: NameKind = NameKind::new("pool or player resource", Article::A, NameScope::Match);
}
