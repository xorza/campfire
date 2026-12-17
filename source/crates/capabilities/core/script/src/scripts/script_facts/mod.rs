use campfire_values::NameKind;
use campfire_values::{EngineEnum, ModifierId, Named};
use derive_more::Display;
use rhai::{AST, ASTNode, Dynamic, Expr, FnCallExpr, Stmt};

use crate::script_host::ScriptHost;
use crate::script_host::error::CompileError;
use crate::scripts::api_holder::ApiHolder;
use crate::scripts::applies::Applies;
use crate::scripts::error::CtxMisuse;
use crate::scripts::given_names::NameShape;
use crate::scripts::member_decl::MemberDecl;
use crate::scripts::member_kind::MemberKind;
use crate::scripts::script_api::ScriptApi;
use crate::scripts::script_facts::function_scopes::FunctionScopes;
use crate::scripts::script_facts::walk::{
    CTX, FactsWalk, ReturnedNames, chain_links, ctx_use, data_name, own_function, property, string,
    strings, variable,
};

mod function_scopes;
mod walk;

/// The function Rhai calls for `a in b`, `contains(b, a)`.
const CONTAINS: &str = "contains";

/// What the package load checks read from a script: its functions, the names it uses on `ctx`,
/// and the string literals it gives the arguments the registry marks as names. Each list holds
/// each function's together, the statements outside functions first, then the functions by where
/// their bodies start.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ScriptFacts {
    /// Sorted by name, then by parameter count.
    pub functions: Vec<ScriptFunction>,
    pub ctx_names: Vec<CtxUse>,
    /// Each `ctx.params.<name>` it reads.
    pub params: Vec<String>,
    /// Each name it reads after a handle's `.params`, a unit type's param or a map marker's.
    pub handle_params: Vec<String>,
    /// Each field it reads or writes after `.state`, of the mode, a modifier or a unit.
    pub state_fields: Vec<String>,
    /// Each literal it gives an argument the registry marks as a name.
    pub names: Vec<ScriptName>,
    /// Each string literal it compares with a name the API returns.
    pub compared: Vec<ComparedName>,
    /// Each member that returns a name whose value a `switch` reads, whose cases no check reads.
    pub switched: Vec<String>,
    /// Each string literal it gives an argument that takes an engine enum.
    pub enum_strings: Vec<EnumString>,
    /// Each `Module::name` it reads or calls.
    pub enum_paths: Vec<EnumPath>,
    /// Whether it holds statements outside its functions, which no call runs.
    pub top_level: bool,
    /// Each field or method it reads on a value other than `ctx`, a call of no namespace that is
    /// not its own and gives `ctx` no first argument among them, but the names after a member
    /// that leads to data; and the keys of its object-map literals.
    pub members: Vec<MemberUse>,
    pub map_keys: Vec<String>,
    /// The first use of `ctx` that breaks the convention, in that order, if any.
    pub ctx_misuse: Option<CtxMisuse>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptFunction {
    pub name: String,
    pub params: usize,
    /// Whether its first parameter is named `ctx`.
    pub ctx_first: bool,
}

/// A name used on `ctx`, as a value or as a call, and the count of arguments it gives a call,
/// `ctx` aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtxUse {
    pub name: String,
    pub kind: MemberKind,
    pub args: usize,
}

/// A literal a script gives an argument that names something of `kind`, and, for a modifier,
/// how the call applies it; none when it only names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptName {
    pub kind: NameKind,
    pub name: String,
    pub applies: Option<Applies>,
}

/// A string literal a script compares, by `==`, `!=` or `in`, with the name of `kind` that the
/// member `member` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComparedName {
    pub member: String,
    pub kind: NameKind,
    pub name: String,
}

/// A string literal a script gives `call`'s argument that takes a member of `engine_enum`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumString {
    pub call: String,
    pub engine_enum: EngineEnum,
}

/// A name a script reads in a module, `Relation::Hostile`, as a value, or calls,
/// `PathEnd::named(text)`.
#[derive(Debug, Display, Clone, PartialEq, Eq)]
#[display("{module}::{name}")]
pub struct EnumPath {
    pub module: String,
    pub name: String,
    pub kind: MemberKind,
}

/// A name read on a value, as a field or as a method, and the count of arguments it gives a
/// method, the receiver aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberUse {
    pub name: String,
    pub kind: MemberKind,
    pub args: usize,
}

/// What the first link of a chain names: a member of a value, a name of `ctx`, or data, as after
/// `ctx.params`; only a member is recorded as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChainHead {
    Member,
    Ctx,
    Data,
}

impl ScriptFacts {
    /// The facts of `source`, as `host` parses it; an error when it does not parse. `ctx` is the
    /// variable of that name, as every hook's first parameter is by convention and every helper
    /// passes it on; a use that breaks the convention is recorded, so the facts see every use of
    /// `ctx` in a script that keeps it.
    pub fn read(host: &ScriptHost, source: &str, api: &ScriptApi) -> Result<Self, CompileError> {
        Ok(Self::of(&host.parse(source)?, api))
    }

    /// The facts of `ast`: each scope's are read into a part of their own, and the parts go
    /// together in the order of the scopes, so no list follows the order Rhai's table of
    /// functions gives them in (06-script-api.md, A script's facts go scope by scope).
    fn of(ast: &AST, api: &ScriptApi) -> Self {
        let mut functions: Vec<ScriptFunction> = ast
            .iter_functions()
            .map(|function| ScriptFunction {
                name: function.name.to_owned(),
                params: function.params.len(),
                ctx_first: function.params.first() == Some(&CTX),
            })
            .collect();
        functions.sort_unstable_by(|a, b| (&a.name, a.params).cmp(&(&b.name, b.params)));
        let mut scopes = FunctionScopes::of(ast, api);
        ast.walk(&mut |path: &[ASTNode<'_>]| {
            if let Some(name) = rebound(path.last()) {
                let place = scopes.place(path);
                scopes.at_mut(place).shadowed.insert(name.to_owned());
            }
            true
        });
        let mut parts: Vec<Self> = (0..scopes.count()).map(|_| Self::default()).collect();
        ast.walk(&mut |path: &[ASTNode<'_>]| {
            let place = scopes.place(path);
            parts[place].read_node(&FactsWalk {
                ast,
                api,
                scope: scopes.at(place),
                path,
            });
            true
        });
        let mut facts = Self {
            functions,
            top_level: !ast.statements().is_empty(),
            ..Self::default()
        };
        for part in parts {
            facts.append(part);
        }
        facts
    }

    /// Adds the facts of `part` after its own. A new list of the facts fails to compile here
    /// until it is appended.
    fn append(&mut self, part: Self) {
        let Self {
            functions,
            ctx_names,
            params,
            handle_params,
            state_fields,
            names,
            compared,
            switched,
            enum_strings,
            enum_paths,
            top_level,
            members,
            map_keys,
            ctx_misuse,
        } = part;
        self.functions.extend(functions);
        self.ctx_names.extend(ctx_names);
        self.params.extend(params);
        self.handle_params.extend(handle_params);
        self.state_fields.extend(state_fields);
        self.names.extend(names);
        self.compared.extend(compared);
        self.switched.extend(switched);
        self.enum_strings.extend(enum_strings);
        self.enum_paths.extend(enum_paths);
        self.top_level |= top_level;
        self.members.extend(members);
        self.map_keys.extend(map_keys);
        self.ctx_misuse = self.ctx_misuse.take().or(ctx_misuse);
    }

    /// What the node `walk` stands at uses.
    fn read_node(&mut self, walk: &FactsWalk<'_>) {
        let FactsWalk { ast, api, path, .. } = *walk;
        match path.last() {
            Some(ASTNode::Expr(Expr::Map(map, _))) => {
                let keys = map.0.iter().map(|(key, _)| key.name.to_string());
                self.map_keys.extend(keys);
            }
            Some(ASTNode::Expr(Expr::DynamicConstant(value, _))) => {
                Self::constant_keys(value, &mut self.map_keys);
            }
            Some(ASTNode::Expr(expr @ Expr::Dot(dot, ..))) => {
                let link = matches!(dot.lhs, Expr::Property(..) | Expr::MethodCall(..));
                let on_ctx = !link && variable(&dot.lhs) == Some(CTX);
                if !link {
                    if on_ctx {
                        self.read_ctx(&dot.rhs, api);
                    }
                    let head = if on_ctx {
                        ChainHead::Ctx
                    } else {
                        ChainHead::Member
                    };
                    self.read_chain(&dot.rhs, head, api);
                    self.read_contains(walk, expr);
                }
                if let Expr::MethodCall(call, _) = &dot.rhs
                    && !on_ctx
                {
                    self.read_args(api.method(&call.name), &call.args);
                }
            }
            Some(ASTNode::Expr(Expr::Variable(variable, ..))) if !variable.2.is_empty() => {
                self.enum_paths.push(EnumPath {
                    module: variable.2.to_string(),
                    name: variable.1.to_string(),
                    kind: MemberKind::Value,
                });
            }
            Some(ASTNode::Expr(Expr::FnCall(call, _)) | ASTNode::Stmt(Stmt::FnCall(call, _)))
                if !call.namespace.is_empty() =>
            {
                self.enum_paths.push(EnumPath {
                    module: call.namespace.to_string(),
                    name: call.name.to_string(),
                    kind: MemberKind::Call,
                });
            }
            Some(ASTNode::Expr(Expr::FnCall(call, _)) | ASTNode::Stmt(Stmt::FnCall(call, _)))
                if !call.is_operator_call() && own_function(ast, call).is_none() =>
            {
                self.read_comparison(walk, call);
                self.read_call(call, api);
            }
            Some(ASTNode::Expr(Expr::FnCall(call, _)) | ASTNode::Stmt(Stmt::FnCall(call, _)))
                if call.is_operator_call() =>
            {
                self.read_comparison(walk, call);
            }
            Some(ASTNode::Stmt(Stmt::Switch(switch, _))) => {
                if let Some(returned) = walk.returned(&switch.0) {
                    self.switched.push(returned.member);
                }
            }
            Some(ASTNode::Expr(expr)) if variable(expr) == Some(CTX) => {
                let parent = path.len().checked_sub(2).map(|at| &path[at]);
                if let Some(misuse) = ctx_use(ast, expr, parent) {
                    self.ctx_misuse.get_or_insert(misuse);
                }
            }
            Some(ASTNode::Stmt(Stmt::Var(var, ..))) if var.0.name == CTX => {
                self.ctx_misuse.get_or_insert(CtxMisuse::Bound);
            }
            Some(ASTNode::Stmt(Stmt::For(each, _)))
                if each.0.name == CTX || each.1.as_ref().is_some_and(|at| at.name == CTX) =>
            {
                self.ctx_misuse.get_or_insert(CtxMisuse::Bound);
            }
            _ => {}
        }
    }

    /// The keys of each map of `value`, a map or a list the parse folded into a constant, as a map
    /// of constants writes one, and of the maps within it, into `keys`.
    fn constant_keys(value: &Dynamic, keys: &mut Vec<String>) {
        if let Ok(map) = value.as_map_ref() {
            for (key, value) in map.iter() {
                keys.push(key.to_string());
                Self::constant_keys(value, keys);
            }
        } else if let Ok(list) = value.as_array_ref() {
            for value in list.iter() {
                Self::constant_keys(value, keys);
            }
        }
    }

    /// What `ctx.<rhs>` uses.
    fn read_ctx(&mut self, rhs: &Expr, api: &ScriptApi) {
        match rhs {
            Expr::MethodCall(call, _) => self.read_ctx_call(&call.name, &call.args, api),
            Expr::Dot(inner, ..) | Expr::Index(inner, ..) => {
                let Some(name) = property(&inner.lhs) else {
                    return;
                };
                self.value(name);
                let data = data_name(&inner.rhs);
                match name {
                    "params" => self.params.extend(data),
                    "state" => self.state_fields.extend(data),
                    _ => {}
                }
            }
            _ => self.value(property(rhs).unwrap_or_default()),
        }
    }

    /// What the unqualified call `call`, not the script's own, uses: with `ctx` first, it calls
    /// `ctx`, as `ctx.<name>(…)` does, Rhai's method call being the call with its receiver first;
    /// else it calls a method of its first argument, or a function of the engine's.
    fn read_call(&mut self, call: &FnCallExpr, api: &ScriptApi) {
        match call.args.split_first() {
            Some((first, args)) if variable(first) == Some(CTX) => {
                self.read_ctx_call(&call.name, args, api);
            }
            _ => {
                let args = call.args.get(1..).unwrap_or_default();
                self.members.push(MemberUse {
                    name: call.name.to_string(),
                    kind: MemberKind::Method,
                    args: args.len(),
                });
                self.read_args(api.method(&call.name), args);
            }
        }
    }

    /// What the call `name` of `ctx`, with `args`, uses.
    fn read_ctx_call(&mut self, name: &str, args: &[Expr], api: &ScriptApi) {
        self.ctx_names.push(CtxUse {
            name: name.to_owned(),
            kind: MemberKind::Call,
            args: args.len(),
        });
        let member = api.member(ApiHolder::CTX, name);
        let spec = member
            .map(|member| &member.decl)
            .filter(|spec| spec.kind == MemberKind::Call);
        self.read_args(spec, args);
    }

    /// The members a chain of links reads, from `link`, whose first `head` names.
    fn read_chain(&mut self, link: &Expr, head: ChainHead, api: &ScriptApi) {
        let member = head == ChainHead::Member;
        let read = |facts: &mut Self, link: &Expr| -> bool {
            let (name, kind, args) = match link {
                Expr::Property(property, _) => (property.2.as_str(), MemberKind::Field, 0),
                Expr::MethodCall(call, _) => {
                    (call.name.as_str(), MemberKind::Method, call.args.len())
                }
                _ => return false,
            };
            if member {
                facts.members.push(MemberUse {
                    name: name.to_owned(),
                    kind,
                    args,
                });
            }
            kind == MemberKind::Field && api.leads_to_data(name)
        };
        match link {
            Expr::Dot(next, ..) => {
                let rest = if read(self, &next.lhs) {
                    ChainHead::Data
                } else {
                    ChainHead::Member
                };
                if member {
                    match property(&next.lhs) {
                        Some("state") => self.state_fields.extend(data_name(&next.rhs)),
                        Some("params") => self.handle_params.extend(data_name(&next.rhs)),
                        _ => {}
                    }
                }
                self.read_chain(&next.rhs, rest, api);
            }
            Expr::Index(next, ..) => {
                read(self, &next.lhs);
                if member {
                    match property(&next.lhs) {
                        Some("state") => self.state_fields.extend(data_name(&next.rhs)),
                        Some("params") => self.handle_params.extend(data_name(&next.rhs)),
                        _ => {}
                    }
                }
                if let Expr::Dot(element, ..) = &next.rhs {
                    self.read_chain(&element.rhs, ChainHead::Member, api);
                }
            }
            link => drop(read(self, link)),
        }
    }

    /// The literals of `args`, the arguments past its receiver of a call of the member `spec`,
    /// that its arguments mark: a name, a modifier's with how the call applies it, and a string
    /// an engine enum's argument is given.
    fn read_args(&mut self, spec: Option<&MemberDecl>, args: &[Expr]) {
        let Some(spec) = spec else {
            return;
        };
        let kinds = spec.args;
        for (at, arg) in args.iter().enumerate().take(MemberDecl::ARGS) {
            let Some(literal) = string(arg) else {
                continue;
            };
            if let Some(engine_enum) = kinds.enums[at] {
                self.enum_strings.push(EnumString {
                    call: spec.name.to_owned(),
                    engine_enum,
                });
            }
            if let Some(kind) = kinds.names[at] {
                let applies = spec.applies.filter(|_| kind == ModifierId::NAMES);
                self.names.push(ScriptName {
                    kind,
                    name: literal,
                    applies,
                });
            }
        }
    }

    /// The literals the call `call` compares with a name the API returns, or a variable bound
    /// to one: `a == b` and `a != b` either way round, `a in [b, c]`, which Rhai calls as
    /// `contains` with the list first, and `b in list`, of a list of names. A list not written in
    /// place holds no literal the check reads.
    fn read_comparison(&mut self, walk: &FactsWalk<'_>, call: &FnCallExpr) {
        let [left, right] = &*call.args else {
            return;
        };
        let one = |expr| {
            walk.returned(expr)
                .filter(|returned| returned.names.shape == NameShape::One)
        };
        let (returned, literals) = match call.name.as_str() {
            "==" | "!=" => match (one(left), one(right)) {
                (Some(returned), _) => (returned, string(right).into_iter().collect()),
                (None, Some(returned)) => (returned, string(left).into_iter().collect()),
                (None, None) => return,
            },
            CONTAINS => match walk.returned(left) {
                Some(list) if list.names.shape == NameShape::List => {
                    (list, string(right).into_iter().collect())
                }
                _ => {
                    let Some(returned) = one(right) else {
                        return;
                    };
                    (returned, strings(left))
                }
            },
            _ => return,
        };
        self.compare(&returned, literals);
    }

    /// The literal `list.contains("b")` finds in a list of names, the chain `dot` ending in that
    /// call.
    fn read_contains(&mut self, walk: &FactsWalk<'_>, dot: &Expr) {
        let Expr::Dot(chain, ..) = dot else {
            return;
        };
        let mut links = Vec::new();
        if !chain_links(&chain.rhs, &mut links) {
            return;
        }
        let Some((last, before)) = links.split_last() else {
            return;
        };
        let Expr::MethodCall(call, _) = last.expr else {
            return;
        };
        let ([arg], false) = (&*call.args, last.indexed) else {
            return;
        };
        if call.name != CONTAINS {
            return;
        }
        let list = if before.is_empty() {
            walk.returned(&chain.lhs)
        } else {
            walk.chain(&chain.lhs, before)
        };
        if let Some(list) = list.filter(|list| list.names.shape == NameShape::List) {
            self.compare(&list, string(arg).into_iter().collect());
        }
    }

    /// Records `literals`, each compared with a name of `returned`.
    fn compare(&mut self, returned: &ReturnedNames, literals: Vec<String>) {
        self.compared
            .extend(literals.into_iter().map(|name| ComparedName {
                member: returned.member.clone(),
                kind: returned.names.kind,
                name,
            }));
    }

    /// The modifiers it applies by a literal name, each with how its call applies it.
    pub fn applied(&self) -> impl Iterator<Item = (&str, Applies)> {
        self.names
            .iter()
            .filter_map(|named| Some((named.name.as_str(), named.applies?)))
    }

    fn value(&mut self, name: &str) {
        if !name.is_empty() {
            self.ctx_names.push(CtxUse {
                name: name.to_owned(),
                kind: MemberKind::Value,
                args: 0,
            });
        }
    }
}

/// The variable the node binds by `let` or `const`, or writes by an assignment.
fn rebound<'a>(node: Option<&'a ASTNode<'_>>) -> Option<&'a str> {
    match node? {
        ASTNode::Stmt(Stmt::Var(var, ..)) => Some(var.0.name.as_str()),
        ASTNode::Stmt(Stmt::Assignment(assignment)) => variable(&assignment.1.lhs),
        _ => None,
    }
}
