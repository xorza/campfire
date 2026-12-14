use campfire_common::DeclaredName;

use crate::zero_hour::format::ini::creation_list_ini::{Creation, CreationNugget, Disposition};
use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::object_ini::ini_leaflet_drop::IniLeafletDrop;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::laid_field::LaidField;
use crate::zero_hour::stages::production_import::disable_landing::DisableArea;
use crate::zero_hour::stages::production_import::power_strike::{StrikeDrop, StrikeGas};
use crate::zero_hour::types::import_names::PlannedType;

/// What a strike's bomb does as it dies beside its death weapons, as its conversion plans it: the
/// death action of its bomb by its id, which does it, and what that is.
#[derive(Debug)]
pub(super) struct BombEnd<'r> {
    pub(super) death: DeclaredName,
    pub(super) does: EndDoes<'r>,
}

/// What a bomb's death action does: delivers a gas of its falling projectile type, lays a field
/// of its mine's type, or lands an area of its type that disables, its section written on it.
#[derive(Debug)]
pub(super) enum EndDoes<'r> {
    Gas {
        action: StrikeGas,
        falls: PlannedType<'r>,
    },
    Field {
        laid: LaidField,
        mine: PlannedType<'r>,
    },
    Disable {
        area: DisableArea,
        unit: PlannedType<'r>,
    },
}

impl<'r> BombEnd<'r> {
    /// What `bomb`, of `rules`, does as it dies, none of no `CreateObjectDie`, no
    /// `GenerateMinefieldBehavior` and no `LeafletDropBehavior`: what one of them does, as
    /// `BombEnd::created`, `BombEnd::field` and `BombEnd::leaflets` convert them; `losses` takes
    /// what it loses. `Bomb` for a bomb of more than one, or of one they do not convert.
    pub(super) fn of(
        bomb: &IniObject,
        rules: &'r ZeroHourRules,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Option<Self>, PowerDropCause> {
        let creates = !bomb.create_dies().is_empty();
        let lays = bomb.minefield_makers().next().is_some();
        let leaflets = bomb.leaflet_drop();
        match (creates, lays, leaflets) {
            (false, false, None) => Ok(None),
            (true, false, None) => Self::created(bomb, rules, losses).map(Some),
            (false, true, None) => Self::field(bomb, rules, losses).map(Some),
            (false, false, Some(leaflets)) => {
                Self::leaflets(bomb, leaflets, rules, losses).map(Some)
            }
            _ => Err(PowerDropCause::Bomb),
        }
    }

    /// What `bomb`, of `rules`, makes as it dies, of one `CreateObjectDie`, of every death, level
    /// and status, whose list makes one object where the bomb dies and at rest, its death
    /// action's id `death_<list>`: of an `EMPUpdate`, made on the ground under it, its area, as
    /// `DisableArea::emp` converts it, which lands there (09-zero-hour.md, A leaflet's and a
    /// pulse's ends disable); else, made `LIKE_EXISTING`, a
    /// gas that falls by itself and fires a weapon as it dies, as `OCL_DaisyCutterExplode` makes
    /// the Daisy Cutter's gas (09-zero-hour.md, A bomb's gas is its death's delivery); `losses`
    /// takes the debris the list throws, and the gas's height that counts structures. `Bomb` for a
    /// bomb that makes other than that as it dies.
    fn created(
        bomb: &IniObject,
        rules: &'r ZeroHourRules,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Self, PowerDropCause> {
        let [die] = bomb.create_dies() else {
            return Err(PowerDropCause::Bomb);
        };
        let list = die.list.as_deref().ok_or(PowerDropCause::Bomb)?;
        if die.deaths != DeathTypes::ALL || die.filtered {
            return Err(PowerDropCause::Bomb);
        }
        let nuggets = rules.creation_lists.lists().get(list);
        let nuggets = nuggets.ok_or(PowerDropCause::Bomb)?;
        let mut made = None;
        for nugget in nuggets {
            match nugget {
                CreationNugget::Objects(creation) if made.is_none() => made = Some(creation),
                CreationNugget::Debris(_) => losses.push(PowerDropCause::Debris),
                CreationNugget::Objects(_)
                | CreationNugget::Deliver(_)
                | CreationNugget::Attack(_)
                | CreationNugget::FireWeapon(_)
                | CreationNugget::Other(_) => return Err(PowerDropCause::Bomb),
            }
        }
        let one = made.filter(|made| made.offset == [0.0; 3] && made.count == 1 && !made.inside);
        let Some(Creation {
            names, disposition, ..
        }) = one
        else {
            return Err(PowerDropCause::Bomb);
        };
        let [object] = names.as_slice() else {
            return Err(PowerDropCause::Bomb);
        };
        let object = rules.objects.named(object).ok_or(PowerDropCause::Bomb)?;
        let death = ImportName::latin(list).id("death");
        let death = death.map_err(|_| PowerDropCause::LongName)?;
        if let Some(emp) = object.emp() {
            let on_ground = Disposition {
                on_ground_aligned: true,
                ..Disposition::default()
            };
            if *disposition != on_ground {
                return Err(PowerDropCause::Bomb);
            }
            let unit = PlannedType::of(object, rules).map_err(|_| PowerDropCause::Bomb)?;
            let area = DisableArea::emp(&rules.names, emp, unit.name().declared().clone())?;
            losses.push(PowerDropCause::DisableReach);
            let does = EndDoes::Disable { area, unit };
            return Ok(Self { death, does });
        }
        let like_existing = Disposition {
            like_existing: true,
            ..Disposition::default()
        };
        if *disposition != like_existing {
            return Err(PowerDropCause::Bomb);
        }
        if object.fired_at_death().next().is_none() || !object.create_dies().is_empty() {
            return Err(PowerDropCause::Bomb);
        }
        let fall = StrikeDrop::fall(object, rules.game_data.gravity)?;
        let falls = PlannedType::projectile(object, fall, rules);
        let falls = falls.map_err(|_| PowerDropCause::Bomb)?;
        if object.height_die().is_some_and(|die| die.counts_structures) {
            losses.push(PowerDropCause::StructureHeight);
        }
        let action = StrikeGas {
            gas: falls.name().declared().clone(),
        };
        let does = EndDoes::Gas { action, falls };
        Ok(Self { death, does })
    }

    /// The field `bomb`, of `rules`, lays as it dies: of one `GenerateMinefieldBehavior`,
    /// `GenerateOnlyOnDeath`, of a smart border always circular, of a mine of a unit type and of no
    /// upgraded field, laid as `LaidField::of` lays it where the bomb died, its death action's id
    /// `death_<bomb>` (04-capabilities/actions.md, A minefield may ring a point); `losses` takes
    /// its mine's scoot. `Bomb` for a bomb that lays other than that.
    fn field(
        bomb: &IniObject,
        rules: &'r ZeroHourRules,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Self, PowerDropCause> {
        let mut fields = bomb.minefield_makers();
        let Some((_, field)) = fields.next() else {
            return Err(PowerDropCause::Bomb);
        };
        let shaped = field.on_death && field.smart_border && field.circular && !field.upgradable;
        if fields.next().is_some() || !shaped {
            return Err(PowerDropCause::Bomb);
        }
        let mine = field
            .mine
            .as_deref()
            .and_then(|mine| rules.objects.named(mine));
        let mine = mine.ok_or(PowerDropCause::Bomb)?;
        let planned = PlannedType::of(mine, rules).map_err(|_| PowerDropCause::Bomb)?;
        let unit_type = planned.name().declared().clone();
        let laid = LaidField::of(rules, field, (mine, unit_type)).ok_or(PowerDropCause::Bomb)?;
        if mine.minefield().is_some_and(|mine| mine.scoot_ms > 0.0) {
            losses.push(PowerDropCause::MineScoot);
        }
        Ok(Self {
            death: Self::death_of(bomb)?,
            does: EndDoes::Field {
                laid,
                mine: planned,
            },
        })
    }

    /// The leaflets `bomb`, of `rules`, drops as it dies, of its `leaflets`: an area of the object
    /// the import makes of them, as `DisableArea::leaflets` converts it, its death action's id
    /// `death_<bomb>` (09-zero-hour.md, A leaflet's and a pulse's ends disable); `losses` takes
    /// its reach. `Bomb` for an area of no object or of no unit type.
    fn leaflets(
        bomb: &IniObject,
        leaflets: IniLeafletDrop,
        rules: &'r ZeroHourRules,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Self, PowerDropCause> {
        let area = rules.objects.named(&IniLeafletDrop::area(&bomb.name));
        let area = area.ok_or(PowerDropCause::Bomb)?;
        let unit = PlannedType::of(area, rules).map_err(|_| PowerDropCause::Bomb)?;
        let area = DisableArea::leaflets(&rules.names, leaflets, unit.name().declared().clone())?;
        losses.push(PowerDropCause::DisableReach);
        Ok(Self {
            death: Self::death_of(bomb)?,
            does: EndDoes::Disable { area, unit },
        })
    }

    /// The id of the death action of `bomb`, `death_<bomb>`.
    fn death_of(bomb: &IniObject) -> Result<DeclaredName, PowerDropCause> {
        let death = ImportName::latin(&bomb.name).id("death");
        death.map_err(|_| PowerDropCause::LongName)
    }
}
