use super::*;

#[test]
fn a_value_is_read_as_a_listed_name_in_either_case_and_none_names_nothing() {
    let text = IniText::of(b"Kind = b\nKind = c\nKind\nName = none\nName = X\nPair = a B\n");
    let lines = text.lines();
    let lines: Vec<IniLine<'_>> = lines.iter().collect();
    let names = [("a", 1), ("B", 2)];
    // A name of either case is the one listed; another is not, by its line; a line of no
    // value has none to list.
    assert_eq!(lines[0].listed(&names), Ok(2));
    assert_eq!(
        lines[1].listed(&names),
        Err(IniError::NotListed { line: 2 })
    );
    assert_eq!(lines[2].listed(&names), Err(IniError::NoValue { line: 3 }));
    // Where the import tells only some names apart, another is the rest's, and a line of no
    // value fails still.
    assert_eq!(lines[0].listed_or(&names, 9), Ok(2));
    assert_eq!(lines[1].listed_or(&names, 9), Ok(9));
    assert_eq!(
        lines[2].listed_or(&names, 9),
        Err(IniError::NoValue { line: 3 })
    );
    // A later token is listed as the value is.
    assert_eq!(lines[5].listed_at(1, &names), Ok(1));
    assert_eq!(lines[5].listed_at(2, &names), Ok(2));
    assert_eq!(
        lines[5].listed_at(3, &names),
        Err(IniError::NoValue { line: 6 })
    );
    // `NONE` names nothing, in either case, and any other value itself.
    assert_eq!(lines[3].named(), Ok(None));
    assert_eq!(lines[4].named(), Ok(Some("X")));
    assert_eq!(lines[2].named(), Err(IniError::NoValue { line: 3 }));
}

#[test]
fn a_line_splits_at_equals_and_blanks_and_ends_at_a_comment() {
    let text = IniText::of(
        b"; a comment\r\nTerrain Sand\r\n  Texture=Sand.tga ; its file\r\n\tEnd\r\n\r\n=\n",
    );
    let lines = text.lines();
    let lines: Vec<(usize, &[&str], &str)> = lines
        .iter()
        .map(|line| (line.number, line.tokens, line.word()))
        .collect();
    assert_eq!(
        lines,
        [
            (2, &["Terrain", "Sand"][..], "terrain"),
            (3, &["Texture", "Sand.tga"], "texture"),
            (4, &["End"], "end"),
        ]
    );
    // A number's longest prefix, the rest ignored, as the game's scanners read it: Zero
    // Hour's own `GeometryHeight = 40v.0` is 40.
    let number = |token: &str| IniText::of(format!("Field = {token}\n").as_bytes());
    let real = |token: &str| number(token).lines().iter().next().unwrap().real().ok();
    let int = |token: &str| number(token).lines().iter().next().unwrap().int().ok();
    assert_eq!(real("40v.0"), Some(40.0));
    assert_eq!(real("-2.5e1x"), Some(-25.0));
    assert_eq!(real(".5."), Some(0.5));
    assert_eq!(real("3.e"), Some(3.0));
    assert_eq!(real("+1e+2"), Some(100.0));
    assert_eq!(real("inf"), Some(f32::INFINITY));
    assert_eq!(real("v40"), None);
    assert_eq!(real("-."), None);
    assert_eq!(int("12ab"), Some(12));
    assert_eq!(int("-7.5"), Some(-7));
    assert_eq!(int("x1"), None);
    // A coordinate's labels and values, cut at `:` too, the labels of either case.
    let coord = |text: &str| {
        let text = IniText::of(format!("Point = {text}\n").as_bytes());
        text.lines().iter().next().unwrap().coord(["X", "Y", "Z"])
    };
    assert_eq!(coord("X:-18.0  Y:  35.0   Z:0.0"), Ok([-18.0, 35.0, 0.0]));
    assert_eq!(coord("x: 60 y:35 z : 1.5"), Ok([60.0, 35.0, 1.5]));
    assert_eq!(coord("X:1 Z:2 Y:3"), Err(IniError::Coord { line: 1 }));
    assert_eq!(coord("X:1 Y:2"), Err(IniError::Coord { line: 1 }));
    // A color of whole numbers, its alpha 255 when the line gives none; a channel past 255 or below
    // 0 is out of range, and one out of its place no color.
    let color = |text: &str| {
        let text = IniText::of(format!("Color = {text}\n").as_bytes());
        text.lines().iter().next().unwrap().color_int()
    };
    assert_eq!(color("R:0 G:21 B:126 A:160"), Ok([0, 21, 126, 160]));
    assert_eq!(color("R:207 G:195 B:2"), Ok([207, 195, 2, 255]));
    assert_eq!(color("R:256 G:0 B:0"), Err(IniError::Range { line: 1 }));
    assert_eq!(color("R:0 G:0 B:0 A:-1"), Err(IniError::Range { line: 1 }));
    assert_eq!(color("G:0 R:0 B:0"), Err(IniError::Coord { line: 1 }));
    // Names by label alike, each name of its case.
    let names = |text: &str| {
        let text = IniText::of(format!("FactionOCL = {text}\n").as_bytes());
        let lines = text.lines();
        let line = lines.iter().next().unwrap();
        let names = line.names_by(["Faction", "OCL"]);
        names.map(|names| names.map(str::to_owned))
    };
    let pad = ["America", "OCL_Pad"].map(str::to_owned);
    assert_eq!(names("Faction:America OCL:OCL_Pad"), Ok(pad.clone()));
    assert_eq!(names("faction: America ocl :OCL_Pad"), Ok(pad));
    assert_eq!(
        names("OCL:OCL_Pad Faction:America"),
        Err(IniError::Coord { line: 1 })
    );
    // A byte past ASCII is one char of Latin-1.
    let latin = IniText::of(b"Name = \xe9t\xe9");
    assert_eq!(
        latin.lines().iter().next().unwrap().tokens,
        ["Name", "\u{e9}t\u{e9}"]
    );
}

#[test]
fn a_files_blocks_end_at_their_end_and_hold_its_kinds_alone() {
    let text = IniText::of(b"Weapon Gun\n  Damage = 5\nEnd\nArmor Plate\nEnd\n");
    let lines = text.lines();
    let kinds = |kinds| {
        lines
            .blocks(kinds)
            .map(|block| block.map(|block| (block.head.word(), block.fields.len())))
            .collect::<Vec<_>>()
    };
    // Of any kind, both blocks, the weapon's one field; of the weapon's kind alone, the
    // armor's first line is an error.
    assert_eq!(
        kinds(BlockKinds::Any),
        [Ok(("weapon", 1)), Ok(("armor", 0))]
    );
    assert_eq!(
        kinds(BlockKinds::One("weapon")),
        [Ok(("weapon", 1)), Err(IniError::NotBlock { line: 4 })]
    );
    let name = |bytes: &[u8]| {
        let text = IniText::of(bytes);
        let lines = text.lines();
        let block = lines.blocks(BlockKinds::Any).next().unwrap().unwrap();
        block.name().map(str::to_owned)
    };
    assert_eq!(name(b"Weapon Gun\nEnd\n"), Ok("Gun".to_owned()));
    assert_eq!(name(b"GameData\nEnd\n"), Err(IniError::NoName { line: 1 }));
}

/// A nugget as a test reads it: its head word, and its fields' words.
type Nugget = (String, Vec<String>);

/// A list as a test reads it: its name, and its nuggets.
type Listed = (String, Vec<Nugget>);

#[test]
fn a_file_of_lists_gives_each_list_its_nuggets_and_an_inner_blocks_fields_to_its_nugget() {
    let decal = |line: &IniLine<'_>| line.word() == "decal" && line.tokens.len() == 1;
    let read = |text: &str| -> Result<Vec<Listed>, IniError> {
        let text = IniText::of(text.as_bytes());
        let lines = text.lines();
        let lists = lines.lists("fxlist", decal).map(|list| {
            let IniList { name, nuggets } = list?;
            let fields = |block: &IniBlock<'_>| {
                let words = block.fields.iter().map(|line| line.word().to_owned());
                (block.head.word().to_owned(), words.collect())
            };
            Ok((name.to_owned(), nuggets.iter().map(fields).collect()))
        });
        lists.collect()
    };
    // A list of two nuggets, the second with a block of its own, whose head and `End` go and
    // whose field stays the nugget's; then a list of none. A `Decal` with a value is a field.
    let text = "FXList Boom\n  Sound\n    Name = Bang\n  End\n  Payload\n    Count = 2\n    \
                Decal\n      Texture = Mark\n    End\n    Decal = Mark\n  End\nEnd\n\
                FXList Quiet\nEnd\n";
    let owned = |words: &[&str]| {
        words
            .iter()
            .map(|&word| word.to_owned())
            .collect::<Vec<_>>()
    };
    let boom = vec![
        ("sound".to_owned(), owned(&["name"])),
        ("payload".to_owned(), owned(&["count", "texture", "decal"])),
    ];
    let lists = vec![("Boom".to_owned(), boom), ("Quiet".to_owned(), Vec::new())];
    assert_eq!(read(text), Ok(lists));
    // An `End` and another line outside a list, a head of no name, and a list the file ends
    // inside, each by its line.
    for (text, error) in [
        ("End\n", IniError::StrayEnd { line: 1 }),
        ("FXList A\nEnd\nEnd\n", IniError::StrayEnd { line: 3 }),
        ("FXList A\nEnd\nSound\n", IniError::NotBlock { line: 3 }),
        (
            "ObjectCreationList A\nEnd\n",
            IniError::NotBlock { line: 1 },
        ),
        ("\nFXList\nEnd\n", IniError::NoName { line: 2 }),
        ("FXList A\n  Sound\n  End\n", IniError::Unclosed),
        (
            "FXList A\n  Sound\n    Decal\n    End\nEnd\n",
            IniError::Unclosed,
        ),
    ] {
        assert_eq!(read(text), Err(error), "{text:?}");
    }
}

#[test]
fn one_byte_text_is_each_byte_as_the_character_of_its_code() {
    assert_eq!(latin_1::text(&[0x41, 0xE9]), "Aé");
    assert_eq!(latin_1::text(&[]), "");
    assert_eq!(latin_1::text(&[0xFF, 0x7F]), "ÿ\u{7f}");
    // A file's text is read so: a byte past ASCII is one character, and splits no token.
    let text = IniText::of(b"Name = Caf\xE9\n");
    assert_eq!(text.lines().iter().next().unwrap().value(), Ok("Café"));
}
