use crate::scripts::given_names::GivenNames;
use crate::scripts::script_args::ScriptArgs;
use crate::scripts::script_role::ScriptRole;

/// A hook the engine calls in a script, a type of the module whose system calls it, which
/// records it: the script function's name, the role whose scripts define it, the names of its
/// parameters, `ctx` first, and the types of the arguments its call passes
/// (06-script-api.md, A hook is its caller's type).
pub trait HookDecl: 'static {
    const NAME: &'static str;
    const ROLE: ScriptRole;
    /// What the hook answers, which its name's prefix says.
    const ANSWERS: HookAnswer;
    const PARAMS: &'static [&'static str];
    type Args: ScriptArgs;
}

/// A hook as the registry, the load and the failures read it: its spec's name, role and
/// parameters' names. Its name tells it from every other the registry holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hook {
    pub name: &'static str,
    pub role: ScriptRole,
    pub answers: HookAnswer,
    pub param_names: &'static [&'static str],
    /// The names each argument its call passes is, by place, `ctx` first.
    pub param_kinds: &'static [Option<GivenNames>],
}

/// What a hook answers, which its name's prefix says (06-script-api.md, Hooks by name).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookAnswer {
    /// `on_<event>`: what happened, which the call answers by its effects.
    Event,
    /// `calc_<value>`: a pure hook, whose call returns a value and only reads.
    Value,
}

impl HookAnswer {
    /// The prefix of the names of the hooks that answer it.
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Event => "on_",
            Self::Value => "calc_",
        }
    }

    /// Whether `name` starts with its prefix, as a hook's that answers it does.
    const fn names(self, name: &str) -> bool {
        let (name, prefix) = (name.as_bytes(), self.prefix().as_bytes());
        if name.len() < prefix.len() {
            return false;
        }
        let mut at = 0;
        while at < prefix.len() {
            if name[at] != prefix[at] {
                return false;
            }
            at += 1;
        }
        true
    }
}

impl Hook {
    /// The prefixes that mark a script function as a hook: one with either that is no hook of
    /// the API is a misspelling, not a helper.
    pub const PREFIXES: [&'static str; 2] =
        [HookAnswer::Event.prefix(), HookAnswer::Value.prefix()];

    /// The hook `H` specifies, whose call passes one argument for each of its parameters, and
    /// whose name starts with the prefix of what it answers.
    pub const fn of<H: HookDecl>() -> Self {
        const {
            assert!(
                <H::Args as ScriptArgs>::LEN == H::PARAMS.len(),
                "a hook's call passes one argument for each parameter"
            );
            assert!(
                H::ANSWERS.names(H::NAME),
                "a hook's name starts with the prefix of what it answers"
            );
        }
        Self {
            name: H::NAME,
            role: H::ROLE,
            answers: H::ANSWERS,
            param_names: H::PARAMS,
            param_kinds: <H::Args as ScriptArgs>::NAMES,
        }
    }

    /// How many parameters the function takes, `ctx` first.
    pub const fn params(self) -> usize {
        self.param_names.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hook_answers_what_its_names_prefix_says() {
        // Each prefix whole names its answer, and the other's never does; a name as short as
        // the prefix less its last byte names none.
        let cases = [
            (HookAnswer::Event, "on_think", true),
            (HookAnswer::Event, "on_", true),
            (HookAnswer::Event, "on", false),
            (HookAnswer::Event, "calc_damage", false),
            (HookAnswer::Value, "calc_damage", true),
            (HookAnswer::Value, "calc", false),
            (HookAnswer::Value, "on_think", false),
            (HookAnswer::Value, "", false),
        ];
        for (answer, name, named) in cases {
            assert_eq!(answer.names(name), named, "{answer:?} {name}");
        }
        assert_eq!(Hook::PREFIXES, ["on_", "calc_"]);
    }
}
