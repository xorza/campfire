use campfire_script::{
    Audience, Hook, HookSet, ListPlace, ListedScript, ModeScripts, ScriptId, ScriptRole,
    StateSchema, StateValue,
};
use campfire_units::ScriptBook;
use campfire_values::NameTable;

use crate::mode_data::{InputType, ModeData};

/// The one run of each of the schema's tables.
const RUN: usize = 0;

/// The mode's scripts and what its data declares: the hooks each script defines, the state
/// fields, the players' state fields and the input types. Package data, not state.
#[derive(Debug)]
pub(crate) struct ModeSchema {
    /// In its list's order, each with the hooks of the mode's role it defines.
    pub(crate) scripts: Box<[ListedScript]>,
    /// The place of the mode's own script, which holds the state and the choices.
    pub(crate) mode: ListPlace,
    /// Which of the mode's hooks the engine calls one of its scripts defines.
    pub(crate) hooks: HookSet,
    /// The state's fields, each of class `none` or `all`.
    pub(crate) state: StateSchema,
    /// The fields of each player's state.
    pub(crate) players: StateSchema,
    inputs: NameTable<InputType>,
}

impl ModeSchema {
    /// The schema of `data`, whose scripts are `scripts`, each defining the hooks `book` gives.
    pub(crate) fn new(scripts: &ModeScripts, book: &ScriptBook, data: &ModeData) -> Self {
        let mode = scripts.mode_place();
        let scripts: Box<[ListedScript]> = scripts
            .iter()
            .map(|script| ListedScript {
                script,
                hooks: book.defines(Some(script), ScriptRole::Mode),
            })
            .collect();
        let hooks = scripts.iter().flat_map(|listed| &listed.hooks).collect();
        let mut schema = Self {
            scripts,
            mode,
            hooks,
            state: StateSchema::new(
                data.state
                    .iter()
                    .map(|(name, field)| (name.as_str(), field.audience, &field.decl)),
            ),
            players: StateSchema::new(
                data.player_state
                    .iter()
                    .map(|(name, field)| (name.as_str(), field.audience, &field.decl)),
            ),
            inputs: NameTable::default(),
        };
        let inputs = data.inputs.iter();
        schema
            .inputs
            .push(inputs.map(|(name, &kind)| (name.as_str(), kind)));
        schema
    }

    /// Makes `into` every state field, in the order of their names, from the fields of class
    /// `none`, `none`, and of class `all`, `all`, each copied in place.
    pub(crate) fn merge_state(
        &self,
        none: &[StateValue],
        all: &[StateValue],
        into: &mut Vec<StateValue>,
    ) {
        let fields = self.state.places().iter().map(|place| {
            if place.audience == Audience::All {
                &all[place.at]
            } else {
                &none[place.at]
            }
        });
        refresh(into, fields);
    }

    /// Makes `none` and `all` the fields of each class of `state`, every field in the order of
    /// their names, as `merge_state` merges them, each copied in place.
    pub(crate) fn split_state(
        &self,
        state: &[StateValue],
        none: &mut Vec<StateValue>,
        all: &mut Vec<StateValue>,
    ) {
        let of_class = |shared: bool| {
            let fields = state.iter().zip(self.state.places());
            fields
                .filter(move |(_, place)| (place.audience == Audience::All) == shared)
                .map(|(value, _)| value)
        };
        refresh(none, of_class(false));
        refresh(all, of_class(true));
    }

    /// The one script that defines `hook`, a pure hook, and its place: the load refuses a mode
    /// whose list holds two (03-game-scripting.md, A pure hook in one script).
    pub(crate) fn pure_script(&self, hook: Hook) -> Option<(ListPlace, ScriptId)> {
        let (at, listed) = self
            .scripts
            .iter()
            .enumerate()
            .find(|(_, listed)| listed.hooks.contains(hook))?;
        let place = ListPlace::new(at).expect("a mode's list is within its limit");
        Some((place, listed.script))
    }

    /// The input type `name`.
    pub(crate) fn input_type_named(&self, name: &str) -> Option<InputType> {
        let at = self.inputs.named(RUN, name)?;
        Some(self.inputs.values(RUN)[at])
    }
}

/// Makes `kept` the values `from` gives, in order: each is copied into the value `kept` holds at
/// its place by `StateValue::clone_from`, which keeps a text's and a list's buffer, so the copy
/// a script batch works on allocates nothing for a state whose texts and lists keep their sizes.
pub(crate) fn refresh<'a>(
    kept: &mut Vec<StateValue>,
    from: impl IntoIterator<Item = &'a StateValue>,
) {
    let mut count = 0;
    for value in from {
        match kept.get_mut(count) {
            Some(held) => held.clone_from(value),
            None => kept.push(value.clone()),
        }
        count += 1;
    }
    kept.truncate(count);
}

#[cfg(test)]
mod tests {
    use campfire_script::StateValue;

    use crate::mode_schema;

    #[test]
    fn a_refresh_copies_each_value_in_place_and_follows_the_length() {
        let text = |text: &str| StateValue::Text(text.to_owned());
        let buffer = |values: &[StateValue]| match &values[0] {
            StateValue::Text(text) => text.as_ptr(),
            other => panic!("{other:?} is no text"),
        };
        // A text of the same size from another allocation is copied into the kept buffer.
        let mut kept = vec![text("abc"), StateValue::Int(1)];
        let held = buffer(&kept);
        let from = [text("xyz"), StateValue::Int(1)];
        assert_ne!(buffer(&from), held);
        mode_schema::refresh(&mut kept, &from);
        assert_eq!(kept, from);
        assert_eq!(buffer(&kept), held);
        // More values grow it, fewer cut it, and none empty it, its first text still in place.
        let three = [text("uvw"), StateValue::Int(2), StateValue::Bool(true)];
        mode_schema::refresh(&mut kept, &three);
        assert_eq!(kept, three);
        assert_eq!(buffer(&kept), held);
        mode_schema::refresh(&mut kept, &three[..1]);
        assert_eq!(kept, three[..1]);
        assert_eq!(buffer(&kept), held);
        mode_schema::refresh(&mut kept, &[]);
        assert_eq!(kept, []);
        // A value of another type takes the place of the kept one.
        let mut kept = vec![StateValue::Int(7)];
        mode_schema::refresh(&mut kept, &[text("abc")]);
        assert_eq!(kept, [text("abc")]);
    }
}
