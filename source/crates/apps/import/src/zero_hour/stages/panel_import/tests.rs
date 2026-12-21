use campfire_values::PackagePath;

use super::*;
use crate::zero_hour::format::csf::string_table::samples::csf;
use crate::zero_hour::samples::text_id;
use crate::zero_hour::types::text_pattern::TextPattern;

/// The labels of the buttons: the dozer's marks `d`, the sell's `s`, the stop's a digit, and the
/// guard's nothing; and the dozer's description.
fn strings() -> StringTable {
    StringTable::read(&csf(&[
        ("CONTROLBAR:Dozer", &[("&Dozer", None)]),
        ("CONTROLBAR:TipDozer", &[("Builds\nRepairs", None)]),
        ("CONTROLBAR:Sell", &[("&Sell", None)]),
        ("CONTROLBAR:Stop", &[("Stop &1", None)]),
        ("CONTROLBAR:Guard", &[("Guard", None)]),
    ]))
    .unwrap()
}

/// The buttons `losses` holds and why, which a panel writes no other loss to.
fn causes(losses: LossLog) -> Vec<(String, PanelDropCause)> {
    let panel = |loss| match loss {
        ImportLoss::Panel(dropped) => (dropped.name, dropped.cause),
        other => panic!("a panel drops buttons alone, not {other:?}"),
    };
    losses.finish().into_iter().map(panel).collect()
}

fn button(command: ButtonCommand, label: &str, image: Option<&str>) -> CommandButton {
    CommandButton {
        command,
        label: Some(label.to_owned()),
        image: image.map(str::to_owned),
        ..CommandButton::default()
    }
}

#[test]
fn a_set_places_its_converted_buttons_and_commands_with_their_images_and_keys() {
    let strings = strings();
    let center = TypeName::named("americacommandcenter");
    let dozer = DeclaredName::new("train_americavehicledozer").unwrap();
    let mut buttons = PanelButtons::default();
    let mut losses = LossLog::default();
    let mut place = |at: u8, name: &str, button: &CommandButton, action: Option<&DeclaredName>| {
        let action = action.cloned();
        buttons.place(&mut losses, &strings, &center, (at, name), button, action);
    };
    let train = CommandButton {
        description: Some("CONTROLBAR:TipDozer".to_owned()),
        ..button(
            ButtonCommand::UnitBuild,
            "CONTROLBAR:Dozer",
            Some("SACDozer"),
        )
    };
    let sell = CommandButton {
        description: Some("CONTROLBAR:TipLost".to_owned()),
        ..button(ButtonCommand::Sell, "CONTROLBAR:Sell", Some("SSSell2"))
    };
    let stop = button(ButtonCommand::Stop, "CONTROLBAR:Stop", Some("Turned"));
    let follow = button(ButtonCommand::Other, "CONTROLBAR:Guard", None);
    let guard = button(ButtonCommand::Guard, "CONTROLBAR:Guard", None);
    let guard_air = button(
        ButtonCommand::GuardFlyingUnitsOnly,
        "CONTROLBAR:Guard",
        None,
    );
    // The dozer's train at 1, described, the sell at 14, of a description the table lacks, the
    // stop at 13, a command at 2 the engine holds no order for, a dozer's train again past 14, a
    // train the import dropped at 3, and the guards of every target and of aircraft at 4 and 5.
    place(1, "Command_ConstructAmericaDozer", &train, Some(&dozer));
    place(14, "Command_Sell", &sell, None);
    place(13, "Command_Stop", &stop, None);
    place(2, "Command_Follow", &follow, None);
    place(15, "Command_ConstructAmericaDozer", &train, Some(&dozer));
    place(3, "Command_ConstructGhost", &train, None);
    place(4, "Command_Guard", &guard, None);
    place(5, "Command_GuardFlyingUnitsOnly", &guard_air, None);
    let at = |place: u8, button| PanelPlace {
        place: NonZeroU8::new(place).unwrap(),
        button,
    };
    assert_eq!(
        buttons.places[&center],
        [
            at(1, PanelButton::Action(dozer.clone())),
            at(14, PanelButton::Command(PanelCommand::Sell)),
            at(13, PanelButton::Command(PanelCommand::Stop)),
            at(4, PanelButton::Command(PanelCommand::Guard)),
            at(5, PanelButton::Command(PanelCommand::GuardAir)),
        ]
    );
    // The dozer's face, its key the letter after its `&`, and the stop's a digit's; the sell's
    // description is lost, once.
    assert_eq!(
        buttons.actions[&dozer],
        ButtonFace {
            button: "Command_ConstructAmericaDozer".to_owned(),
            image: Some("SACDozer".to_owned()),
            key: Some(Key::KeyD),
            cursor: None,
            description: Some("Builds\nRepairs".to_owned()),
        }
    );
    assert_eq!(buttons.commands[&PanelCommand::Stop].key, Some(Key::Digit1));
    assert_eq!(buttons.commands[&PanelCommand::Sell].description, None);
    assert_eq!(
        causes(losses),
        [
            ("Command_Sell".to_owned(), PanelDropCause::NoDescription),
            ("Command_Follow".to_owned(), PanelDropCause::Command),
            (
                "Command_ConstructAmericaDozer".to_owned(),
                PanelDropCause::Place
            ),
        ]
    );

    // The images: the dozer's of its atlas, the sell's of a texture no archive holds, the stop's
    // turned; each converted once; and the three levels' chevrons of the atlas.
    let mut images = MappedImageIni::default();
    images
        .read(
            b"MappedImage SACDozer\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:63 Top:301 Right:123 Bottom:349\nEnd\n\
              MappedImage SSSell2\n Texture = Lost.tga\n Coords = Left:1 Top:1 Right:9 Bottom:9\nEnd\n\
              MappedImage Turned\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:0 Top:0 Right:9 Bottom:9\n Status = ROTATED_90_CLOCKWISE\nEnd\n\
              MappedImage SCVETER1\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:0 Top:0 Right:16 Bottom:16\nEnd\n\
              MappedImage SCVETER2\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:16 Top:0 Right:32 Bottom:16\nEnd\n\
              MappedImage SCVETER3\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:32 Top:0 Right:48 Bottom:16\nEnd\n\
              MappedImage PowerPointG\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:0 Top:20 Right:6 Bottom:26\nEnd\n\
              MappedImage PowerPointY\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:6 Top:20 Right:12 Bottom:26\nEnd\n\
              MappedImage PowerPointR\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:12 Top:20 Right:18 Bottom:26\nEnd\n\
              MappedImage PowerBarSlider\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:18 Top:20 Right:29 Bottom:26\nEnd\n",
        )
        .unwrap();
    let atlas = ArchivePath::of("art\\textures\\sauserinterface512_005.tga");
    let texture = |name: &str| (name == "SAUserInterface512_005.tga").then(|| atlas.clone());
    let mut losses = LossLog::default();
    let panel = PanelImport::of(&buttons, &images, texture, &mut losses).unwrap();
    assert_eq!(
        panel.actions[&dozer],
        ButtonLook {
            icon: Some(PanelIcon {
                texture: game_path::texture(&atlas).unwrap(),
                rect: PixelRect::new(63, 301, 123, 349).unwrap(),
            }),
            key: Some(Key::KeyD),
            description: TextId::new("tip-action-train-americavehicledozer"),
        }
    );
    assert_eq!(
        panel.texts,
        ModeTexts::from([(
            text_id("tip-action-train-americavehicledozer"),
            TextPattern::from("Builds\nRepairs")
        )])
    );
    let sold = &panel.grid.commands[&PanelCommand::Sell];
    assert_eq!((&sold.icon, sold.key), (&None, Some(Key::KeyS)));
    assert_eq!(panel.grid.commands[&PanelCommand::Stop].icon, None);
    assert_eq!(panel.textures, BTreeSet::from([atlas.clone()]));
    let level = |left| PanelIcon {
        texture: game_path::texture(&atlas).unwrap(),
        rect: PixelRect::new(left, 0, left + 16, 16).unwrap(),
    };
    assert_eq!(panel.level_icons, [level(0), level(16), level(32)]);
    // The power bar's tiles of power enough, near and short, 6 px each, and its needle of 11.
    let power = |left, right| PanelIcon {
        texture: game_path::texture(&atlas).unwrap(),
        rect: PixelRect::new(left, 20, right, 26).unwrap(),
    };
    assert_eq!(
        panel.power_icons,
        [power(0, 6), power(6, 12), power(12, 18), power(18, 29)]
    );
    // The game's grid: 7 columns of 2, down each column.
    let grid = &panel.grid;
    assert_eq!(
        (grid.columns.get(), grid.rows.get(), grid.order),
        (7, 2, PlaceOrder::Columns)
    );
    // The guards' label gives no key, and they name no image.
    let lost = |name: &str, cause| (name.to_owned(), cause);
    assert_eq!(
        causes(losses),
        [
            lost("Command_Sell", PanelDropCause::NoTexture),
            lost("Command_Stop", PanelDropCause::Rotated),
            lost("Command_Guard", PanelDropCause::NoKey),
            lost("Command_Guard", PanelDropCause::NoImage),
            lost("Command_GuardFlyingUnitsOnly", PanelDropCause::NoKey),
            lost("Command_GuardFlyingUnitsOnly", PanelDropCause::NoImage),
        ]
    );
}

#[test]
fn an_action_s_cursor_takes_the_radius_of_the_power_its_button_s_cursor_sizes_by() {
    // Five casts of the center: a bomb of a power's cursor, of the radius 170; a scan of the same
    // power but a weapon's cursor; a drop of a power's cursor of a power of no radius; a strike of
    // one whose radius is past what a number holds; and a hack of a power no file defines. Each
    // cursor keeps its type.
    let strings = strings();
    let center = TypeName::named("americacommandcenter");
    let mut buttons = PanelButtons::default();
    let mut losses = LossLog::default();
    let cast = |power: &str, cursor| CommandButton {
        power: Some(power.to_owned()),
        cursor: Some(cursor),
        ..button(ButtonCommand::SpecialPower, "CONTROLBAR:Dozer", None)
    };
    let daisy = RadiusCursorType::DaisyCutter;
    let action = |name: &str| DeclaredName::new(name).unwrap();
    let casts = [
        ("Bomb", cast("Bomb", daisy)),
        ("Scan", cast("Bomb", RadiusCursorType::AttackScatterArea)),
        ("Drop", cast("Drop", RadiusCursorType::Paradrop)),
        ("Strike", cast("Strike", RadiusCursorType::A10Strike)),
        ("Hack", cast("Hack", RadiusCursorType::Radar)),
    ];
    for (at, (name, button)) in (1..).zip(&casts) {
        let made = Some(action(&name.to_lowercase()));
        buttons.place(&mut losses, &strings, &center, (at, name), button, made);
    }
    let mut powers = SpecialPowerIni::default();
    powers
        .read(
            b"SpecialPower Bomb
 RadiusCursorRadius = 170
End
              SpecialPower Drop
End
              SpecialPower Strike
 RadiusCursorRadius = 1e30
End
",
        )
        .unwrap();
    let mut losses = LossLog::default();
    let cursors = buttons.cursors(&powers, &mut losses);
    let radius = Distance::new(Num::int(170)).unwrap();
    let bomb = PowerCursor {
        kind: daisy,
        radius,
    };
    assert_eq!(cursors, BTreeMap::from([(action("bomb"), bomb)]));
    assert_eq!(
        causes(losses),
        [("Strike".to_owned(), PanelDropCause::CursorRadius)]
    );
}

#[test]
fn a_decal_draws_its_texture_by_its_alpha_to_its_owner_and_drops_the_rest() {
    // The game's guard: its `.tga` found, of its color and its opacity throbbing each second.
    let guard = IniDecal {
        texture: "SCCGuard".to_owned(),
        opacity: [0.5, 1.0],
        color: [240, 240, 240, 255],
        ..IniDecal::new()
    };
    let found =
        |name: &str| (name == "SCCGuard.tga").then(|| ArchivePath::of("art/textures/sccguard.tga"));
    // Each decal read into a panel of its own: what it draws, and what it loses.
    let read = |decal: &IniDecal| {
        let mut panel = PanelImport::default();
        let mut losses = LossLog::default();
        let drawn = panel.decal(decal, "guard", found, &mut losses).unwrap();
        (drawn, losses.finish(), panel.textures)
    };
    let drawn = RadiusDecal::new(RadiusDecalFields {
        texture: PackagePath::parse("client/textures/art/textures/sccguard.ktx2").unwrap(),
        color: Some([240, 240, 240]),
        opacity: [Num::HALF, Num::ONE],
        throb_ms: NonZeroU32::new(1000).unwrap(),
    })
    .unwrap();
    // The panel writes the found texture.
    let sccguard = BTreeSet::from([ArchivePath::of("art/textures/sccguard.tga")]);
    assert_eq!(read(&guard), (Some(drawn), Vec::new(), sccguard));
    // One of no texture draws none, and loses nothing.
    assert_eq!(read(&IniDecal::new()), (None, Vec::new(), BTreeSet::new()));
    // One of another style, seen by every player, of no throb, or of an opacity past 1 is lost
    // as a decal, and one of a texture no archive holds as its texture.
    let dropped = || {
        vec![ImportLoss::from(Dropped::of(
            "guard",
            EffectDropCause::Decal,
        ))]
    };
    let lost = [
        IniDecal {
            style: DecalStyle::Other,
            ..guard.clone()
        },
        IniDecal {
            seen: DecalSeen::All,
            ..guard.clone()
        },
        IniDecal {
            throb_ms: 0.0,
            ..guard.clone()
        },
        IniDecal {
            opacity: [0.5, 1.5],
            ..guard.clone()
        },
    ];
    for decal in &lost {
        assert_eq!(read(decal), (None, dropped(), BTreeSet::new()));
    }
    let gone = IniDecal {
        texture: "SCCGone".to_owned(),
        ..guard
    };
    let texture = vec![ImportLoss::Texture("SCCGone.tga".to_owned())];
    assert_eq!(read(&gone), (None, texture, BTreeSet::new()));
}

#[test]
fn a_button_s_clock_is_of_the_first_scheme_s_color_and_another_scheme_s_is_lost() {
    // Of no scheme, the game's default; of America's 160 and GLA's 120, America's, GLA's lost; of
    // China's alone, which sets none, the default too.
    let clock = |text: &str| {
        let mut schemes = ControlBarSchemeIni::default();
        schemes.read(text.as_bytes()).unwrap();
        let mut losses = LossLog::default();
        let clock = PanelImport::clock(&schemes, &mut losses);
        (clock, causes(losses))
    };
    assert_eq!(clock(""), (DEFAULT_CLOCK, Vec::new()));
    let two = "ControlBarScheme America8x6\n BuildUpClockColor R:0 G:0 B:0 A:160\nEnd\n\
               ControlBarScheme GLA8x6\n BuildUpClockColor R:0 G:0 B:0 A:120\nEnd\n";
    assert_eq!(
        clock(two),
        (
            [0, 0, 0, 160],
            vec![("GLA8x6".to_owned(), PanelDropCause::ClockBySide)]
        )
    );
    assert_eq!(
        clock("ControlBarScheme China8x6\nEnd\n"),
        ([0, 0, 0, 100], Vec::new())
    );
}

#[test]
fn a_disabled_unit_s_icon_loops_its_animation_s_images_and_drops_another_mode_or_count() {
    // Disabled loops two images of the atlas, a frame each 66 ms; a mode of ping-pong, a count
    // that is not its images', no animation at all, and an image of no mapped image each give
    // none, with their causes.
    let mut images = MappedImageIni::default();
    images
        .read(
            b"MappedImage SCPLightning000\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:0 Top:0 Right:16 Bottom:24\nEnd\n\
              MappedImage SCPLightning001\n Texture = SAUserInterface512_005.tga\n \
              Coords = Left:16 Top:0 Right:32 Bottom:24\nEnd\n",
        )
        .unwrap();
    let atlas = ArchivePath::of("art\\textures\\sauserinterface512_005.tga");
    let texture = |name: &str| (name == "SAUserInterface512_005.tga").then(|| atlas.clone());
    let found = |name: Option<&str>| PanelImport::found(&images, texture, name);
    let animation = |mode, count, images: &[&str]| IniAnimation {
        mode,
        delay_ms: 66,
        count,
        images: images.iter().map(|&name| name.to_owned()).collect(),
    };
    let lightning = ["SCPLightning000", "SCPLightning001"];
    let mut panel = PanelImport::default();
    let mut losses = LossLog::default();
    let looped = animation(Anim2dMode::Loop, 2, &lightning);
    let icon = panel
        .looped_icon(DISABLED_ANIMATION, Some(&looped), found, &mut losses)
        .unwrap();
    let frame = |left| PanelIcon {
        texture: game_path::texture(&atlas).unwrap(),
        rect: PixelRect::new(left, 0, left + 16, 24).unwrap(),
    };
    assert_eq!(icon, TagIcon::new(vec![frame(0), frame(16)], 66));
    assert!(icon.is_some());
    assert_eq!(panel.textures, BTreeSet::from([atlas.clone()]));
    assert_eq!(causes(losses), []);
    let mut losses = LossLog::default();
    for animation in [
        Some(animation(Anim2dMode::PingPong, 2, &lightning)),
        Some(animation(Anim2dMode::Loop, 3, &lightning)),
        None,
        Some(animation(Anim2dMode::Loop, 2, &["SCPLightning000", "Lost"])),
    ] {
        let icon = panel.looped_icon(DISABLED_ANIMATION, animation.as_ref(), found, &mut losses);
        assert_eq!(icon.unwrap(), None);
    }
    // The log holds each name and cause once, so the two of another mode and count are one.
    assert_eq!(
        causes(losses),
        [
            ("Disabled".to_owned(), PanelDropCause::Animation),
            ("Disabled".to_owned(), PanelDropCause::NoImage),
            ("Lost".to_owned(), PanelDropCause::NoImage),
        ]
    );
}

#[test]
fn a_transports_set_places_an_exit_at_each_of_its_places_and_its_evacuation() {
    // The Humvee's set places its exit at 4 to 8 and its evacuation at 9, as the game's does:
    // each exit place shows the next of its riders.
    let strings = strings();
    let humvee = TypeName::named("americavehiclehumvee");
    let mut buttons = PanelButtons::default();
    let mut losses = LossLog::default();
    let exit = button(
        ButtonCommand::ExitContainer,
        "CONTROLBAR:Exit",
        Some("SSEvacButton"),
    );
    let evacuate = button(
        ButtonCommand::Evacuate,
        "CONTROLBAR:Evacuate",
        Some("SSEvacButton"),
    );
    for place in 4..=8 {
        let placed = (place, "Command_TransportExit");
        buttons.place(&mut losses, &strings, &humvee, placed, &exit, None);
    }
    let placed = (9, "Command_Evacuate");
    buttons.place(&mut losses, &strings, &humvee, placed, &evacuate, None);
    let at = |place: u8, command| PanelPlace {
        place: NonZeroU8::new(place).unwrap(),
        button: PanelButton::Command(command),
    };
    let exits = (4..=8).map(|place| at(place, PanelCommand::Exit));
    let places: Vec<PanelPlace> = exits.chain([at(9, PanelCommand::Evacuate)]).collect();
    assert_eq!(buttons.places[&humvee], places);
    assert_eq!(
        buttons.commands[&PanelCommand::Evacuate].image.as_deref(),
        Some("SSEvacButton")
    );
    assert_eq!(causes(losses), []);
}

#[test]
fn an_upgrade_s_set_places_the_actions_its_buttons_made_and_its_commands() {
    // The Overlord's own set trains a bunker at 1; its bunker's set places that train at 1 again,
    // an exit at 2, the train of a Gattling its set made at 3, which its producer's buttons then
    // hold, and a train of no action at 4, which the panel leaves out, as its button's conversion
    // counted why; a set of that train alone is dropped whole.
    let strings = strings();
    let overlord = TypeName::named("chinatankoverlord");
    let bunker = DeclaredName::new("upgrade_bunker").unwrap();
    let tag = DeclaredName::new("upgrade_bunker_commandset").unwrap();
    let mut buttons = PanelButtons::default();
    let mut losses = LossLog::default();
    let train = button(ButtonCommand::UnitBuild, "CONTROLBAR:Dozer", None);
    let exit = button(ButtonCommand::ExitContainer, "CONTROLBAR:Exit", None);
    buttons.place(
        &mut losses,
        &strings,
        &overlord,
        (1, "Command_UpgradeBunker"),
        &train,
        Some(bunker.clone()),
    );
    let made = buttons.made_of(&overlord, "Command_UpgradeBunker");
    assert_eq!(made, Some(bunker.clone()));
    let gattling_train = DeclaredName::new("train_gattling").unwrap();
    let mut place = |at: u8, name: &str, button: &CommandButton, action| {
        buttons.upgraded_place(&mut losses, &strings, &overlord, (at, name), button, action)
    };
    let places = [
        place(1, "Command_UpgradeBunker", &train, made),
        place(2, "Command_TransportExit", &exit, None),
        place(3, "Command_Gattling", &train, Some(gattling_train.clone())),
        place(4, "Command_Lost", &train, None),
    ];
    let places = places.into_iter().flatten().collect();
    buttons.upgrade(&mut losses, &overlord, (tag.clone(), "BunkerSet"), places);
    assert_eq!(
        buttons.made_of(&overlord, "Command_Gattling"),
        Some(gattling_train.clone())
    );
    let placed = (1, "Command_Lost");
    let alone = buttons.upgraded_place(&mut losses, &strings, &overlord, placed, &train, None);
    let gattling = DeclaredName::new("upgrade_gattling_commandset").unwrap();
    buttons.upgrade(
        &mut losses,
        &overlord,
        (gattling, "GattlingSet"),
        alone.into_iter().collect(),
    );
    let at = |place: u8, button| PanelPlace {
        place: NonZeroU8::new(place).unwrap(),
        button,
    };
    let panel = vec![
        at(1, PanelButton::Action(bunker.clone())),
        at(2, PanelButton::Command(PanelCommand::Exit)),
        at(3, PanelButton::Action(gattling_train)),
    ];
    assert_eq!(
        buttons.upgraded[&overlord],
        [PanelUpgrade::new(tag, PanelPlaces::try_from(panel).unwrap()).unwrap()]
    );
    assert_eq!(
        buttons.places[&overlord],
        [at(1, PanelButton::Action(bunker))]
    );
    assert_eq!(
        causes(losses),
        [("GattlingSet".to_owned(), PanelDropCause::EmptySet)]
    );
}
