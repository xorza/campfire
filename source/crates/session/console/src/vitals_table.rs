#![expect(
    clippy::disallowed_methods,
    reason = "a derive of JsonSchema calls serde_json::to_value"
)]

use core::fmt::Write;

use campfire_codec::FlatFields;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A table of an app's samples of its vitals, for a person to read: a row for each vital, by its
/// path through the sample's sections, and a column for each of the `shown` latest samples of
/// the `held` the app's ring holds, oldest first, each headed by how many samples it is before
/// the latest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VitalsTable {
    pub text: String,
    pub shown: u32,
    pub held: u32,
}

impl VitalsTable {
    /// The table of `samples`, oldest first, of the `held` the ring holds. A vital one sample
    /// lacks, as a section that is none there, is blank in its column, and a value that is none
    /// is `-`.
    pub fn new(samples: &[FlatFields], held: u32) -> Self {
        let shown = u32::try_from(samples.len()).expect("a ring of a minute");
        assert!(shown <= held, "a table shows only samples the ring holds");
        let mut paths: Vec<&str> = Vec::new();
        for leaf in samples.iter().flatten() {
            if !paths.contains(&leaf.path.as_str()) {
                paths.push(&leaf.path);
            }
        }
        let header: Vec<String> = (0..samples.len())
            .rev()
            .map(|before| match before {
                0 => "0".to_owned(),
                before => format!("-{before}"),
            })
            .collect();
        let cells: Vec<Vec<&str>> = paths
            .iter()
            .map(|path| {
                samples
                    .iter()
                    .map(|sample| {
                        sample
                            .iter()
                            .find(|leaf| leaf.path == *path)
                            .map_or("", |leaf| leaf.text.as_deref().unwrap_or("-"))
                    })
                    .collect()
            })
            .collect();
        let name = "vital";
        let name_width = paths
            .iter()
            .map(|path| path.len())
            .fold(name.len(), usize::max);
        let widths: Vec<usize> = (0..samples.len())
            .map(|column| {
                cells
                    .iter()
                    .map(|row| row[column].len())
                    .fold(header[column].len(), usize::max)
            })
            .collect();
        let mut text = String::new();
        if !samples.is_empty() {
            Self::row(
                &mut text,
                name,
                name_width,
                header.iter().map(String::as_str),
                &widths,
            );
            for (path, row) in paths.iter().zip(&cells) {
                Self::row(&mut text, path, name_width, row.iter().copied(), &widths);
            }
        }
        Self { text, shown, held }
    }

    /// A line of the table: `name` left in its column, each cell right in its own.
    fn row<'a>(
        text: &mut String,
        name: &str,
        name_width: usize,
        cells: impl Iterator<Item = &'a str>,
        widths: &[usize],
    ) {
        write!(text, "{name:<name_width$}").expect("a string writes");
        for (cell, width) in cells.zip(widths) {
            write!(text, "  {cell:>width$}").expect("a string writes");
        }
        let end = text.trim_end().len();
        text.truncate(end);
        text.push('\n');
    }
}
