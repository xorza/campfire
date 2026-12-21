use std::collections::BTreeMap;

use campfire_package_format::PackageFiles;

use crate::error::load_problem::LoadProblem;
use crate::error::locale_problem::LocaleProblem;
use crate::language::Language;
use crate::locale_file::LocaleFile;

/// A package's human text: the `locale/<language>.ftl` file of its own language, and those of
/// the others by language.
#[derive(Debug)]
pub struct PackageText {
    pub(crate) own: Option<LocaleFile>,
    pub(crate) translations: BTreeMap<Language, LocaleFile>,
}

impl PackageText {
    /// The text of `files`, a package of `language`: each file under `locale/` is
    /// `<language>.ftl` and reads, and another language's file defines only messages the own
    /// file defines.
    pub(crate) fn read(files: &PackageFiles, language: &Language) -> Result<Self, LoadProblem> {
        let mut text = Self {
            own: None,
            translations: BTreeMap::new(),
        };
        for path in files.loaded_under(Language::DIR) {
            let Some(of) = Language::of_text_path(path) else {
                return Err(LoadProblem::Locale {
                    path: path.clone(),
                    problem: LocaleProblem::FileName,
                });
            };
            let file = LocaleFile::read(files, path)?;
            if of == *language {
                text.own = Some(file);
            } else {
                text.translations.insert(of, file);
            }
        }
        for file in text.translations.values() {
            if let Some(id) = file.stray(text.own.as_ref()) {
                return Err(LoadProblem::Locale {
                    path: file.path.clone(),
                    problem: LocaleProblem::Stray(id.clone()),
                });
            }
        }
        Ok(text)
    }

    /// Whether its own language's file gives message `id` a value.
    pub(crate) fn gives(&self, id: &str) -> bool {
        self.own.as_ref().is_some_and(|file| file.gives(id))
    }
}
