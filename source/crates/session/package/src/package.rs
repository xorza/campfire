use std::sync::Arc;

use campfire_common::PackageFingerprint;
use campfire_package_format::PackageFiles;
use campfire_package_format::PackageReader;
use campfire_script::{ScriptApi, ScriptFacts, ScriptHost};
use campfire_values::PackagePath;

use crate::error::LoadError;
use crate::error::load_problem::LoadProblem;
use crate::error::script_problem::ScriptProblem;
use crate::files::package_header::PackageHeader;
use crate::package_text::PackageText;

/// A package as the load read it: its header, each of its scripts, its human text, and its files,
/// whose index gives its fingerprint.
#[derive(Debug)]
pub struct Package {
    pub header: PackageHeader,
    /// Every file under `scripts/`, by path.
    pub scripts: Vec<Script>,
    pub text: PackageText,
    /// Each of its files, read on demand; shared with its client's asset source, whose reads
    /// run on Bevy's IO pool past the life of any borrow.
    pub files: Arc<PackageReader>,
}

#[derive(Debug)]
pub struct Script {
    pub path: PackagePath,
    pub source: String,
    pub(crate) facts: ScriptFacts,
}

/// What a load parsed of a package's files, before they give their reader to the package: each
/// of its scripts and its human text.
#[derive(Debug)]
pub(crate) struct PackageParts {
    scripts: Vec<Script>,
    text: PackageText,
}

impl PackageParts {
    /// The scripts and the text of `files`, a package of `header`, each script parsed with `host`
    /// against `api`.
    pub(crate) fn read(
        files: &PackageFiles,
        header: &PackageHeader,
        host: &ScriptHost,
        api: &ScriptApi,
    ) -> Result<Self, LoadError> {
        let fail = |problem| LoadError::of(&header.name, problem);
        let mut scripts = Vec::new();
        for path in files.loaded_under(PackageFiles::SCRIPTS) {
            let source = files
                .read_text(path)
                .map_err(|error| fail(LoadProblem::Content(error)))?;
            let facts = ScriptFacts::read(host, source, api).map_err(|error| {
                fail(LoadProblem::Script {
                    path: path.clone(),
                    problem: ScriptProblem::Compile(error),
                })
            })?;
            scripts.push(Script {
                facts,
                path: path.clone(),
                source: source.to_owned(),
            });
        }
        let text = PackageText::read(files, &header.language).map_err(fail)?;
        Ok(Self { scripts, text })
    }
}

impl Package {
    /// The package of `header`, of what its load parsed, `parts`, keeping of `files` the reader
    /// alone: the load made its last read of them (02-engine-core.md, A load reads each file
    /// once).
    pub(crate) fn new(header: PackageHeader, parts: PackageParts, files: PackageFiles) -> Self {
        let PackageParts { scripts, text } = parts;
        Self {
            header,
            scripts,
            text,
            files: Arc::new(files.into_reader()),
        }
    }

    /// The fingerprint of its files' index.
    pub fn fingerprint(&self) -> PackageFingerprint {
        self.files.fingerprint()
    }

    /// The script at `path`.
    pub(crate) fn script(&self, path: &PackagePath) -> Option<&Script> {
        Some(&self.scripts[self.script_index(path)?])
    }

    /// The place of the script at `path` in `scripts`.
    pub fn script_index(&self, path: &PackagePath) -> Option<usize> {
        self.scripts.iter().position(|script| script.path == *path)
    }
}
