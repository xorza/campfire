use std::collections::{BTreeMap, BTreeSet};

use campfire_actions::{ActionData, ActionKind};
use campfire_capabilities::{Books, CheckedBooksError, LoadNames, PackageContent, Release};
use campfire_common::DeclaredName;
use campfire_declarations::{
    BookAt, BookError, BookPlace, ScriptParams, SectionReaders, SectionTable, TypePlace,
};
use campfire_mode::HostPicks;
use campfire_names::Filter;
use campfire_script::{
    ApiHolder, ApiVersion, CtxMisuse, DataTable, EnumRecord, EnumString, Hook, HookAnswer,
    MemberKind, MemberUse, ScriptFacts, ScriptFunction, ScriptName, ScriptRole, Status,
};
use campfire_sim::{Capability, MatchRate};
use campfire_values::{
    ActionId, FilterData, ModifierId, Named, PackageIndex, PackagePath, Param, Tag, Team, TextId,
    UnknownName,
};

use crate::dependent::{Dependent, DependentKind};
use crate::error::LoadError;
use crate::error::load_problem::LoadProblem;
use crate::error::place::Place;
use crate::error::script_problem::ScriptProblem;
use crate::mode_packages::mode_base::ModeBase;
use crate::mode_packages::mode_parts::ModeParts;
use crate::package::Package;
use crate::package_view::{PackageView, ViewKind};

/// The checks at package load (06-script-api.md, Checks at package load), over a mode and every
/// package it depends on: each section is of a capability the mode declares, the modules' rules
/// of their data hold, every script is named by data and defines only hooks of its roles, every
/// name a script uses is one the mode has, and every message data names is one its package's own
/// language gives.
#[derive(Debug)]
pub(crate) struct LoadCheck<'a> {
    base: &'a ModeBase,
    /// The names the mode's packages declare, each kind as its module builds it.
    names: &'a LoadNames,
}

/// The facts one package's checks share.
#[derive(Debug)]
struct PackageNames<'a> {
    package: &'a Package,
    /// What data says of each script it names.
    scripts: BTreeMap<&'a PackagePath, ScriptUse<'a>>,
}

/// What data says of a script: the roles it serves, the packages whose data names it, whose names
/// it means (06-script-api.md, A script means the names of the package that names it), and the
/// params its `ctx.params` may read.
#[derive(Debug, Default)]
struct ScriptUse<'a> {
    roles: BTreeSet<ScriptRole>,
    by: BTreeSet<PackageIndex>,
    params: BTreeSet<&'a str>,
}

/// A role a script serves, for the package at `by` whose data names it so.
#[derive(Debug, Clone, Copy)]
struct Served {
    role: ScriptRole,
    by: PackageIndex,
}

impl<'a> LoadCheck<'a> {
    /// Checks the mode of `parts`, on its map, against the script API its scripts were read by;
    /// the books it built of them, at the fastest rate.
    pub(crate) fn run(parts: ModeParts<'a>) -> Result<Books, LoadError> {
        let base = parts.base;
        let manifest = &base.manifest;
        let fail = |problem| LoadError::of(&manifest.header.name, problem);
        Self::sections_owned(parts, Release::sections())?;
        let engine = Release::engine_tags();
        let rate = MatchRate::new(manifest.tick_hz.fastest());
        let input = parts.book_input(rate, engine);
        // The modules' rules of their data come first, so a script that names what a broken rule
        // leaves out shows the rule; the books come of the same build.
        let checked = Release::checked_books(&input, |names| {
            let check = LoadCheck { base, names };
            check.mode().map_err(fail)?;
            check.planned_data().map_err(fail)?;
            check.loadout()?;
            for (view, dependent) in base.packages().skip(1).zip(&base.dependencies) {
                check
                    .dependent(view, dependent)
                    .map_err(|problem| LoadError::of(&dependent.package.header.name, problem))?;
            }
            check.list()
        });
        let books = checked.map_err(|error| match error {
            CheckedBooksError::Book(error) => book_error(base, error),
            CheckedBooksError::Check(error) => error,
        })?;
        let players = &parts.map.players;
        if !players.is_empty() {
            HostPicks::of_map(&base.data, &manifest.teams, players)
                .map_err(|error| fail(LoadProblem::MapPlayers(error)))?;
        }
        // A name is the client's alone, so it is checked last: a train or a build whose other
        // problems the checks above find shows those.
        shown_named(base.content.actions()).map_err(fail)?;
        for dependent in &base.dependencies {
            shown_named(dependent.content.actions())
                .map_err(|problem| LoadError::of(&dependent.package.header.name, problem))?;
        }
        Ok(books)
    }

    /// The mode package: the names players see of it, and what its data names.
    fn mode(&self) -> Result<(), LoadProblem> {
        self.names()?;
        self.package(self.base.mode())
    }

    /// What the data of the package at `view` names: each text, of its own language's file,
    /// and each script, which serves its roles and reads the params they give; and its scripts.
    fn package(&self, view: PackageView<'a>) -> Result<(), LoadProblem> {
        let base = self.base;
        let of_package = |package: PackageIndex| package == view.index;
        for named in self.names.texts() {
            if of_package(named.at.package) {
                let at = book_place(base, named.at.clone());
                text(view.package, &named.text, &at)?;
            }
        }
        let mut names = PackageNames::new(view.package);
        let mode_params: Vec<&str> = base.data.param_names().map(DeclaredName::as_str).collect();
        for path in base.listed_in(view.index) {
            let served = Served {
                role: ScriptRole::Mode,
                by: PackageIndex::MODE,
            };
            names.serve(path, served, mode_params.iter().copied());
        }
        for bot in base.bots_in(view.index) {
            let own = bot.params.keys().map(DeclaredName::as_str);
            let params = own.chain(mode_params.iter().copied());
            let served = Served {
                role: ScriptRole::Bot,
                by: PackageIndex::MODE,
            };
            names.serve(bot.script.path(), served, params);
        }
        for named in self.names.scripts() {
            if !of_package(named.package) {
                continue;
            }
            let served = Served {
                role: named.role,
                by: named.by,
            };
            match &named.params {
                ScriptParams::Named(params) => {
                    let params = params.iter().map(DeclaredName::as_str);
                    names.serve(&named.path, served, params);
                }
                ScriptParams::Mode => {
                    names.serve(&named.path, served, mode_params.iter().copied());
                }
            }
        }
        self.scripts(&names)
    }

    /// The scripts of the mode's list: a rules script uses nothing only the mode's own script may,
    /// and no two define one pure hook (03-game-scripting.md, Rules scripts in order;
    /// 03-game-scripting.md, A pure hook in one script).
    fn list(&self) -> Result<(), LoadError> {
        let base = self.base;
        let mut pure = Vec::new();
        for (at, listed) in base.listed().enumerate() {
            let view = base.package(listed.package);
            let script = view.package.script(listed.path);
            let script = script.expect("the load checked each listed script");
            let fail = |problem| {
                let problem = LoadProblem::Script {
                    path: listed.path.clone(),
                    problem,
                };
                LoadError::of(&view.package.header.name, problem)
            };
            if at != base.list.mode().index() {
                let own = script.facts.ctx_names.iter().find(|used| {
                    let member = self.base.api.member(ApiHolder::CTX, &used.name);
                    member.is_some_and(|member| member.decl.own_script)
                });
                if let Some(used) = own {
                    return Err(fail(ScriptProblem::OwnScriptOnly(used.name.clone())));
                }
            }
            for function in &script.facts.functions {
                let Some(held) = self.base.api.hook_named(&function.name) else {
                    continue;
                };
                if held.hook.role != ScriptRole::Mode || held.hook.answers != HookAnswer::Value {
                    continue;
                }
                if pure.contains(&held.hook.name) {
                    return Err(fail(ScriptProblem::PureHookTwice(function.name.clone())));
                }
                pure.push(held.hook.name);
            }
        }
        Ok(())
    }

    /// The names players see of the mode, each team of its manifest and each choice: each is a
    /// message its own language's file gives, and every team has one.
    fn names(&self) -> Result<(), LoadProblem> {
        let base = self.base;
        let (data, mode) = (&base.data, &base.mode);
        text(mode, &data.name, &Place::Mode)?;
        for caption in &data.captions {
            text(mode, caption, &Place::Mode)?;
        }
        for team in &base.manifest.teams {
            let Some(named) = data.teams.get(&team.name) else {
                return Err(LoadProblem::UnnamedTeam(team.name.clone()));
            };
            text(mode, &named.name, &Place::Team(team.name.clone()))?;
        }
        let manifest = &base.manifest;
        if let Some(name) = data
            .teams
            .keys()
            .find(|name| manifest.team_named(name.as_str()).is_none())
        {
            return Err(LoadProblem::Unknown {
                of: Team::NAMES,
                at: Place::Mode,
                name: name.to_string(),
            });
        }
        for (id, choice) in &data.choices {
            text(mode, &choice.name, &Place::Choice(id.clone()))?;
        }
        Ok(())
    }

    /// No entry id is held by two loadout packages, as players choose loadout entries by id.
    fn loadout(&self) -> Result<(), LoadError> {
        let mut seen = BTreeSet::new();
        for dependent in &self.base.dependencies {
            if !matches!(dependent.kind, DependentKind::Loadout) {
                continue;
            }
            let actions = dependent.content.actions().keys();
            if let Some(id) = actions.clone().find(|&id| !seen.insert(id)) {
                let problem = LoadProblem::Repeated {
                    at: Place::Loadouts,
                    name: id.to_string(),
                };
                return Err(LoadError::of(&dependent.package.header.name, problem));
            }
        }
        Ok(())
    }

    /// An avatar, loadout or rules package the mode depends on, at `view`: an avatar's name, and
    /// a name for each action of an avatar or a loadout, which a player casts; and its scripts,
    /// a rules package's the mode's when the mode names one of them.
    fn dependent(
        &self,
        view: PackageView<'a>,
        dependent: &'a Dependent,
    ) -> Result<(), LoadProblem> {
        let package = &dependent.package;
        let actions = dependent.content.actions();
        match &dependent.kind {
            DependentKind::Avatar(avatar) => {
                let at = Place::Avatar(package.header.name.clone());
                text(package, &avatar.name, &at)?;
                named(actions)?;
            }
            DependentKind::Loadout => named(actions)?,
            DependentKind::Rules => {}
        }
        self.package(view)
    }

    /// Every script of the package: named by data, its hooks those of its roles, and every name
    /// it uses one the mode has.
    fn scripts(&self, names: &PackageNames<'_>) -> Result<(), LoadProblem> {
        let package = names.package;
        for &path in names.scripts.keys() {
            if package.script(path).is_none() {
                return Err(LoadProblem::Script {
                    path: path.clone(),
                    problem: ScriptProblem::Missing,
                });
            }
        }
        for script in &package.scripts {
            let path = &script.path;
            let Some(script_use) = names.scripts.get(path) else {
                return Err(LoadProblem::Script {
                    path: path.clone(),
                    problem: ScriptProblem::Unreferenced,
                });
            };
            let ScriptUse { roles, params, .. } = script_use;
            let at = Place::Script(path.clone());
            let facts = &script.facts;
            let fail = |problem| LoadProblem::Script {
                path: path.clone(),
                problem,
            };
            let misuse = |misuse| fail(ScriptProblem::CtxMisuse(misuse));
            if facts.top_level {
                return Err(fail(ScriptProblem::TopLevel));
            }
            if let Some(found) = &facts.ctx_misuse {
                return Err(misuse(found.clone()));
            }
            let api = package.header.api;
            for function in &facts.functions {
                let Some(hook) = self.hook(function, roles, api).map_err(fail)? else {
                    continue;
                };
                let capability = self
                    .base
                    .api
                    .hook(hook)
                    .and_then(|status| status.capability);
                if let Some(capability) = capability {
                    self.require(capability, &at)?;
                }
            }
            for used in &facts.ctx_names {
                let member = self
                    .base
                    .api
                    .member(ApiHolder::CTX, &used.name)
                    .filter(|member| {
                        member.decl.kind == used.kind
                            && roles.iter().any(|&role| member.decl.roles.contains(role))
                    });
                let Some(member) = member else {
                    return Err(fail(ScriptProblem::UnknownCtx(used.name.clone())));
                };
                standing(&used.name, member.status, api).map_err(fail)?;
                if !member.decl.has_form_of(used.args) {
                    return Err(fail(ScriptProblem::Arity {
                        name: format!("ctx.{}", used.name),
                        args: used.args,
                    }));
                }
                if let Some(capability) = member.decl.capability {
                    self.require(capability, &at)?;
                }
            }
            for used in &facts.members {
                if let Some(capability) = self.member(facts, used, api).map_err(fail)? {
                    self.require(capability, &at)?;
                }
            }
            self.enums(facts).map_err(fail)?;
            if let Some(name) = facts
                .params
                .iter()
                .find(|name| !params.contains(name.as_str()))
            {
                return Err(LoadProblem::Unknown {
                    of: Param::NAMES,
                    at,
                    name: name.clone(),
                });
            }
            if let Some(name) = facts
                .handle_params
                .iter()
                .find(|name| !self.names.has_handle_param(name))
            {
                return Err(LoadProblem::Unknown {
                    of: Param::NAMES,
                    at,
                    name: name.clone(),
                });
            }
            for named in &facts.names {
                self.script_name(named, script_use, &at)?;
            }
            if let Some(member) = facts.switched.first() {
                return Err(fail(ScriptProblem::NameSwitch(member.clone())));
            }
            for compared in &facts.compared {
                if compared.kind.is_scoped() {
                    return Err(fail(ScriptProblem::ScopedCompare(compared.member.clone())));
                }
                let named = ScriptName {
                    kind: compared.kind,
                    name: compared.name.clone(),
                    applies: None,
                };
                self.script_name(&named, script_use, &at)?;
            }
            let declared = |field: &&String| {
                self.base.data.state.contains_key(field.as_str())
                    || self.base.data.player_state.contains_key(field.as_str())
                    || self.names.state_fields().has(field)
            };
            if let Some(field) = facts.state_fields.iter().find(|field| !declared(field)) {
                return Err(fail(ScriptProblem::UnknownState(field.clone())));
            }
        }
        Ok(())
    }

    /// What a script with `facts` gives the engine enums: a member, never a string literal, to an
    /// argument that takes one, and of each `Module::name` path, a member or a function of the
    /// enum, whose module the compile checked.
    fn enums(&self, facts: &ScriptFacts) -> Result<(), ScriptProblem> {
        if let Some(EnumString { call, engine_enum }) = facts.enum_strings.first() {
            return Err(ScriptProblem::EnumString {
                call: call.clone(),
                takes: *engine_enum,
            });
        }
        for path in &facts.enum_paths {
            let record = self
                .base
                .api
                .enum_named(&path.module)
                .expect("the compile refuses a module that is no engine enum's");
            let known = match path.kind {
                MemberKind::Value => record.has(&path.name),
                _ => EnumRecord::FUNCTIONS.contains(&path.name.as_str()),
            };
            if !known {
                return Err(ScriptProblem::UnknownEnumMember {
                    path: path.to_string(),
                    of: record.engine_enum,
                });
            }
        }
        Ok(())
    }

    /// The hook `function` defines, if its name is a hook's: one of `roles` that runs for a
    /// package that targets `api`, with the hook's parameters, and `ctx` first. A name with a
    /// hook's prefix that names none fails.
    fn hook(
        &self,
        function: &ScriptFunction,
        roles: &BTreeSet<ScriptRole>,
        api: ApiVersion,
    ) -> Result<Option<Hook>, ScriptProblem> {
        let name = &function.name;
        let Some(held) = self.base.api.hook_named(name) else {
            if Hook::PREFIXES.iter().any(|prefix| name.starts_with(prefix)) {
                return Err(ScriptProblem::UnknownHook(name.clone()));
            }
            return Ok(None);
        };
        let hook = held.hook;
        if !roles.contains(&hook.role) || hook.params() != function.params {
            return Err(ScriptProblem::UnknownHook(name.clone()));
        }
        standing(name, held.status, api)?;
        if !function.ctx_first {
            return Err(ScriptProblem::CtxMisuse(CtxMisuse::HookParam {
                function: name.clone(),
            }));
        }
        Ok(Some(hook))
    }

    /// A script may read or call `name`, of `kind`, on a value other than `ctx`: a handle's field
    /// or method that runs for a package that targets `api`, one the engine has of its own, a key
    /// of the script's object maps or one of its functions. A name only a planned or a later
    /// handle member has is refused so. A name whose
    /// every form that runs is of a capability the mode does not declare gives the first such
    /// capability, which the match binds no form of.
    fn member(
        &self,
        facts: &ScriptFacts,
        used: &MemberUse,
        api: ApiVersion,
    ) -> Result<Option<Capability>, ScriptProblem> {
        let MemberUse { name, kind, args } = used;
        let (name, kind, args) = (name.as_str(), *kind, *args);
        let own = self.base.api.builtin(name, kind)
            || match kind {
                MemberKind::Field => facts.map_keys.iter().any(|key| key == name),
                _ => facts.functions.iter().any(|function| function.name == name),
            };
        if own {
            return Ok(None);
        }
        let mut problem = ScriptProblem::UnknownMember(name.to_owned());
        let mut undeclared = None;
        let named = self.base.api.members().iter().filter(|member| {
            member.decl.holder != ApiHolder::CTX
                && member.decl.name == name
                && member.decl.kind == kind
        });
        let mut handles = named
            .clone()
            .filter(|member| member.decl.has_form_of(args))
            .peekable();
        if handles.peek().is_none() && named.clone().next().is_some() {
            return Err(ScriptProblem::Arity {
                name: format!(".{name}"),
                args,
            });
        }
        for member in handles {
            if let Err(refused) = standing(name, member.status, api) {
                problem = refused;
                continue;
            }
            match member.decl.capability {
                Some(capability) if !self.base.manifest.capabilities.contains(capability) => {
                    undeclared.get_or_insert(capability);
                }
                _ => return Ok(None),
            }
        }
        undeclared.map(Some).ok_or(problem)
    }

    /// A name the script at `at`, which data uses as `script`, gives an argument of a name kind is
    /// one of its kind that the match has: a modifier or an ability one of each package's that
    /// names the script; a param one data gives the script; a unit type one of the mode's scope.
    fn script_name(
        &self,
        named: &ScriptName,
        script: &ScriptUse<'_>,
        at: &Place,
    ) -> Result<(), LoadProblem> {
        let unknown = || LoadProblem::Unknown {
            of: named.kind,
            at: at.clone(),
            name: named.name.clone(),
        };
        let name = named.name.as_str();
        let in_each = |holds: fn(&PackageContent, &str) -> bool| {
            let mut by = script.by.iter();
            by.all(|&by| holds(self.base.package(by).content, name))
        };
        let known = match self.names.has(named.kind, name) {
            Some(known) => known,
            None => match named.kind {
                ModifierId::NAMES => in_each(|held, name| held.modifiers().contains_key(name)),
                ActionId::NAMES => in_each(|held, name| held.actions().contains_key(name)),
                Param::NAMES => script.params.contains(name),
                Filter::NAMES => return self.filter_text(name, at),
                kind => unreachable!("the load's names hold every {kind}"),
            },
        };
        if known { Ok(()) } else { Err(unknown()) }
    }

    /// Each section of the packages' data is of a capability the mode declares, as a match builds
    /// the books of a section and checks its rules only for the module that registers it: of the
    /// mode's data, of its map, and of each package's content and unit types.
    fn sections_owned(parts: ModeParts<'_>, readers: &SectionReaders) -> Result<(), LoadError> {
        let base = parts.base;
        let undeclared =
            |(key, capability), at: fn(&'static str) -> Place| LoadProblem::Undeclared {
                capability,
                at: at(key),
            };
        let mode = Self::undeclared(base, readers, SectionTable::Mode, base.data.sections.keys());
        let mode = mode.map(|found| undeclared(found, Place::Section));
        let map = || {
            let map = Self::undeclared(
                base,
                readers,
                SectionTable::Map,
                parts.map.sections().keys(),
            );
            map.map(|found| undeclared(found, Place::MapSection))
        };
        if let Some(problem) = mode.or_else(map) {
            return Err(LoadError::of(&base.manifest.header.name, problem));
        }
        for view in base.packages() {
            let content = Self::undeclared(
                base,
                readers,
                SectionTable::Package,
                view.content.sections.keys(),
            );
            let content = content.map(|found| undeclared(found, Place::Section));
            let avatar = match view.kind {
                ViewKind::Avatar(avatar) => Some((
                    Place::Avatar(view.package.header.name.clone()),
                    &avatar.unit,
                )),
                ViewKind::Mode | ViewKind::Loadout | ViewKind::Rules => None,
            };
            let units = view.content.units.iter();
            let mut units = units.map(|(name, unit)| (Place::UnitType(name.clone()), unit));
            let unit = || {
                units.by_ref().chain(avatar).find_map(|(at, unit)| {
                    let (_, capability) = Self::undeclared(
                        base,
                        readers,
                        SectionTable::UnitType,
                        unit.sections().keys(),
                    )?;
                    Some(LoadProblem::Undeclared { capability, at })
                })
            };
            if let Some(problem) = content.or_else(unit) {
                return Err(LoadError::of(&view.package.header.name, problem));
            }
        }
        Ok(())
    }

    /// The first of `keys`, sections of `table`, whose module is of a capability the mode does not
    /// declare, with that capability.
    fn undeclared(
        base: &ModeBase,
        readers: &SectionReaders,
        table: SectionTable,
        keys: impl IntoIterator<Item = &'static str>,
    ) -> Option<(&'static str, Capability)> {
        let declared = &base.manifest.capabilities;
        keys.into_iter().find_map(|key| {
            let capability = readers.capability(table, key);
            let capability = capability.filter(|&capability| !declared.runs(Some(capability)))?;
            Some((key, capability))
        })
    }

    /// No data gives a field the script API plans: the mode's `state_version`. A projectile's
    /// `gravity` and an action's planned effects fail the rules of their modules.
    fn planned_data(&self) -> Result<(), LoadProblem> {
        let planned = |table: DataTable, field: &str| {
            self.base.api.data().iter().any(|held| {
                held.table == table && held.name == field && held.status == Status::Planned
            })
        };
        let base = self.base;
        if base.data.state_version.is_some() && planned(DataTable::MODE, "state_version") {
            return Err(LoadProblem::Planned {
                field: "state_version",
                at: Place::Mode,
            });
        }
        Ok(())
    }

    fn require(&self, capability: Capability, at: &Place) -> Result<(), LoadProblem> {
        if self.base.manifest.capabilities.contains(capability) {
            return Ok(());
        }
        Err(LoadProblem::Undeclared {
            capability,
            at: at.clone(),
        })
    }

    /// A script's filter: a relation, such as `enemies`, with its tags, if any, after a `:`, each
    /// one the mode's packages name.
    fn filter_text(&self, filter: &str, at: &Place) -> Result<(), LoadProblem> {
        match FilterData::parse(filter) {
            Some(data) => self.filter_data(&data, at),
            None => Err(LoadProblem::Unknown {
                of: Filter::NAMES,
                at: at.clone(),
                name: filter.to_owned(),
            }),
        }
    }

    /// A filter of data, whose relation its read checked: each of its tags is one the mode's
    /// packages name.
    fn filter_data(&self, filter: &FilterData, at: &Place) -> Result<(), LoadProblem> {
        if filter
            .tags
            .iter()
            .all(|tag| self.names.has(Tag::NAMES, tag.name.as_str()) == Some(true))
        {
            return Ok(());
        }
        Err(LoadProblem::Unknown {
            of: Filter::NAMES,
            at: at.clone(),
            name: filter.to_string(),
        })
    }
}

/// The load error of what building the books of `base` refused, at the fastest rate the mode
/// allows.
fn book_error(base: &ModeBase, error: BookError) -> LoadError {
    let (package, problem) = match error {
        BookError::Unknown {
            at,
            name: UnknownName { of, name },
        } => (
            at.package,
            LoadProblem::Unknown {
                at: book_place(base, at),
                name,
                of,
            },
        ),
        BookError::Undeclared { at, capability } => (
            at.package,
            LoadProblem::Undeclared {
                capability,
                at: book_place(base, at),
            },
        ),
        BookError::Script { package, path } => (
            package,
            LoadProblem::Script {
                path,
                problem: ScriptProblem::Missing,
            },
        ),
        BookError::ScriptPackage { package, name } => (package, LoadProblem::ScriptPackage(name)),
        BookError::Rule { at, problem } => (
            at.package,
            LoadProblem::Rule {
                at: book_place(base, at),
                problem,
            },
        ),
    };
    LoadError::of(&base.package(package).package.header.name, problem)
}

/// The place of `at`, as a load error names it.
fn book_place(base: &ModeBase, BookAt { package, place }: BookAt) -> Place {
    match place {
        BookPlace::UnitType(TypePlace::Avatar) => {
            Place::Avatar(base.package(package).package.header.name.clone())
        }
        BookPlace::UnitType(TypePlace::Declared(name)) => Place::UnitType(name),
        BookPlace::Entry { table, name } => Place::Entry { table, name },
        BookPlace::Section(key) => Place::Section(key),
        BookPlace::MapSection(key) => Place::MapSection(key),
        BookPlace::Map => Place::Map,
        BookPlace::Teams => Place::Mode,
        BookPlace::Types => Place::UnitTypes,
    }
}

impl<'a> PackageNames<'a> {
    const fn new(package: &'a Package) -> Self {
        PackageNames {
            package,
            scripts: BTreeMap::new(),
        }
    }

    /// Records that `script` serves `served`, and may read `params`.
    fn serve(
        &mut self,
        script: &'a PackagePath,
        served: Served,
        params: impl IntoIterator<Item = &'a str>,
    ) {
        let used = self.scripts.entry(script).or_default();
        used.roles.insert(served.role);
        used.by.insert(served.by);
        used.params.extend(params);
    }
}

/// Whether `package`'s own language's file gives the text `id`, which data at `at` names.
fn text(package: &Package, id: &TextId, at: &Place) -> Result<(), LoadProblem> {
    if package.text.gives(id.as_str()) {
        return Ok(());
    }
    Err(LoadProblem::Unknown {
        of: TextId::NAMES,
        at: at.clone(),
        name: id.to_string(),
    })
}

/// Whether each of `actions`, a player's, has a name.
fn named(actions: &BTreeMap<DeclaredName, ActionData>) -> Result<(), LoadProblem> {
    match actions
        .iter()
        .find(|(_, action)| action.keys.name.is_none())
    {
        Some((id, _)) => Err(LoadProblem::UnnamedAction(id.clone())),
        None => Ok(()),
    }
}

/// Whether each train and build of `actions` has a name, which a client shows on its
/// producer's button.
fn shown_named(actions: &BTreeMap<DeclaredName, ActionData>) -> Result<(), LoadProblem> {
    let shown =
        |action: &ActionData| matches!(action.kind(), ActionKind::Train | ActionKind::Build);
    match actions
        .iter()
        .find(|(_, action)| shown(action) && action.keys.name.is_none())
    {
        Some((id, _)) => Err(LoadProblem::UnnamedAction(id.clone())),
        None => Ok(()),
    }
}

/// Whether a package that targets `api`, which the release loads, may use `name`, of `status`:
/// one that runs since a version no later than `api`.
fn standing(name: &str, status: Status, api: ApiVersion) -> Result<(), ScriptProblem> {
    match status {
        Status::Planned => Err(ScriptProblem::Planned(name.to_owned())),
        Status::Runs(since) if since > api => Err(ScriptProblem::Later {
            name: name.to_owned(),
            since,
        }),
        Status::Runs(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_uses_a_name_that_runs_since_its_api_or_before() {
        let version = |major, minor| ApiVersion { major, minor };
        let api = version(1, 2);
        let used = |status| standing("dash", status, api);
        // 1.0 and 1.2 are no later than 1.2; 1.3 and 2.0 are, and a planned name never runs.
        assert!(used(Status::Runs(version(1, 0))).is_ok());
        assert!(used(Status::Runs(api)).is_ok());
        for since in [version(1, 3), version(2, 0)] {
            assert!(
                matches!(used(Status::Runs(since)), Err(ScriptProblem::Later { name, since: said }) if name == "dash" && said == since)
            );
        }
        assert!(
            matches!(used(Status::Planned), Err(ScriptProblem::Planned(name)) if name == "dash")
        );
    }
}
