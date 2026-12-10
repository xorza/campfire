use campfire_declarations::NamesFn;
use campfire_declarations::{
    Book, BookCx, BuildFn, Declarations, ExtendFn, Fact, KindVisitor, RuleFn, ignored,
};
use campfire_sim::OwnResources;
use campfire_states::StateTypes;
use campfire_values::{MatchScope, NameId, Named, Names};

/// Declares each book and fact a module declares, and each extension, in the build of a match's
/// books: a module of the match's in full, and of the release's the books and facts alone, which
/// mark what the match does not run.
#[derive(Debug)]
pub(crate) struct BookCells<'c, 'a> {
    pub(crate) cx: &'c mut BookCx<'a>,
    pub(crate) walk: CellWalk,
}

/// Which modules a walk of the declarations visits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellWalk {
    /// The match's, each declaration whole.
    Match,
    /// The release's, each book and fact absent unless the match declares it.
    Release,
}

impl StateTypes for BookCells<'_, '_> {
    ignored!(component, sim_component, derived, derived_sent, resource);
}

impl KindVisitor for BookCells<'_, '_> {
    ignored!(kind, state);
}

impl Declarations for BookCells<'_, '_> {
    fn fact<F: Fact>(&mut self, build: BuildFn<F>) {
        match self.walk {
            CellWalk::Match => self.cx.declare_fact(build),
            CellWalk::Release => self.cx.declare_absent::<F>(),
        }
    }

    fn names<I: NameId + Named + 'static>(&mut self, build: NamesFn<I>)
    where
        Names<I>: Send + Sync,
        I::Scope: MatchScope,
    {
        match self.walk {
            CellWalk::Match => self.cx.declare_names(build),
            CellWalk::Release => self.cx.declare_absent_names::<I>(),
        }
    }

    fn extend<B: Send + Sync + 'static>(&mut self, extend: ExtendFn<B>) {
        if self.walk == CellWalk::Match {
            self.cx.declare_extend(extend);
        }
    }

    fn book<B: Book>(&mut self, build: BuildFn<B>) {
        match self.walk {
            CellWalk::Match => self.cx.declare_book(build),
            CellWalk::Release => self.cx.declare_absent::<B>(),
        }
    }

    fn rule(&mut self, rule: RuleFn) {
        if self.walk == CellWalk::Match {
            self.cx.declare_rule(rule);
        }
    }

    ignored!(
        module,
        require,
        host,
        check,
        section,
        listed,
        sets,
        scratch,
        cache,
        timed,
        report,
        mode_events,
        calls,
        callback,
        column,
        call_extension,
        call_params,
        part,
        engine_tags,
        api,
        hook,
        plan_hook,
        observer,
        removals,
        one_shot,
        on_insert,
        non_send,
        loaded,
        package_data,
        stages_run_if,
        server_part,
        part_with,
    );
}

impl OwnResources for BookCells<'_, '_> {
    ignored!(own);
}
