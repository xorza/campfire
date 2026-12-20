use std::any::TypeId;

use crate::scripts::given_names::GivenNames;
use crate::scripts::member_decl::MemberDecl;
use crate::scripts::status::Status;

/// A name of the script API: its spec, as every binding of it gives it, whether a script may
/// write it, as `m.stacks`, whether it runs, what its forms give, none for a planned name and a
/// setter alone, and the names of the types each of its spec's forms takes at each place of its
/// arguments, in the order bound, as the closures' signatures of the bindings that serve it say:
/// none for a name no binding runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiMember {
    pub decl: MemberDecl,
    pub writable: bool,
    pub status: Status,
    pub output: Option<FormOutput>,
    pub types: Vec<FormTypes>,
}

/// The names of the types a form takes at each place of its arguments.
pub type FormTypes = Vec<Vec<&'static str>>;

/// What a form gives, as its closure's signature says: the type of the value, and the kind of
/// name it is, none for a value that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormOutput {
    pub ty: TypeId,
    pub names: Option<GivenNames>,
}

impl ApiMember {
    /// The argument `name` at `at` of the spec's form `form`, with the types the bindings that
    /// serve that form take there, as the reference shows it: `to: Vec3 or Unit`.
    pub(super) fn typed_arg(&self, form: usize, at: usize, name: &str) -> String {
        match self.types.get(form).and_then(|form| form.get(at)) {
            Some(types) if !types.is_empty() => format!("{name}: {}", types.join(" or ")),
            _ => name.to_owned(),
        }
    }

    /// The types of a binding of `decl` whose closure takes `bound`, by place, as the first of
    /// the spec's forms of as many arguments holds them, the others none.
    pub(super) fn bound_types(decl: &MemberDecl, bound: &[&'static str]) -> Vec<FormTypes> {
        let mut types = vec![FormTypes::new(); decl.forms.len()];
        let served = decl.forms.iter().position(|form| form.len() == bound.len());
        if let Some(served) = served {
            types[served] = bound.iter().map(|&ty| vec![ty]).collect();
        }
        types
    }

    /// Takes in `bound`, the types of another binding of the same name, as `bound_types` gives
    /// them: a binding of as many arguments as one form serves it, its types joined to those
    /// held at each place, and one of as many as several serves the first of them no binding
    /// served yet, so the forms of one count bind in their order.
    pub(super) fn take_types(&mut self, bound: &[FormTypes]) {
        let Some(at) = bound.iter().position(|form| !form.is_empty()) else {
            return;
        };
        let forms = self.decl.forms;
        if self.types.is_empty() {
            self.types = vec![FormTypes::new(); forms.len()];
        }
        let count = forms[at].len();
        let mut alike = (0..forms.len()).filter(|&form| forms[form].len() == count);
        let served = if forms.iter().filter(|form| form.len() == count).count() == 1 {
            at
        } else {
            alike
                .find(|&form| self.types[form].is_empty())
                .unwrap_or_else(|| {
                    panic!(
                        "the forms of {}.{} of {count} arguments take one binding each",
                        self.decl.holder.name(),
                        self.decl.name
                    )
                })
        };
        let held = &mut self.types[served];
        if held.len() < bound[at].len() {
            held.resize_with(bound[at].len(), Vec::new);
        }
        for (held, types) in held.iter_mut().zip(&bound[at]) {
            for &ty in types {
                if !held.contains(&ty) {
                    held.push(ty);
                }
            }
        }
    }

    /// Its arguments that name something or take an engine enum, as the reference lists them
    /// after its forms: `, `id` a modifier`, each by its name in each form whose bindings take
    /// text there, else in the first form that has its place, once.
    pub(super) fn name_args_text(&self) -> String {
        let mut said: Vec<String> = Vec::new();
        let mut say = |text: String| {
            if !said.contains(&text) {
                said.push(text);
            }
        };
        for (at, kind) in self.decl.args.names.iter().enumerate() {
            if let Some(kind) = kind {
                for arg in self.text_args(at) {
                    say(format!(", `{arg}` {} {kind}", kind.article()));
                }
            }
        }
        for (at, engine_enum) in self.decl.args.enums.iter().enumerate() {
            if let Some(engine_enum) = engine_enum {
                for arg in self.text_args(at) {
                    say(format!(", `{arg}` a `{engine_enum}`"));
                }
            }
        }
        said.concat()
    }

    /// The names of the argument at `at` of the forms whose bindings take text there, each once,
    /// as its spec's forms order them; that of the first form that has the place when none does.
    fn text_args(&self, at: usize) -> Vec<&'static str> {
        let forms = self.decl.forms;
        let takes_text = |form: usize| {
            let types = self.types.get(form).and_then(|form| form.get(at));
            types.is_some_and(|types| types.contains(&"text"))
        };
        let mut args: Vec<&'static str> = Vec::new();
        for (form, names) in forms.iter().enumerate() {
            if names.len() > at && takes_text(form) && !args.contains(&names[at]) {
                args.push(names[at]);
            }
        }
        if args.is_empty() {
            let form = forms.iter().find(|form| at < form.len());
            args.push(form.expect("a form has each argument that names something")[at]);
        }
        args
    }
}
