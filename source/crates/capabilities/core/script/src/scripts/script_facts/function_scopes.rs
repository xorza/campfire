use std::collections::BTreeSet;

use rhai::{AST, ASTNode, Position};

use crate::scripts::given_names::GivenNames;
use crate::scripts::script_api::ScriptApi;

/// The scope of a function of the script, or of its statements outside them: the span of its
/// body, the names a hook passes in each parameter, and the names it binds by `let`, `const` or
/// an assignment.
#[derive(Debug, Default)]
pub(super) struct FunctionScope {
    /// The body's start and end; none for the statements outside every function.
    span: Option<(Position, Position)>,
    pub(super) params: Vec<(String, GivenNames)>,
    pub(super) shadowed: BTreeSet<String>,
}

impl FunctionScope {
    /// Whether its body holds a statement at `at`. A body with no end, as Rhai gives a function
    /// written as one expression, `|a| a + 1`, is its one statement, so it holds its start alone.
    fn holds(&self, at: Position) -> bool {
        self.span.is_some_and(|(start, end)| {
            if end.is_none() {
                at == start
            } else {
                start <= at && at <= end
            }
        })
    }
}

/// A script's scopes in source order, and the place of a statement among them, so nothing read
/// by scope depends on the order Rhai's table of functions gives them in.
#[derive(Debug)]
pub(super) struct FunctionScopes {
    /// The statements outside functions first, then each function by where its body starts.
    scopes: Vec<FunctionScope>,
}

impl FunctionScopes {
    /// The scopes of `ast`: a hook's parameters take the names the API says its call passes in
    /// each.
    pub(super) fn of(ast: &AST, api: &ScriptApi) -> Self {
        let mut scopes = vec![FunctionScope::default()];
        scopes.extend(ast.iter_fn_def().map(|function| {
            let kinds = api
                .hook_named(&function.name)
                .map_or(&[][..], |held| held.hook.param_kinds);
            let params = function
                .params
                .iter()
                .zip(kinds)
                .filter_map(|(param, names)| Some((param.to_string(), (*names)?)))
                .collect();
            FunctionScope {
                span: Some((function.body.start_position(), function.body.end_position())),
                params,
                shadowed: BTreeSet::new(),
            }
        }));
        scopes[1..].sort_unstable_by_key(|scope| scope.span.map(|(start, _)| start));
        Self { scopes }
    }

    pub(super) const fn count(&self) -> usize {
        self.scopes.len()
    }

    /// The place of the scope of the statement `path` starts with: the innermost body that holds
    /// it, the last by its start, as bodies nest or lie apart; 0, the statements outside every
    /// function, when none does.
    pub(super) fn place(&self, path: &[ASTNode<'_>]) -> usize {
        let Some(ASTNode::Stmt(first)) = path.first() else {
            return 0;
        };
        let at = first.position();
        if at.is_none() {
            return 0;
        }
        self.scopes
            .iter()
            .rposition(|scope| scope.holds(at))
            .unwrap_or(0)
    }

    pub(super) fn at(&self, place: usize) -> &FunctionScope {
        &self.scopes[place]
    }

    pub(super) fn at_mut(&mut self, place: usize) -> &mut FunctionScope {
        &mut self.scopes[place]
    }
}
