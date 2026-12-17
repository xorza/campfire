use super::*;
use crate::zero_hour::format::ini::control_bar_scheme_ini::samples::CONTROL_BAR_SCHEMES;

#[test]
fn a_scheme_gives_its_side_clock_windows_and_parts_and_a_later_block_starts_it_again() {
    let mut ini = ControlBarSchemeIni::default();
    ini.read(CONTROL_BAR_SCHEMES.as_bytes()).unwrap();
    let part = |position, size, image: &str, layer| SchemePart {
        position,
        size,
        image: Some(image.to_owned()),
        layer,
    };
    let options = SchemeLook {
        enabled: Some("SAOptions".to_owned()),
        disabled: None,
        hilite: Some("SAOptionsH".to_owned()),
        upper_left: Some([184, 490]),
        lower_right: Some([220, 514]),
    };
    let right_hud = SchemeLook {
        enabled: Some("SAOptions".to_owned()),
        ..SchemeLook::default()
    };
    let america = ControlBarScheme {
        name: "America8x6".to_owned(),
        side: Some("America".to_owned()),
        resolution: [800, 600],
        clock: [0, 0, 0, 160],
        parts: vec![
            part([0, 408], [800, 191], "InGameUIAmericaBase", 4),
            part([0, 400], [800, 8], "SAFront", 1),
            part([10, 20], [30, 40], "SAOptionsH", 9),
        ],
        windows: BTreeMap::from([
            (SchemeWindow::Options, options),
            (SchemeWindow::RightHud, right_hud),
        ]),
    };
    let observer = ControlBarScheme {
        side: Some("Observer".to_owned()),
        resolution: [800, 600],
        ..ControlBarScheme::named("Observer8x6")
    };
    assert_eq!(ini.schemes().collect::<Vec<_>>(), [&america, &observer]);
    // A part's layer past the six draws at the top, as `addImage` moves it.
    let layers: Vec<i32> = america.parts.iter().map(SchemePart::drawn_layer).collect();
    assert_eq!(layers, [4, 1, 0]);
    // A side's scheme of either case; a side of none takes `Default`, and of no `Default`, none.
    assert_eq!(ini.of_side("AMERICA"), Some(&america));
    assert_eq!(ini.of_side("China"), None);
    // Of two schemes of a side, the wider's; of one width, the first's by name.
    let mut wide = ControlBarSchemeIni::default();
    let text = "ControlBarScheme B\n Side S\n ScreenCreationRes X:1024 Y:768\nEnd\n\
                ControlBarScheme A\n Side S\n ScreenCreationRes X:800 Y:600\nEnd\n\
                ControlBarScheme C\n Side S\n ScreenCreationRes X:1024 Y:768\nEnd\n\
                ControlBarScheme Default\nEnd\n";
    wide.read(text.as_bytes()).unwrap();
    assert_eq!(
        wide.of_side("s").map(|scheme| scheme.name.as_str()),
        Some("B")
    );
    assert_eq!(
        wide.of_side("China").map(|scheme| scheme.name.as_str()),
        Some("Default")
    );
    // A later block of the name, of another case, sets no clock, so its clock is the default.
    ini.read(b"ControlBarScheme AMERICA8x6\n Side China\nEnd\nControlBarScheme GLA8x6\nEnd\n")
        .unwrap();
    let china = ControlBarScheme {
        side: Some("China".to_owned()),
        ..ControlBarScheme::named("AMERICA8x6")
    };
    assert_eq!(china.clock, DEFAULT_CLOCK);
    assert_eq!(
        ini.schemes().collect::<Vec<_>>(),
        [&china, &ControlBarScheme::named("GLA8x6"), &observer]
    );
    let refused = |text: &str| ControlBarSchemeIni::default().read(text.as_bytes());
    assert_eq!(refused("End\n"), Err(IniError::StrayEnd { line: 1 }));
    assert_eq!(
        refused("Side America\n"),
        Err(IniError::NotBlock { line: 1 })
    );
    assert_eq!(
        refused("ControlBarScheme A\n ImagePart\n End\n"),
        Err(IniError::Unclosed)
    );
    assert_eq!(
        refused("ControlBarScheme A\n AnimatingPart\n  ImagePart\n  End\n End\n"),
        Err(IniError::Unclosed)
    );
    assert_eq!(
        refused("ControlBarScheme A\n OptionsUL X:1\nEnd\n"),
        Err(IniError::Coord { line: 2 })
    );
}
