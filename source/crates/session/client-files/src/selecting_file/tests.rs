use campfire_codec::Toml;
use campfire_values::FilterData;

use super::*;

#[test]
fn a_selecting_file_gives_its_filters_by_tags_alone() {
    let text = r#"
        army = "all:!structure:!dozer"
        workers = "all:dozer"
        bases = ["all:command_center", "all:structure"]
    "#;
    let file: SelectingFile = Toml::parse(text).unwrap();
    let filter = |file: &Option<TagFilterData>| file.as_ref().map(|f| f.filter().to_string());
    assert_eq!(filter(&file.army).as_deref(), Some("all:!structure:!dozer"));
    assert_eq!(filter(&file.workers).as_deref(), Some("all:dozer"));
    assert_eq!((file.aircraft.as_ref(), file.heroes.as_ref()), (None, None));
    let bases: Vec<&FilterData> = file.bases.iter().map(TagFilterData::filter).collect();
    assert_eq!(
        bases.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["all:command_center", "all:structure"]
    );
    // It writes as it reads, and the fields it leaves out stay out.
    let written = Toml::write(&file);
    assert_eq!(Toml::parse::<SelectingFile>(&written).unwrap(), file);
    assert!(!written.contains("aircraft") && !written.contains("heroes"));
    assert_eq!(
        Toml::parse::<SelectingFile>("").unwrap(),
        SelectingFile::default()
    );
    // A filter of relations other than all, or an unknown field, fails to read.
    let refusal = |text: &str| {
        Toml::parse::<SelectingFile>(text)
            .unwrap_err()
            .message()
            .to_owned()
    };
    assert_eq!(
        refusal(r#"army = "enemies:tank""#),
        "filter enemies:tank selects by tags alone, its relations all"
    );
    let unknown = refusal("navy = \"all:ship\"");
    assert!(unknown.starts_with("unknown field `navy`"), "{unknown}");
}
