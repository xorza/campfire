use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, NamesListError, Section};
use campfire_units::Owner;
use campfire_values::{NameId, Names, NamesError};

use crate::mode_stances_data::ModeStancesData;
use crate::stance_data::StanceData;
use crate::stance_id::StanceId;
use crate::unit_stance::UnitStance;

/// The mode's stances, by their ids, and their names (04-capabilities/control.md, A unit may hold
/// a stance). Package data, not state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct StanceBook {
    names: Arc<Names<StanceId>>,
    stances: Vec<StanceData>,
}

impl Book for StanceBook {
    const SCRIPTS_ONLY: bool = false;
}

impl StanceBook {
    /// The mode's `[stances]`, none when it gives none.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let stances = cx.mode_section::<ModeStancesData>().cloned();
        Self::of(&stances.unwrap_or_default())
            .map_err(|error| BookAt::mode(BookPlace::Section(ModeStancesData::KEY)).rule(error))
    }

    /// The stances of `data`, in the order of their names, as their ids count them; an error past
    /// the most stances a mode declares.
    pub fn of(data: &ModeStancesData) -> Result<Self, NamesListError> {
        let mut names = Names::default();
        for name in data.0.keys() {
            names.try_add(name.as_str()).map_err(|error| match error {
                NamesError::Full => NamesListError::TooMany,
                NamesError::Repeated => NamesListError::Repeated(name.clone()),
            })?;
        }
        Ok(Self {
            names: Arc::new(names),
            stances: data.0.values().copied().collect(),
        })
    }

    /// The names of the mode's stances, which a call names one by.
    pub(crate) fn name_table(cx: &BookCx<'_>) -> Result<Arc<Names<StanceId>>, BookError> {
        Ok(Arc::clone(cx.book::<Self>()?.names()))
    }

    /// The names of its stances.
    pub(crate) const fn names(&self) -> &Arc<Names<StanceId>> {
        &self.names
    }

    /// Stance `id`; `None` for one the mode does not declare.
    pub fn get(&self, id: StanceId) -> Option<&StanceData> {
        self.stances.get(id.index())
    }

    /// How a unit of `stance` and `owner` holds back: as its stance says while it keeps the owner
    /// it had when given it, and not at all with none.
    pub(crate) fn of_unit(&self, stance: Option<&UnitStance>, owner: Option<&Owner>) -> StanceData {
        let held = stance.filter(|stance| stance.owner == owner.map(|owner| owner.player_slot()));
        held.map_or(StanceData::NONE, |stance| {
            *self.get(stance.id).expect("a unit's stance is the mode's")
        })
    }
}
