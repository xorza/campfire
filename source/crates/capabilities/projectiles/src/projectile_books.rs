use std::mem;

use campfire_actions::{ActionsData, DeliveryAims, ListHook, Targeting};
use campfire_declarations::{BookAt, BookCx, BookError, BookPlace, Section};
use campfire_math::Num;
use campfire_script::ScriptRole;
use campfire_stats::MoveSpeedCap;
use campfire_units::ScriptBook;

use crate::Projectiles;
use crate::error::{ProjectileDeliveryError, ProjectileError};
use crate::projectile_data::{ProjectileData, ProjectileFlightData, ProjectileHits};
use crate::projectile_delivery_data::ProjectileDeliveryData;
use crate::projectile_flight::ProjectileFlight;

impl Projectiles {
    /// The rule of every projectile type: a homing one is faster than the mode's move speed cap,
    /// and one that hits nothing neither homes, stops on a hit, hits once a cast, nor is wide on
    /// a line, steered or falling, as a curve's width meets its target.
    pub(crate) fn rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let cap = cx.given::<MoveSpeedCap>().map_or(Num::MAX, |cap| cap.0);
        for unit in cx.types() {
            let Some(projectile) = unit.data.section::<ProjectileData>() else {
                continue;
            };
            let fail = |problem| Err(unit.at().rule(problem));
            let wide = projectile.width() > Num::ZERO;
            let hits_aside = match projectile.flight() {
                ProjectileFlightData::Line(line) | ProjectileFlightData::Homing(line)
                    if line.gravity.is_some() =>
                {
                    return fail(ProjectileError::Gravity);
                }
                ProjectileFlightData::Homing(_) if projectile.speed() <= cap => {
                    return fail(ProjectileError::NotFaster);
                }
                ProjectileFlightData::Homing(_) => true,
                ProjectileFlightData::Line(line) => line.stop_on_hit || line.once_per_cast || wide,
                ProjectileFlightData::Curve(_) => false,
                ProjectileFlightData::Steered(_) | ProjectileFlightData::Fall(_) => wide,
            };
            if *projectile.hits() == ProjectileHits::Nothing && hits_aside {
                return fail(ProjectileError::HitsNothing);
            }
        }
        Ok(())
    }

    /// The rule of every action's projectile delivery: a unit type of the projectile section,
    /// aimed; a homing one alone and at a unit, a curve, a steer or a fall at a unit or a point,
    /// several of no spread flying together; one that
    /// hits a unit when the action has an `on_hit` list or hook, as a curve always meets what it
    /// aims at.
    pub(crate) fn deliveries_rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let scripts = cx.given::<ScriptBook>();
        for (package, source) in cx.packages() {
            let Some(actions) = source.content.get::<ActionsData>() else {
                continue;
            };
            for (id, action) in &actions.0 {
                let Some(ProjectileDeliveryData {
                    projectile: unit_type,
                    count,
                    spread_deg,
                }) = action.delivery()
                else {
                    continue;
                };
                let fail = |problem| {
                    let at = BookAt {
                        package,
                        place: BookPlace::Entry {
                            table: ActionsData::KEY,
                            name: id.clone(),
                        },
                    };
                    Err(at.rule(problem))
                };
                // A type the package does not have is the actions' problem.
                let Some(unit) = source.units.get(unit_type) else {
                    continue;
                };
                let Some(projectile) = unit.section::<ProjectileData>() else {
                    return fail(ProjectileDeliveryError::NotProjectile(unit_type.clone()));
                };
                let at_unit = matches!(action.keys.targeting, Targeting::Unit(_));
                let along = action.keys.targeting == Targeting::Direction;
                // A script the package does not hold is the scripts' problem, and defines no hook.
                let script = action
                    .keys
                    .script
                    .as_ref()
                    .and_then(|path| cx.script(package, path).ok());
                let hooks = scripts.map(|scripts| scripts.defines(script, ScriptRole::Action));
                let hooks_hit = hooks.is_some_and(|hooks| hooks.contains(ListHook::OnHit.hook()));
                let kind = projectile.kind();
                let several = count.get() > 1;
                // Aimed flights of no spread fly together (04-capabilities/actions.md, Aimed
                // projectiles of no spread fly together).
                let fans = several && *spread_deg != Num::ZERO;
                let problem = match kind {
                    ProjectileFlight::Homing
                    | ProjectileFlight::Line
                    | ProjectileFlight::Curve
                    | ProjectileFlight::Steered
                        if action.keys.targeting == Targeting::None =>
                    {
                        ProjectileDeliveryError::NoAim
                    }
                    ProjectileFlight::Homing if !at_unit || several => {
                        ProjectileDeliveryError::Homing
                    }
                    ProjectileFlight::Curve if along || fans => ProjectileDeliveryError::Curve,
                    ProjectileFlight::Steered if along || fans => ProjectileDeliveryError::Steered,
                    ProjectileFlight::Fall if along || fans => ProjectileDeliveryError::Fall,
                    ProjectileFlight::Line | ProjectileFlight::Homing
                        if *projectile.hits() == ProjectileHits::Nothing
                            && (hooks_hit || !action.on_hit.is_empty()) =>
                    {
                        ProjectileDeliveryError::NoHit
                    }
                    _ => continue,
                };
                return fail(problem);
            }
        }
        Ok(())
    }

    /// How an action that delivers each projectile type aims, as the type flies.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn aims(cx: &BookCx<'_>, aims: &mut DeliveryAims) -> Result<(), BookError> {
        let mut by_type = mem::take(&mut aims.0).reopen();
        for unit in cx.types() {
            if let Some(projectile) = unit.data.section::<ProjectileData>() {
                by_type.set(unit.unit_type, projectile.kind().aim());
            }
        }
        aims.0 = by_type.build();
        Ok(())
    }
}
