//! The workspace's structural rules (02-engine-core.md, Structural rules): each test reads the
//! workspace's sources, manifests, `clippy.toml` or design documents, and fails on what breaks a
//! rule, beside a test of its own check on samples that break it. Each module is a test's, gated at
//! its declaration, as the rules read a gate there.

#[cfg(test)]
mod allowlist;
#[cfg(test)]
mod bans;
#[cfg(test)]
mod books;
#[cfg(test)]
mod capabilities;
#[cfg(test)]
mod cfg_condition;
#[cfg(test)]
mod citations;
#[cfg(test)]
mod cycles;
#[cfg(test)]
mod dev_dependencies;
#[cfg(test)]
mod errors;
#[cfg(test)]
mod every_rule;
#[cfg(test)]
mod examined;
#[cfg(test)]
mod file_findings;
#[cfg(test)]
mod gated_items;
#[cfg(test)]
mod layers;
#[cfg(test)]
mod locals;
#[cfg(test)]
mod manifest;
#[cfg(test)]
mod manifests;
#[cfg(test)]
mod named_crates;
#[cfg(test)]
mod named_path;
#[cfg(test)]
mod nextest_filters;
#[cfg(test)]
mod parsed_code;
#[cfg(test)]
mod patches;
#[cfg(test)]
mod platform;
#[cfg(test)]
mod re_exports;
#[cfg(test)]
mod replicon_importers;
#[cfg(test)]
mod source_file;
#[cfg(test)]
mod source_files;
#[cfg(test)]
mod suffixes;
#[cfg(test)]
mod test_homes;
#[cfg(test)]
mod test_modules;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod trait_defaults;
#[cfg(test)]
mod type_names;
#[cfg(test)]
mod workspace;
#[cfg(test)]
mod world;
#[cfg(test)]
mod wrapped_name;
