use std::any::Any;
use std::sync::Arc;

use campfire_actions::{
    ActionBook, ActionsData, EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt,
    ListedEffect, ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, Listed, Section};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, ScriptCall, Status, View};
use campfire_sim::Capability;
use campfire_values::{ActionId, Number};
use serde::Deserialize;

use crate::combat_effect::CombatEffect;
use crate::error::DetonateError;
use crate::weapon::Weapon;

/// `detonate = { weapon, past_host }`: sets off the splash of the attack `weapon` of the action's
/// package about the place of the unit it applies to, from the acting unit, as a pulse's shot at
/// its place goes off, so a death action fires its unit's death weapon at its last place
/// (04-capabilities/combat.md, A detonation is an effect); under `past_host`, about the body of
/// the host that unit is stuck to, its rings counting from the body's edge, as Zero Hour's booby
/// trap adds its building's bounding circle to its weapon's radii (04-capabilities/actions.md, A
/// booby trap goes off as its building is used).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetonateEffectData {
    pub weapon: DeclaredName,
    #[serde(default)]
    pub past_host: bool,
}

/// A listed detonation, its weapon resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DetonateEffectSpec {
    weapon: ActionId,
    past_host: bool,
}

impl Listed for DetonateEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "detonate";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl DetonateEffectData {
    /// That each detonation names an attack of its action's package whose weapon splashes at
    /// once, with no projectile, as a pulse's does; an error at the action that holds one that
    /// does not. A match of no detonation builds no book for it.
    pub(crate) fn rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let mut books = None;
        for (package, source) in cx.packages() {
            let actions = source.content.get::<ActionsData>();
            for (id, action) in actions.into_iter().flat_map(|actions| &actions.0) {
                let detonations = action.effects().filter_map(|effect| {
                    let listed: &dyn Any = effect.does.as_ref();
                    listed.downcast_ref::<Self>()
                });
                for detonation in detonations {
                    let (actions, weapons) = match books {
                        Some(books) => books,
                        None => *books.insert((
                            cx.book::<ActionBook>()?,
                            cx.book::<ById<ActionId, Weapon>>()?,
                        )),
                    };
                    let name = &detonation.weapon;
                    let weapon = actions.names().named((package, name.as_str()));
                    let problem = match weapon.and_then(|weapon| weapons.get(weapon)) {
                        None => DetonateError::NotAttack(name.clone()),
                        Some(weapon) if weapon.splash().is_none() => {
                            DetonateError::NoSplash(name.clone())
                        }
                        Some(weapon) if weapon.fires_projectile() => {
                            DetonateError::Projectile(name.clone())
                        }
                        Some(_) => continue,
                    };
                    let at = BookPlace::Entry {
                        table: ActionsData::KEY,
                        name: id.clone(),
                    };
                    return Err(BookError::rule(package, at, problem));
                }
            }
        }
        Ok(())
    }
}

impl ListedEffect for DetonateEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Combat)
    }

    fn numbers(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn durations(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn counts(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn modifier(&self) -> Option<&DeclaredName> {
        None
    }

    fn held(&self) -> Vec<&EffectData> {
        Vec::new()
    }

    fn takes_point(&self) -> bool {
        false
    }

    fn rule(&self, _: &dyn EffectRuleCx) -> Result<(), BookError> {
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        let names = cx.names();
        let weapon = names.named::<ActionId>((names.package(), self.weapon.as_str()))?;
        Ok(Arc::new(DetonateEffectSpec {
            weapon,
            past_host: self.past_host,
        }))
    }
}

impl ListedSpec for DetonateEffectSpec {
    /// Draws the splash's roll from the acting unit's sequence, as an attack's windup draws one.
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        let roll = frame
            .extension_mut::<ScriptCall>()
            .expect("every match with lists draws")
            .fraction();
        frame.queue(CombatEffect::Detonate {
            unit: at.unit(frame),
            weapon: self.weapon,
            roll,
            past_host: self.past_host,
        });
        Ok(())
    }
}
