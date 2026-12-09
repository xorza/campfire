use std::ptr;

use rhai::{AST, ASTNode, Expr, FnCallExpr, ScriptFnMetadata, Stmt};

use crate::scripts::api_holder::ApiHolder;
use crate::scripts::error::CtxMisuse;
use crate::scripts::given_names::{GivenNames, NameShape};
use crate::scripts::member_kind::MemberKind;
use crate::scripts::script_api::ScriptApi;
use crate::scripts::script_facts::function_scopes::FunctionScope;

/// The variable every script API call goes through, by the script API's convention
/// (06-script-api.md, `ctx` stays visible).
pub(super) const CTX: &str = "ctx";

/// What breaks the convention in the use `ctx` of the variable, under `parent`: `None` for
/// `ctx.<name>`, the first argument of a function call of no namespace that is not the script's
/// own, which calls `ctx`, or a whole argument of the script's own function, called as a
/// function or a method, that keeps its name.
pub(super) fn ctx_use(ast: &AST, ctx: &Expr, parent: Option<&ASTNode<'_>>) -> Option<CtxMisuse> {
    let (call, method) = match parent {
        Some(ASTNode::Expr(Expr::Dot(dot, ..))) if ptr::eq(&raw const dot.lhs, ctx) => return None,
        Some(ASTNode::Expr(Expr::FnCall(call, _)) | ASTNode::Stmt(Stmt::FnCall(call, _))) => {
            (call, false)
        }
        Some(ASTNode::Expr(Expr::MethodCall(call, _))) => (call, true),
        _ => return Some(CtxMisuse::Stray),
    };
    let Some(at) = call.args.iter().position(|arg| ptr::eq(arg, ctx)) else {
        return Some(CtxMisuse::Stray);
    };
    if call.is_operator_call() || !call.namespace.is_empty() {
        return Some(CtxMisuse::Stray);
    }
    match own_function(ast, call) {
        Some(function) if function.params[at] != CTX => Some(CtxMisuse::Renamed {
            function: function.name.to_owned(),
        }),
        Some(_) => None,
        None if at == 0 && !method => None,
        None => Some(CtxMisuse::Stray),
    }
}

/// The script's own function that `call` calls, by its name and its number of arguments, the
/// receiver of a method call aside, as Rhai resolves a script's function before the engine's.
pub(super) fn own_function<'a>(ast: &'a AST, call: &FnCallExpr) -> Option<ScriptFnMetadata<'a>> {
    ast.iter_functions()
        .find(|function| function.name == call.name && function.params.len() == call.args.len())
}

/// The name of a variable.
pub(super) fn variable(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Variable(variable, ..) => Some(&variable.1),
        _ => None,
    }
}

/// The name of data a chain of links after a member that leads to data starts with: `a` of
/// `.a`, `.a.b` or `.a[0]`, and of `["a"]`, a string literal index.
pub(super) fn data_name(expr: &Expr) -> Option<String> {
    let first = match expr {
        Expr::Dot(next, ..) | Expr::Index(next, ..) => &next.lhs,
        next => next,
    };
    property(first).map(str::to_owned).or_else(|| string(first))
}

/// The name of a property access.
pub(super) fn property(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Property(property, _) => Some(&property.2),
        _ => None,
    }
}

/// A link of a chain after its head: a property or a method call, and whether the value it gives
/// is indexed.
#[derive(Debug, Clone, Copy)]
pub(super) struct ChainLink<'a> {
    pub(super) expr: &'a Expr,
    pub(super) indexed: bool,
}

/// The links of the chain after its head, from `link`, into `out`; `false` for a chain of a link
/// that is neither a property nor a method call.
pub(super) fn chain_links<'a>(mut link: &'a Expr, out: &mut Vec<ChainLink<'a>>) -> bool {
    loop {
        match link {
            Expr::Property(..) | Expr::MethodCall(..) => {
                out.push(ChainLink {
                    expr: link,
                    indexed: false,
                });
                return true;
            }
            Expr::Dot(next, ..) => {
                out.push(ChainLink {
                    expr: &next.lhs,
                    indexed: false,
                });
                link = &next.rhs;
            }
            Expr::Index(next, ..) => {
                out.push(ChainLink {
                    expr: &next.lhs,
                    indexed: true,
                });
                match &next.rhs {
                    Expr::Dot(element, ..) => link = &element.rhs,
                    _ => return true,
                }
            }
            _ => return false,
        }
    }
}

/// Where the facts' walk stands: the script, the API, the scope of the function it walks, and
/// the path to the node.
#[derive(Debug, Clone, Copy)]
pub(super) struct FactsWalk<'a> {
    pub(super) ast: &'a AST,
    pub(super) api: &'a ScriptApi,
    pub(super) scope: &'a FunctionScope,
    pub(super) path: &'a [ASTNode<'a>],
}

impl FactsWalk<'_> {
    /// The names `expr` reads, as the API gives them: a variable bound to names, an item of a
    /// list of names, the last link of a chain, none after a member that leads to data, or a call
    /// as a function, of `ctx` when it gives `ctx` first.
    pub(super) fn returned(&self, expr: &Expr) -> Option<ReturnedNames> {
        match expr {
            Expr::Variable(variable, ..) if variable.2.is_empty() => {
                let name = variable.1.as_str();
                let names = self.bound(name)?;
                Some(ReturnedNames {
                    member: name.to_owned(),
                    names,
                })
            }
            Expr::Index(index, ..) => {
                let list = self.returned(&index.lhs)?;
                (list.names.shape == NameShape::List).then(|| ReturnedNames {
                    names: list.names.item(),
                    ..list
                })
            }
            Expr::Dot(dot, ..) => {
                let mut links = Vec::new();
                if !chain_links(&dot.rhs, &mut links) {
                    return None;
                }
                self.chain(&dot.lhs, &links)
            }
            Expr::FnCall(call, _)
                if call.namespace.is_empty()
                    && !call.is_operator_call()
                    && own_function(self.ast, call).is_none() =>
            {
                let on_ctx = call.args.first().and_then(variable) == Some(CTX);
                let name = call.name.as_str();
                let names = if on_ctx {
                    self.api.member(ApiHolder::CTX, name)?.output?.names?
                } else {
                    self.api.returned(name, MemberKind::Method)?
                };
                Some(ReturnedNames {
                    member: name.to_owned(),
                    names,
                })
            }
            _ => None,
        }
    }

    /// The names the last of `links`, after `head`, reads: none after a member that leads to
    /// data, and an item of a list of names where the link is indexed.
    pub(super) fn chain(&self, head: &Expr, links: &[ChainLink<'_>]) -> Option<ReturnedNames> {
        let (last, before) = links.split_last()?;
        let data = before
            .iter()
            .any(|link| property(link.expr).is_some_and(|name| self.api.leads_to_data(name)));
        if data {
            return None;
        }
        let (name, kind) = match last.expr {
            Expr::Property(property, _) => (property.2.as_str(), MemberKind::Field),
            Expr::MethodCall(call, _) => (call.name.as_str(), MemberKind::Method),
            _ => return None,
        };
        let names = if before.is_empty() && variable(head) == Some(CTX) {
            self.api.member(ApiHolder::CTX, name)?.output?.names?
        } else {
            self.api.returned(name, kind)?
        };
        let names = if last.indexed {
            (names.shape == NameShape::List).then(|| names.item())?
        } else {
            names
        };
        Some(ReturnedNames {
            member: name.to_owned(),
            names,
        })
    }

    /// The names the variable `name` holds where the walk stands: the item of the list of names
    /// the nearest loop over it binds `name` to, or the names a hook passes in the parameter
    /// `name`; none for `ctx`, a loop's counter, a name its function binds by `let`, `const` or an
    /// assignment, which the check cannot follow, and any other.
    fn bound(&self, name: &str) -> Option<GivenNames> {
        if name == CTX || self.scope.shadowed.contains(name) {
            return None;
        }
        for (at, node) in self.path.iter().enumerate().rev() {
            let ASTNode::Stmt(Stmt::For(each, _)) = node else {
                continue;
            };
            let (item, counter, flow) = &**each;
            if counter.as_ref().is_some_and(|counter| counter.name == name) {
                return None;
            }
            if item.name == name {
                let around = Self {
                    path: &self.path[..at],
                    ..*self
                };
                let list = around.returned(&flow.expr)?;
                return (list.names.shape == NameShape::List).then(|| list.names.item());
            }
        }
        self.scope
            .params
            .iter()
            .find(|(param, _)| param == name)
            .map(|&(_, names)| names)
    }
}

/// A member, or a variable, that holds names.
#[derive(Debug)]
pub(super) struct ReturnedNames {
    pub(super) member: String,
    pub(super) names: GivenNames,
}

/// The string literals of a list written in place, as the parse gives it, or folded into a
/// constant.
pub(super) fn strings(expr: &Expr) -> Vec<String> {
    match expr {
        Expr::Array(items, _) => items.iter().filter_map(string).collect(),
        Expr::DynamicConstant(value, _) => value.clone().into_array().map_or_else(
            |_| Vec::new(),
            |items| {
                items
                    .into_iter()
                    .filter_map(|item| item.into_immutable_string().ok())
                    .map(|text| text.to_string())
                    .collect()
            },
        ),
        _ => Vec::new(),
    }
}

pub(super) fn string(expr: &Expr) -> Option<String> {
    match expr {
        Expr::StringConstant(text, _) => Some(text.to_string()),
        _ => None,
    }
}
