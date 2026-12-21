use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use campfire_values::PackageName;
use campfire_values::TextId;
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentError, FluentResource};

use crate::error::LoadError;
use crate::error::load_problem::LoadProblem;
use crate::error::locale_problem::LocaleProblem;
use crate::files::package_header::PackageHeader;
use crate::language::Language;
use crate::locale_package::LocalePackage;
use crate::mode_packages::mode_read::ModeRead;

type Bundle = FluentBundle<Arc<FluentResource>>;

/// The human text of a mode's packages, in each language they and the locale packages give:
/// what a client shows. The sim never reads it.
pub struct Texts {
    /// By package name.
    packages: BTreeMap<PackageName, PackageBundles>,
}

/// A package's messages in each language: its own file of the language first, then the locale
/// packages' translations, in the order of their names.
struct PackageBundles {
    own: Language,
    bundles: BTreeMap<Language, Bundle>,
}

impl Texts {
    /// The text of `mode`'s packages, with the translations `locales` give them; an error when a
    /// translation defines a message its package's own language does not.
    pub fn new(mode: &ModeRead, locales: &[LocalePackage]) -> Result<Self, LoadError> {
        let mut locales: Vec<&LocalePackage> = locales.iter().collect();
        locales.sort_by(|a, b| a.name.cmp(&b.name));
        let mut texts = Self {
            packages: BTreeMap::new(),
        };
        for view in mode.packages() {
            let package = view.package;
            let text = &package.text;
            let mut files: BTreeMap<&Language, Vec<Arc<FluentResource>>> = BTreeMap::new();
            let own = &package.header.language;
            let mine = text.own.iter().map(|file| (own, file));
            for (language, file) in mine.chain(&text.translations) {
                files
                    .entry(language)
                    .or_default()
                    .push(Arc::clone(&file.resource));
            }
            for locale in &locales {
                for (language, file) in locale.of(&package.header.name) {
                    if let Some(id) = file.stray(text.own.as_ref()) {
                        let problem = LoadProblem::Locale {
                            path: file.path.clone(),
                            problem: LocaleProblem::Stray(id.clone()),
                        };
                        return Err(LoadError::of(&locale.name, problem));
                    }
                    files
                        .entry(language)
                        .or_default()
                        .push(Arc::clone(&file.resource));
                }
            }
            let bundles = files
                .into_iter()
                .map(|(language, resources)| (language.clone(), bundle(language, resources)))
                .collect();
            let bundles = PackageBundles {
                own: own.clone(),
                bundles,
            };
            texts.packages.insert(package.header.name.clone(), bundles);
        }
        Ok(texts)
    }

    /// The text `shown`, of no argument; `None` when neither its language nor its package's own
    /// gives its message a value that formats.
    pub fn text(&self, shown: ShownText<'_>) -> Option<String> {
        let mut text = String::new();
        self.write(shown, &[], &mut text).then_some(text)
    }

    /// Appends to `out` the text `shown`, each of its variables the number `args` gives it
    /// by its name (03-game-scripting.md, A text takes its arguments by name); whether its
    /// language or else its package's own gave the message a value that formats, `out` as it was
    /// when neither did.
    pub fn write(&self, shown: ShownText<'_>, args: &[(&str, i64)], out: &mut String) -> bool {
        let Some(package) = self.packages.get(shown.package) else {
            return false;
        };
        let mut fluent = FluentArgs::with_capacity(args.len());
        for &(name, value) in args {
            fluent.set(name, value);
        }
        let given = (!args.is_empty()).then_some(&fluent);
        let start = out.len();
        [shown.language, &package.own].into_iter().any(|language| {
            let Some(bundle) = package.bundles.get(language) else {
                return false;
            };
            let Some(pattern) =
                (bundle.get_message(shown.id.as_str())).and_then(|message| message.value())
            else {
                return false;
            };
            let mut errors = Vec::new();
            bundle
                .write_pattern(out, pattern, given, &mut errors)
                .expect("a String takes any text");
            if !errors.is_empty() {
                out.truncate(start);
            }
            errors.is_empty()
        })
    }
}

/// A text a client shows: its package's message `id`, in `language` or else in the package's own.
#[derive(Debug, Clone, Copy)]
pub struct ShownText<'a> {
    pub package: &'a PackageName,
    pub id: &'a TextId,
    pub language: &'a Language,
}

impl<'a> ShownText<'a> {
    /// The message `id` of the package of `header`, in its own language.
    pub const fn own(header: &'a PackageHeader, id: &'a TextId) -> Self {
        Self {
            package: &header.name,
            id,
            language: &header.language,
        }
    }
}

/// The bundle of `language` of `resources`, in order: an earlier one's message wins, as a
/// package's own file comes before the translations.
fn bundle(language: &Language, resources: impl IntoIterator<Item = Arc<FluentResource>>) -> Bundle {
    let mut bundle = Bundle::new_concurrent(vec![language.identifier().clone()]);
    bundle.set_use_isolating(false);
    for resource in resources {
        if let Err(errors) = bundle.add_resource(resource) {
            debug_assert!(
                errors
                    .iter()
                    .all(|error| matches!(error, FluentError::Overriding { .. })),
                "a checked file only overrides: {errors:?}"
            );
        }
    }
    bundle
}

impl fmt::Debug for Texts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(&self.packages).finish()
    }
}

impl fmt::Debug for PackageBundles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PackageBundles")
            .field("own", &self.own)
            .field("languages", &self.bundles.keys().collect::<Vec<_>>())
            .finish()
    }
}
