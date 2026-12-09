use std::ops::Range;

use proc_macro2::{TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Arm, Block, Expr, ExprIf, ExprMethodCall, ExprWhile, Field, Lit, Meta, Pat, PatTupleStruct,
    Variant,
};

use crate::allowlist::Allowlist;
use crate::parsed_code::ParsedCode;
use crate::source_file::SourceFile;
use crate::workspace::Workspace;

/// The lines that write an error's message alone and pass: Bevy's `BevyError`, a diff's, gives no
/// source, so the message is all of it; clap writes its value parser's error into its own message,
/// which `Logging::command_line` logs as the usage error; a script failure's text writes each
/// error of its chain's message apart, in turn, which its text then writes as a report; and
/// `netdev` gives a text for its error, which has no source to report.
const ALONE: [&str; 4] = [
    "Self::ApplyDiff(error) => write!(f, \"a diff did not apply to its base: {error}\"),",
    "error!(error = %error, \"the command line is refused\");",
    "write!(self.text, \"{error}\").expect(\"text writes into a string\");",
    "debug!(%message, \"the OS names no default gateway\");",
];

/// What a file's `#[error]` messages and its functions' bodies give the rule of the errors.
#[derive(Debug, Default)]
pub(crate) struct ErrorFindings {
    /// The lines of its `#[error]` messages that write their error's source.
    pub(crate) sources: Vec<usize>,
    pub(crate) bindings: Vec<ErrorBinding>,
}

/// An error bound under a name other than `error`: the identifier of an `Err(<name>)` pattern,
/// or the one parameter of a closure given to a method of `ERROR_CLOSURES`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ErrorBinding {
    name: String,
    /// The lines the name is the error's on, from 1: those of the pattern's match arm, of the
    /// `if` or the `while` whose `let` holds it, or of the block of its `let` with an `else`; of
    /// the closure, for a parameter. Another value of the same name outside them is none.
    lines: Range<usize>,
}

/// The methods whose closure takes the error of a result.
const ERROR_CLOSURES: [&str; 4] = ["map_err", "or_else", "unwrap_or_else", "inspect_err"];

/// The lines of `code`, a source's production code, that write an error with its message alone:
/// as a log's `%` field, by `to_string`, or in a format string, the error bound as `error`, or
/// under a name of `findings`' bindings on a line its binding reaches; and the lines of the source's
/// `#[error]` messages that write their error's source, those of its production code.
fn unreported(code: &str, findings: &ErrorFindings, alone: &Allowlist<&str>) -> Vec<String> {
    let lines: Vec<&str> = code.lines().collect();
    let writes = |at: usize, line: &str| {
        let mut bound = (findings.bindings.iter())
            .filter(|binding| binding.lines.contains(&(at + 1)))
            .map(|binding| binding.name.as_str());
        writes_alone(line, "error") || bound.any(|name| writes_alone(line, name))
    };
    let mut found: Vec<String> = lines
        .iter()
        .map(|line| line.trim())
        .enumerate()
        .filter(|(_, line)| !line.starts_with("#[error("))
        .filter(|&(at, line)| writes(at, line) && !alone.allows(|listed| *listed == line))
        .map(|(_, line)| line.to_owned())
        .collect();
    let production = findings.sources.iter().map(|&line| lines[line - 1].trim());
    found.extend(
        production
            .filter(|line| !line.is_empty())
            .map(str::to_owned),
    );
    found
}

/// What the rule reads of `text`, the source `file`'s, parsed from its text, as a blanked test
/// leaves no Rust: the lines of the `#[error]` messages that write a field their error gives as
/// its source, and each binding of an error under another name; none of a file of no production
/// code that holds one.
pub(crate) fn error_findings(file: &SourceFile, text: &ParsedCode<'_>) -> ErrorFindings {
    let Some(code) = production(file) else {
        return ErrorFindings::default();
    };
    let mut findings = ErrorFindings::default();
    if code.contains("#[error(") {
        let mut messages = SourceMessages { found: Vec::new() };
        messages.visit_file(text.file());
        findings.sources = messages.found;
    }
    if code.contains("Err(") || ERROR_CLOSURES.iter().any(|method| code.contains(method)) {
        let mut scopes = ErrorScopes::default();
        scopes.visit_file(text.file());
        findings.bindings = scopes.found;
    }
    findings
}

/// Each binding of an error under another name than `error`, with the lines it reaches.
#[derive(Debug, Default)]
struct ErrorScopes {
    found: Vec<ErrorBinding>,
    /// The lines of each arm, `if`, `while` and block the walk stands in, the innermost last.
    open: Vec<Range<usize>>,
}

impl ErrorScopes {
    /// The lines `part` stands on, from 1.
    fn lines(part: &impl Spanned) -> Range<usize> {
        let span = part.span();
        span.start().line..span.end().line + 1
    }

    /// Walks `inner`, the rest of a part of `lines`, with those lines open.
    fn within(&mut self, lines: Range<usize>, inner: impl FnOnce(&mut Self)) {
        self.open.push(lines);
        inner(self);
        self.open.pop();
    }

    /// Keeps `pattern`, an error's, as bound on `lines`, when it is a name other than `error`.
    fn bind(&mut self, pattern: &Pat, lines: Range<usize>) {
        let Pat::Ident(bound) = pattern else {
            return;
        };
        let name = bound.ident.to_string();
        if name != "error" && !name.starts_with('_') {
            self.found.push(ErrorBinding { name, lines });
        }
    }
}

impl Visit<'_> for ErrorScopes {
    fn visit_arm(&mut self, arm: &Arm) {
        self.within(Self::lines(arm), |scopes| visit::visit_arm(scopes, arm));
    }

    fn visit_expr_if(&mut self, branch: &ExprIf) {
        self.within(Self::lines(branch), |scopes| {
            visit::visit_expr_if(scopes, branch);
        });
    }

    fn visit_expr_while(&mut self, repeat: &ExprWhile) {
        self.within(Self::lines(repeat), |scopes| {
            visit::visit_expr_while(scopes, repeat);
        });
    }

    fn visit_block(&mut self, block: &Block) {
        self.within(Self::lines(block), |scopes| {
            visit::visit_block(scopes, block);
        });
    }

    fn visit_pat_tuple_struct(&mut self, pattern: &PatTupleStruct) {
        let last = pattern.path.segments.last();
        if last.is_some_and(|last| last.ident == "Err")
            && pattern.elems.len() == 1
            && let Some(lines) = self.open.last().cloned()
        {
            self.bind(&pattern.elems[0], lines);
        }
        visit::visit_pat_tuple_struct(self, pattern);
    }

    fn visit_expr_method_call(&mut self, call: &ExprMethodCall) {
        let takes_error = ERROR_CLOSURES.iter().any(|method| call.method == method);
        if takes_error
            && let Some(Expr::Closure(closure)) = call.args.first()
            && closure.inputs.len() == 1
        {
            self.bind(&closure.inputs[0], Self::lines(closure));
        }
        visit::visit_expr_method_call(self, call);
    }
}

/// The lines of the `#[error]` attributes that write a field of their variant that is the
/// error's source: the `#[source]` one, or one named `source`.
#[derive(Debug)]
struct SourceMessages {
    found: Vec<usize>,
}

impl Visit<'_> for SourceMessages {
    fn visit_variant(&mut self, variant: &Variant) {
        let Some(message) = (variant.attrs.iter()).find(|attr| attr.path().is_ident("error"))
        else {
            return;
        };
        let is_source = |field: &Field| {
            let marked = field
                .attrs
                .iter()
                .any(|attr| attr.path().is_ident("source"));
            marked || field.ident.as_ref().is_some_and(|name| name == "source")
        };
        let sources: Vec<String> = (variant.fields.iter().enumerate())
            .filter(|(_, field)| is_source(field))
            .map(|(at, field)| {
                field
                    .ident
                    .as_ref()
                    .map_or_else(|| at.to_string(), ToString::to_string)
            })
            .collect();
        let Meta::List(list) = &message.meta else {
            return;
        };
        if sources
            .iter()
            .any(|name| writes_field(list.tokens.clone(), name))
        {
            self.found.push(message.span().start().line);
        }
    }
}

/// Whether the arguments of an `#[error]` attribute, `tokens`, write the field `name`: in its
/// format string, as `{name}` or `{name:…}`, or as an argument's `.name`.
fn writes_field(tokens: TokenStream, name: &str) -> bool {
    let mut previous_dot = false;
    for token in tokens {
        match &token {
            TokenTree::Literal(literal) => {
                if let Lit::Str(text) = Lit::new(literal.clone()) {
                    let text = text.value();
                    if text.contains(&format!("{{{name}}}")) || text.contains(&format!("{{{name}:"))
                    {
                        return true;
                    }
                }
            }
            TokenTree::Ident(ident) if previous_dot && ident == name => return true,
            _ => {}
        }
        previous_dot = matches!(&token, TokenTree::Punct(punct) if punct.as_char() == '.');
    }
    false
}

/// Whether `line` writes the error bound to `name` with its message alone.
fn writes_alone(line: &str, name: &str) -> bool {
    let field = line.match_indices('%').any(|(at, _)| {
        let path = path_at(&line[at + 1..]);
        path.rsplit('.').next() == Some(name) && !path.starts_with("self.")
    });
    let text = line
        .match_indices(&format!("{name}.to_string()"))
        .any(|(at, _)| {
            let before = &line[..at];
            !before.ends_with("self.")
                && !before.ends_with(|c: char| c.is_alphanumeric() || c == '_')
        });
    let format = [format!("{{{name}}}"), format!("{{{name}:")]
        .iter()
        .any(|written| {
            line.match_indices(written.as_str())
                .any(|(at, _)| !line[at + written.len()..].starts_with('?'))
        });
    field || text || format
}

/// The identifier path `rest` starts with, as `failure.error`.
fn path_at(rest: &str) -> &str {
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .unwrap_or(rest.len());
    &rest[..end]
}

/// The production code of `file`, under `crates/` or `checks/`: none for one outside a member's
/// `src`.
fn production(file: &SourceFile) -> Option<&str> {
    if !file.path.split('/').any(|name| name == "src") {
        return None;
    }
    file.production()
}

pub(crate) fn every_error_the_workspace_writes_goes_through_its_report(workspace: &Workspace) {
    let alone = Allowlist::new(&ALONE);
    let mut found = Vec::new();
    let mut files = 0;
    for file in workspace.sources() {
        let Some(code) = production(file) else {
            continue;
        };
        files += 1;
        for line in unreported(code, &file.findings().errors, &alone) {
            found.push(format!("{}: {line}", file.path));
        }
    }
    assert_eq!(found, Vec::<String>::new());
    assert_eq!(alone.unused(), Vec::<&&str>::new());
    // The walk reads the workspace, so a moved tree fails here, not silently.
    assert!(files > 100, "{files}");
}

#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "the samples are lines of source the scan reads, not format strings"
)]
fn each_way_to_write_an_error_alone_is_found() {
    // Each way to write an error alone is found, and each way through its report passes.
    let samples = [
        ("error!(%error, \"the key does not read\");", 1),
        ("warn!(error = %failure.error, \"a package\");", 1),
        ("reason: error.to_string(),", 1),
        ("panic!(\"tick {tick}: {error}\");", 1),
        (
            "error!(error = %ErrorReport::of(&error), \"the key does not read\");",
            0,
        ),
        ("error: ErrorReport::of(&failure.error).to_string(),", 0),
        ("warn!(error = %self.error, \"{}\", Self::MESSAGE);", 0),
        ("panic!(\"tick {tick}: {error:?}\");", 0),
        (
            "enum E {\n    #[error(\"the journal: {0}\")]\n    Journal(#[source] AppendError),\n}",
            1,
        ),
        (
            "enum E {\n    #[error(\"the journal\")]\n    Journal(#[source] AppendError),\n}",
            0,
        ),
        (
            "enum E {\n    #[error(\"no team {0}\")]\n    UnknownTeam(DeclaredName),\n}",
            0,
        ),
        (
            "enum E {\n    #[error(\"wall {wall}: {problem}\")]\n    Wall {\n        wall: usize,\n        #[source]\n        problem: PolygonError,\n    },\n}",
            1,
        ),
        (
            "enum E {\n    #[error(\"{}: {error}\", .path.display())]\n    Read {\n        path: PathBuf,\n        #[source]\n        error: io::Error,\n    },\n}",
            1,
        ),
        (
            "enum E {\n    #[error(\"{} does not read\", .path.display())]\n    Read {\n        path: PathBuf,\n        #[source]\n        error: io::Error,\n    },\n}",
            0,
        ),
        ("LoadProblem::Mode(error) => write!(f, \"{error}\"),", 1),
        (
            "LoadProblem::Choice(problem) => write!(f, \"{problem}\"),",
            0,
        ),
    ];
    let found = |code: &str| {
        let findings = error_findings(
            &SourceFile::new("crates/x/src/a.rs", code),
            &ParsedCode::new("a.rs", code),
        );
        unreported(code, &findings, &Allowlist::new(&ALONE))
    };
    for (code, count) in samples {
        assert_eq!(found(code).len(), count, "{code}");
    }
    // An error under another name is found on the lines its binding reaches: a match's arm, the
    // closure a result's method takes, an `if` of its `let`, and the block of its `let` with an
    // `else`; a value of the name outside them, a name bound and not written, and one that no
    // pattern or closure of an error binds, are none.
    let arm = "fn f() {\n    match read() {\n        Err(problem) => error!(%problem, \"x\"),\n        Ok(()) => {}\n    }\n    info!(%problem, \"y\");\n}\n";
    assert_eq!(found(arm), ["Err(problem) => error!(%problem, \"x\"),"]);
    let closure = "impl A {\n    fn f(&self) {\n        read().map_err(|cause| warn!(error = %cause, \"x\"));\n        let cause = ErrorReport::of(&self.cause);\n        warn!(%cause, \"y\");\n    }\n}\n";
    assert_eq!(
        found(closure),
        ["read().map_err(|cause| warn!(error = %cause, \"x\"));"]
    );
    let branch =
        "fn f() {\n    if let Err(cause) = read() {\n        warn!(\"x {cause}\");\n    }\n}\n";
    assert_eq!(found(branch), ["warn!(\"x {cause}\");"]);
    let otherwise = "fn f() {\n    let Err(cause) = read() else {\n        return;\n    };\n    panic!(\"{}\", cause.to_string());\n}\n";
    assert_eq!(found(otherwise), ["panic!(\"{}\", cause.to_string());"]);
    let moved = "fn f() -> u32 {\n    match read() {\n        Err(at) => at,\n        Ok(at) => at,\n    }\n}\n";
    assert_eq!(found(moved), Vec::<String>::new());
    let other = "fn f() {\n    let at = read().map(|cause| cause).unwrap_or(0);\n    info!(%cause, \"x {at}\");\n}\n";
    assert_eq!(found(other), Vec::<String>::new());
    // Each binding takes the lines of the innermost part that holds it; `error` and `_` are none.
    let nested = "fn f() {\n    let Err(outer) = read() else { return };\n    match read() {\n        Err(inner) => {\n            read().or_else(|last| Err(last))\n        }\n        Err(error) | Err(_) => {}\n    }\n}\n";
    let findings = error_findings(
        &SourceFile::new("crates/x/src/a.rs", nested),
        &ParsedCode::new("a.rs", nested),
    );
    let binding = |name: &str, lines| ErrorBinding {
        name: name.to_owned(),
        lines,
    };
    let expected = [
        binding("outer", 1..10),
        binding("inner", 4..7),
        binding("last", 5..6),
    ];
    assert_eq!(findings.bindings, expected);
}
