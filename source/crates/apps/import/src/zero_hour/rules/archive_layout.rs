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

    /// Places the windows of `placed` under its window of the own name `own`, after its own
    /// children, each moved as far as `placed`'s first window moves to that window's corner, and
    /// that window given its size, as `CreateLANGameInfoWindow` sets the game info's parent over
    /// its lobby's window: the place of the first; an error when it lacks the window.
    pub(crate) fn place(&mut self, own: &str, placed: &WndFile) -> Result<usize, ZeroHourError> {
        let at = self.own_place(own)?;
        let [left, top, right, bottom] = self.file.windows[at].rect;
        let first = placed
            .windows
            .first()
            .expect("a read layout holds a window");
        let [dx, dy] = [left - first.rect[0], top - first.rect[1]];
        let moved = (placed.windows.iter().enumerate()).map(|(place, window)| {
            let [l, t, r, b] = window.rect;
            let rect = if place == 0 {
                [left, top, right, bottom]
            } else {
                [l + dx, t + dy, r + dx, b + dy]
            };
            let mut moved = window.clone();
            moved.rect = rect;
            moved
        });
        let first = self.file.add_children(at, moved);
        Ok(first)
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
