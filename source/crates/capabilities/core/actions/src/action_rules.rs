use std::collections::{BTreeMap, BTreeSet};

use campfire_common::DeclaredName;
use campfire_declarations::{
    BookAt, BookCx, BookError, BookPlace, NamedScript, NamedScripts, NamedTexts, ScriptParams,
    Section, SourceKind, UnitTypeData,
};
use campfire_script::ScriptRole;
use campfire_sim::Capability;
use campfire_units::PoolId;
use campfire_values::{
    ActionId, EngineTag, ModifierId, NameKind, Named, Names, PackageIndex, Param, ResourceId,
    UnitType, UnknownName,
};

use crate::Actions;
use crate::action_data::ActionData;
use crate::action_kind::ActionKind;
use crate::actions_data::ActionsData;
use crate::cooldown_holder::CooldownHolder;
use crate::cost_target::CostTarget;
use crate::delivery_section::DeliverySection;
use crate::error::{ActionProblem, SlotError};
use crate::list_hook::ListHook;
use crate::listed_effect::EffectRuleCx;
use crate::listed_effect::effect_data::EffectData;
use crate::listed_effect::effect_data::LaunchLists;
use crate::listed_effect::error::EffectRule;
use crate::listed_effect::listed_spec::EffectTo;
use crate::slot_kind::SlotKind;
use crate::slot_kinds::SlotKinds;
use crate::targeting::Targeting;
use crate::type_slots_data::TypeSlotsData;

/// What the rules of one action read: the match's build, the action's package and id, and that
/// package's unit types.
#[derive(Debug, Clone, Copy)]
struct ActionAt<'c, 'a> {
    cx: &'c BookCx<'a>,
    package: PackageIndex,
    id: &'c DeclaredName,
    units: &'c BTreeMap<DeclaredName, UnitTypeData>,
}

impl Actions {
    /// Adds the script of each package's action, which serves the action and reads its params.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn named_scripts(
        cx: &BookCx<'_>,
        scripts: &mut NamedScripts,
    ) -> Result<(), BookError> {
        for (package, source) in cx.packages() {
            let actions = source.content.get::<ActionsData>();
            for action in actions.into_iter().flat_map(|actions| actions.0.values()) {
                if let Some(script) = &action.keys.script {
                    let params = ScriptParams::Named(action.keys.params.keys().cloned().collect());
                    scripts.name(NamedScript {
                        package,
                        path: script.clone(),
                        by: package,
                        role: ScriptRole::Action,
                        params,
                    });
                }
            }
        }
        Ok(())
    }

    /// Adds the name of each package's action that gives one, a message of its package.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn named_texts(cx: &BookCx<'_>, messages: &mut NamedTexts) -> Result<(), BookError> {
        for (package, source) in cx.packages() {
            let actions = source.content.get::<ActionsData>();
            for (id, action) in actions.into_iter().flat_map(|actions| &actions.0) {
                if let Some(name) = &action.keys.name {
                    let place = BookPlace::Entry {
                        table: ActionsData::KEY,
                        name: id.clone(),
                    };
                    messages.name(BookAt { package, place }, name);
                }
            }
        }
        Ok(())
    }

    /// The rules of every package's actions and of its unit types' slots: each action's pipeline
    /// fields its kind takes, the capabilities its kind, its delivery and its effects use, its
    /// effects' units, the names of its costs, its modifiers and its params; each slot of a unit
    /// type holds an action once; and each action of an avatar package sits in a slot of the
    /// package's types.
    pub(crate) fn rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let no_pools = Names::default();
        let pools = cx.names_if::<PoolId>()?;
        let pools = pools.map_or(&no_pools, |pools| &**pools);
        let no_resources = Names::default();
        let resources = cx.names_if::<ResourceId>()?;
        let resources = resources.map_or(&no_resources, |resources| &**resources);
        let modifiers = cx.names_if::<ModifierId>()?;
        let modifiers = modifiers.map(|modifiers| &**modifiers);
        for (package, source) in cx.packages() {
            let Some(actions) = source.content.get::<ActionsData>() else {
                continue;
            };
            for (id, action) in &actions.0 {
                let at = ActionAt {
                    cx,
                    package,
                    id,
                    units: source.units,
                };
                at.kind(action)?;
                at.cooldown_of(action, actions)?;
                at.unslotted(action, source.kind)?;
                at.effects(action)?;
                if let Some(delivery) = &action.delivery {
                    at.delivery(&**delivery)?;
                }
                let costs = action.cost_names();
                let mut costs = costs
                    .filter(|name| CostTarget::named(pools, resources, name.as_str()).is_none());
                if let Some(name) = costs.next() {
                    return Err(at.unknown(CostTarget::NAMES, name));
                }
                let held = |name: &&DeclaredName| {
                    modifiers.is_some_and(|modifiers| {
                        modifiers.named((package, name.as_str())).is_some()
                    })
                };
                if let Some(name) = action.modifiers().find(|name| !held(name)) {
                    return Err(at.unknown(ModifierId::NAMES, name));
                }
                if let Some(name) = action
                    .param_refs()
                    .find(|name| !action.keys.params.contains_key(*name))
                {
                    return Err(at.unknown(Param::NAMES, name));
                }
            }
        }
        Self::slots_rule(cx)
    }

    /// The rule of the unit types' slots: each of a kind the mode declares, holding actions of
    /// its type's package of kinds a slot holds, each once; and each action of an avatar package sits in a slot of the
    /// avatar or of the package's types that stand.
    fn slots_rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let kinds = cx.mode_section::<SlotKinds>();
        for unit in cx.types() {
            let Some(slots) = unit.data.section::<TypeSlotsData>() else {
                continue;
            };
            let unknown = |of, name| unit.at().unknown(UnknownName::new(of, name));
            let actions = cx.package(unit.package).content.get::<ActionsData>();
            let mut slotted = BTreeSet::new();
            for (kind, ids) in &slots.0 {
                if kinds.is_none_or(|kinds| kinds.names().named(kind.as_str()).is_none()) {
                    return Err(unknown(SlotKind::NAMES, kind));
                }
                for id in ids {
                    if actions.is_none_or(|actions| !actions.0.contains_key(id)) {
                        return Err(unknown(ActionId::NAMES, id));
                    }
                    let unslotted = actions
                        .and_then(|actions| actions.0.get(id))
                        .is_some_and(|action| action.kind().unslotted().is_some());
                    if unslotted {
                        let problem = SlotError::Unslotted(id.clone());
                        return Err(unit.at().rule(problem));
                    }
                    if !slotted.insert(id) {
                        let problem = SlotError::Repeated(id.clone());
                        return Err(unit.at().rule(problem));
                    }
                }
            }
        }
        for (package, source) in cx.packages() {
            let SourceKind::Avatar(avatar) = source.kind else {
                continue;
            };
            let standing = source.units.values().filter(|unit| !unit.delivers());
            let slots = standing
                .chain([avatar])
                .filter_map(|unit| unit.section::<TypeSlotsData>());
            let slotted: BTreeSet<&DeclaredName> =
                slots.flat_map(|slots| slots.0.values()).flatten().collect();
            let actions = source.content.get::<ActionsData>().into_iter();
            let mut actions = actions.flat_map(|actions| actions.0.keys());
            if let Some(id) = actions.find(|id| !slotted.contains(id)) {
                let at = BookPlace::Entry {
                    table: ActionsData::KEY,
                    name: id.clone(),
                };
                return Err(BookAt { package, place: at }.rule(ActionProblem::Unslotted));
            }
        }
        Ok(())
    }
}

impl ActionAt<'_, '_> {
    fn place(self) -> BookPlace {
        BookPlace::Entry {
            table: ActionsData::KEY,
            name: self.id.clone(),
        }
    }

    fn at(self) -> BookAt {
        BookAt {
            package: self.package,
            place: self.place(),
        }
    }

    fn problem(self, problem: ActionProblem) -> BookError {
        self.at().rule(problem)
    }

    fn unknown(self, of: NameKind, name: &DeclaredName) -> BookError {
        self.at().unknown(UnknownName::new(of, name))
    }

    fn require(self, capability: Capability) -> Result<(), BookError> {
        self.cx.require(capability, || self.at())
    }

    /// Its share of a cooldown, `cooldown_of`: of an action of its package, `actions`, whose
    /// player keeps its cooldown and shares none, as its own player keeps it.
    fn cooldown_of(self, action: &ActionData, actions: &ActionsData) -> Result<(), BookError> {
        let Some(of) = &action.keys.cooldown_of else {
            return Ok(());
        };
        let Some(shared) = actions.0.get(of) else {
            return Err(self.unknown(ActionId::NAMES, of));
        };
        let player = |action: &ActionData| action.keys.cooldown_holder == CooldownHolder::Player;
        if !player(action) || !player(shared) || shared.keys.cooldown_of.is_some() {
            return Err(self.problem(ActionProblem::CooldownOf));
        }
        Ok(())
    }

    /// Its kind: the pipeline's fields its section takes, and the capabilities its section
    /// needs. A clamp only of an aim at a point, a trip only of an aim at a unit, and a hold only
    /// of a toggle or a channel.
    fn kind(self, action: &ActionData) -> Result<(), BookError> {
        if let Some(field) = action.misused() {
            return Err(self.problem(ActionProblem::KindField(field)));
        }
        if action.keys.clamp_to_range && action.keys.targeting != Targeting::Point {
            return Err(self.problem(ActionProblem::ClampAims));
        }
        if action.keys.trips && !matches!(action.keys.targeting, Targeting::Unit(_)) {
            return Err(self.problem(ActionProblem::TripAims));
        }
        if action.keys.hold.is_some()
            && action.keys.toggle.is_none()
            && action.keys.channel.is_none()
        {
            return Err(self.problem(ActionProblem::HoldAlone));
        }
        let keys = &action.keys;
        let cools = keys.starts_cooling || keys.cooldown_waits;
        if cools && keys.cooldown_holder == CooldownHolder::Player {
            return Err(self.problem(ActionProblem::PlayerCools));
        }
        action
            .section
            .needs()
            .iter()
            .try_for_each(|&capability| self.require(capability))
    }

    /// An action of a kind that sits in no slot: in no loadout, as only what runs it names it, and
    /// aiming as its runner gives its target (04-capabilities/actions.md, An action of no slot
    /// aims as its runner gives).
    fn unslotted(self, action: &ActionData, source: SourceKind<'_>) -> Result<(), BookError> {
        let Some(aim) = action.kind().unslotted() else {
            return Ok(());
        };
        if matches!(source, SourceKind::Loadout) {
            return Err(self.problem(ActionProblem::LoadoutHolds));
        }
        if !aim.holds(&action.keys.targeting) {
            return Err(self.problem(ActionProblem::UnslottedAims));
        }
        Ok(())
    }

    /// Its delivery: of the capability of its form, and a unit type of its package.
    fn delivery(self, delivery: &dyn DeliverySection) -> Result<(), BookError> {
        self.require(delivery.capability())?;
        let name = delivery.unit_type();
        if !self.units.contains_key(name) {
            return Err(self.unknown(UnitType::NAMES, name));
        }
        Ok(())
    }

    /// Its effect lists: a hit's list only of an action that delivers, or of an attack, which
    /// reaches its target at once, an end's only of one that delivers, whose delivery ends
    /// somewhere, or of an attack, whose shot ends where it strikes, and a channel's tick's only of
    /// one that channels; and each list as `effect_list` checks it.
    fn effects(self, action: &ActionData) -> Result<(), BookError> {
        for (list, effects) in action.effect_lists() {
            let delivers = match list {
                ListHook::OnResolve => true,
                ListHook::OnHit => action.delivery.is_some() || action.kind() == ActionKind::Attack,
                ListHook::OnEnd => action.delivery.is_some() || action.kind() == ActionKind::Attack,
                ListHook::OnChannelTick => true,
            };
            if !effects.is_empty() && !delivers {
                let rule = EffectRule::NoDelivery;
                return Err(self.problem(ActionProblem::Effect { list, rule }));
            }
            if list == ListHook::OnChannelTick
                && !effects.is_empty()
                && action.keys.channel.is_none()
            {
                let rule = EffectRule::NoChannel;
                return Err(self.problem(ActionProblem::Effect { list, rule }));
            }
            let reaches = match list {
                ListHook::OnResolve | ListHook::OnChannelTick => {
                    matches!(action.keys.targeting, Targeting::Unit(_))
                }
                ListHook::OnHit => true,
                ListHook::OnEnd => false,
            };
            self.effect_list(action, list, effects, reaches)?;
        }
        Ok(())
    }

    /// The list `effects`, which runs before `list` and reaches a unit when `reaches`: each effect
    /// of a capability the mode declares, to a unit the list reaches, unless it takes the point an
    /// `on_resolve` aimed at a point or an end reached, and each effect's own rules.
    fn effect_list(
        self,
        action: &ActionData,
        list: ListHook,
        effects: &[EffectData],
        reaches: bool,
    ) -> Result<(), BookError> {
        // An `on_resolve` aimed at a point reaches no unit, nor does an end, which reaches the
        // point its delivery ended at, and a spawn there takes the point
        // (04-capabilities/actions.md, An end reaches its point).
        let aims_point = match list {
            ListHook::OnResolve | ListHook::OnChannelTick => matches!(
                action.keys.targeting,
                Targeting::Point | Targeting::Direction
            ),
            ListHook::OnHit => false,
            ListHook::OnEnd => true,
        };
        for effect in effects {
            let cx = ListRules {
                at: self,
                action,
                list,
                reaches,
                to: effect.to,
            };
            let placed = aims_point && effect.does.takes_point();
            if effect.to == EffectTo::Reached && !reaches && !placed {
                return Err(cx.fail(EffectRule::NoUnit));
            }
            if let Some(capability) = effect.does.needs() {
                self.require(capability)?;
            }
            effect.does.rule(&cx)?;
        }
        Ok(())
    }
}

/// What the rules of a listed effect read: its action, in its package, its list, `list`, which
/// reaches a unit when `reaches`, and whom it applies to, `to`.
#[derive(Debug, Clone, Copy)]
struct ListRules<'c, 'a> {
    at: ActionAt<'c, 'a>,
    action: &'c ActionData,
    list: ListHook,
    reaches: bool,
    to: EffectTo,
}

impl EffectRuleCx for ListRules<'_, '_> {
    fn reaches(&self) -> bool {
        self.reaches
    }

    fn to(&self) -> EffectTo {
        self.to
    }

    fn package_type(&self, name: &DeclaredName) -> Option<&UnitTypeData> {
        self.at.units.get(name)
    }

    fn package_action(&self, name: &DeclaredName) -> Option<ActionKind> {
        ActionsData::kind_of(self.at.cx, self.at.package, name)
    }

    fn engine_tag(&self, tag: &DeclaredName) -> bool {
        EngineTag::named(self.at.cx.source().engine_tags, tag.as_str()).is_some()
    }

    fn fail(&self, rule: EffectRule) -> BookError {
        self.at.problem(ActionProblem::Effect {
            list: self.list,
            rule,
        })
    }

    fn unknown(&self, of: NameKind, name: &DeclaredName) -> BookError {
        self.at.unknown(of, name)
    }

    fn at(&self) -> BookAt {
        self.at.at()
    }

    fn lists(&self, lists: &LaunchLists) -> Result<(), BookError> {
        let (at, action) = (self.at, self.action);
        at.effect_list(action, ListHook::OnHit, &lists.on_hit, true)?;
        at.effect_list(action, ListHook::OnEnd, &lists.on_end, false)
    }

    fn applied(&self, effects: &[EffectData]) -> Result<(), BookError> {
        self.at
            .effect_list(self.action, self.list, effects, self.reaches)
    }
}
