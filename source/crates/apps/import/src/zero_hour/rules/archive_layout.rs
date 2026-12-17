use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::wnd::wnd_file::{WndFile, WndWindow};
use crate::zero_hour::install::Install;

/// A window layout of the archives and its path.
#[derive(Debug, Clone)]
pub(crate) struct ArchiveLayout {
    pub(crate) path: ArchivePath,
    pub(crate) file: WndFile,
}

impl ArchiveLayout {
    /// The install's layout `Window\<path>`, as the game's window manager loads it.
    pub(crate) fn read(install: &Install, path: &str) -> Result<Self, ZeroHourError> {
        let path = ArchivePath::of(&format!("window\\{path}"));
        let bytes = install.read(&path)?;
        match WndFile::read(&bytes) {
            Ok(file) => Ok(Self { path, file }),
            Err(error) => Err(ZeroHourError::Wnd { path, error }),
        }
    }

    /// Its window of the own name `own`, of the file's name before it; an error when it lacks it.
    pub(crate) fn own_window(&mut self, own: &str) -> Result<&mut WndWindow, ZeroHourError> {
        let at = self.own_place(own)?;
        Ok(&mut self.file.windows[at])
    }

    /// The place of its window of the own name `own`, of the file's name before it; an error when
    /// it lacks it.
    pub(crate) fn own_place(&self, own: &str) -> Result<usize, ZeroHourError> {
        let file = self.path.file_name();
        (self.file.place_of(&format!("{file}:{own}"))).ok_or_else(|| ZeroHourError::NoWindow {
            path: self.path.clone(),
            window: own.to_owned(),
        })
    }
}
