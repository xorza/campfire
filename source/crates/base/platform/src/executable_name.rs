use std::env::consts::EXE_SUFFIX;

/// The file name an OS gives a program, which a path to one built here ends in.
#[derive(Debug)]
pub struct ExecutableName;

impl ExecutableName {
    /// The file name of the program `name`: `name` and the suffix the OS gives an executable,
    /// `.exe` on Windows and none on Linux and macOS.
    pub fn of(name: &str) -> String {
        format!("{name}{EXE_SUFFIX}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_s_file_name_is_its_name_and_the_os_s_suffix() {
        assert_eq!(ExecutableName::of("a").strip_suffix(EXE_SUFFIX), Some("a"));
    }
}
