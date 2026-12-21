use campfire_codec::{TomlTable, TomlValue};
use campfire_common::EnumAll;
use campfire_script::{Ctx, Hook, HookAnswer, HookDecl, ScriptRole, ScriptValue, Unit};

/// The hook an action's effect list runs before: its resolve's, its delivery's hit or end, or a
/// tick of its channel, in the order an action's table reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub enum ListHook {
    OnResolve,
    OnHit,
    OnEnd,
    OnChannelTick,
}

/// `on_resolve(ctx, caster, target)`: an action resolves, from its caster at the unit, the point or
/// nothing it aims at.
#[derive(Debug)]
pub struct OnResolve;

/// `on_hit(ctx, caster, target, hit)`: an action's delivery reaches a unit, from its caster, who
/// may be gone.
#[derive(Debug)]
pub struct OnHit;

/// `on_end(ctx, caster, hit)`: an action's delivery ends, from its caster, who may be gone.
#[derive(Debug)]
pub struct OnEnd;

/// `on_channel_tick(ctx, caster, target)`: a channel's tick, at the target it aims at.
#[derive(Debug)]
pub struct OnChannelTick;

impl HookDecl for OnResolve {
    const NAME: &'static str = "on_resolve";
    const ANSWERS: HookAnswer = HookAnswer::Event;
    const ROLE: ScriptRole = ScriptRole::Action;
    const PARAMS: &'static [&'static str] = &["ctx", "caster", "target"];
    type Args = (Ctx, Unit, ScriptValue);
}

impl HookDecl for OnHit {
    const NAME: &'static str = "on_hit";
    const ANSWERS: HookAnswer = HookAnswer::Event;
    const ROLE: ScriptRole = ScriptRole::Action;
    const PARAMS: &'static [&'static str] = &["ctx", "caster", "target", "hit"];
    type Args = (Ctx, ScriptValue, ScriptValue, ScriptValue);
}

impl HookDecl for OnEnd {
    const NAME: &'static str = "on_end";
    const ANSWERS: HookAnswer = HookAnswer::Event;
    const ROLE: ScriptRole = ScriptRole::Action;
    const PARAMS: &'static [&'static str] = &["ctx", "caster", "hit"];
    type Args = (Ctx, ScriptValue, ScriptValue);
}

impl HookDecl for OnChannelTick {
    const NAME: &'static str = "on_channel_tick";
    const ANSWERS: HookAnswer = HookAnswer::Event;
    const ROLE: ScriptRole = ScriptRole::Action;
    const PARAMS: &'static [&'static str] = &["ctx", "caster", "target"];
    type Args = (Ctx, Unit, ScriptValue);
}

impl ListHook {
    /// Its place among an action's lists.
    pub const fn index(self) -> usize {
        match self {
            Self::OnResolve => 0,
            Self::OnHit => 1,
            Self::OnEnd => 2,
            Self::OnChannelTick => 3,
        }
    }

    /// The scripts' hook it runs before.
    pub const fn hook(self) -> Hook {
        match self {
            Self::OnResolve => Hook::of::<OnResolve>(),
            Self::OnHit => Hook::of::<OnHit>(),
            Self::OnEnd => Hook::of::<OnEnd>(),
            Self::OnChannelTick => Hook::of::<OnChannelTick>(),
        }
    }

    /// Its list's key in data, its hook's name.
    pub const fn name(self) -> &'static str {
        self.hook().name
    }

    /// Puts `effects` into an action's or an effect's `table` as its list, which the table holds
    /// none of yet.
    pub fn insert(self, table: &mut TomlTable, effects: TomlValue) {
        let key = self.name();
        debug_assert!(!table.holds(key), "a table holds its `{key}` list once");
        table.insert(key.to_owned(), effects);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hooks_are_an_action_s_lists_in_their_order_and_put_each_list_by_its_key() {
        assert_eq!(ListHook::ALL.map(ListHook::index), [0, 1, 2, 3]);
        assert_eq!(
            ListHook::ALL.map(ListHook::name),
            ["on_resolve", "on_hit", "on_end", "on_channel_tick"]
        );
        let mut table = TomlTable::default();
        ListHook::OnChannelTick.insert(&mut table, TomlValue::of(&[1]));
        ListHook::OnHit.insert(&mut table, TomlValue::of(&[2]));
        assert_eq!(
            table.take_value("on_channel_tick"),
            Some(TomlValue::of(&[1]))
        );
        assert_eq!(table.take_value("on_hit"), Some(TomlValue::of(&[2])));
        assert_eq!(table, TomlTable::default());
    }
}
