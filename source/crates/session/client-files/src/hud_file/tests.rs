use std::collections::BTreeMap;
use std::num::{NonZeroU8, NonZeroU16, NonZeroU32};

use campfire_codec::Toml;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::TextId;

use super::*;
use crate::hud_file::attack_mark::AttackMark;
use crate::hud_file::beacon_pulse::BeaconPulse;
use crate::hud_file::control_bar::{BarTexts, BarWindows, ShortcutBar, ShortcutButton};
use crate::hud_file::diplomacy_screen::{DiplomacyRow, PickTexts, StateText};
use crate::hud_file::panel_grid::{ButtonLook, GridCell};
use crate::hud_file::radar_mark::{RadarMark, RadarSpin};
use crate::hud_file::tag_icon::TagIcon;
use crate::keys_file::Key;
use crate::panel_place::PanelCommand;
use crate::pixel_rect::PixelRect;
use crate::radius_decal::RadiusDecalFields;

#[test]
fn a_hud_shows_every_unit_s_bars_and_hits_unless_its_file_says_otherwise() {
    let selected = HudFile {
        bars: ShownBars::Selected,
        hit_mark: HitMark::Ring,
        panel: PanelGrid::default(),
        progress: ButtonProgress::Bar,
        minimap: Minimap::default(),
        level_icons: Vec::new(),
        power_bar: None,
        tag_marks: Vec::new(),
        selection_flash: None,
        idle_workers: IdleWorkers::Hidden,
        control_bar: None,
        messages: None,
        captions: None,
        chat: None,
        diplomacy: None,
        promotion: None,
        guard_cursor: None,
    };
    assert_eq!(
        Toml::parse::<HudFile>("bars = \"selected\"").unwrap(),
        selected
    );
    // The idle workers' button shows when the file counts them, and a hidden one writes nothing.
    let counted = Toml::parse::<HudFile>("idle_workers = \"counted\"").unwrap();
    assert_eq!(counted.idle_workers, IdleWorkers::Counted);
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&counted)).unwrap(),
        counted
    );
    assert!(!Toml::write(&selected).contains("idle_workers"));
    // A clock of black at alpha 160, as Zero Hour's schemes give it; a bar writes nothing.
    let clocked = Toml::parse::<HudFile>("progress = { clock = [0, 0, 0, 160] }").unwrap();
    assert_eq!(clocked.progress, ButtonProgress::Clock([0, 0, 0, 160]));
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&clocked)).unwrap(),
        clocked
    );
    assert!(!Toml::write(&selected).contains("progress"));
    // A control bar of a layout for each faction and one for an observer, and America's shortcut
    // bar; none writes nothing.
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let names = |texts: &[&str]| texts.iter().map(|text| name(text)).collect::<Vec<_>>();
    let text = r#"
        [control_bar]
        choice = "faction"
        layouts = { america = "control_bar_america", china = "control_bar_china" }
        unpicked = "control_bar_observer"
        [control_bar.windows]
        panel = "command_window"
        places = ["button_command01", "button_command02"]
        queue = ["button_queue01"]
        site = "under_construction_window"
        site_text = "under_construction_desc"
        site_cancel = "button_cancel_construction"
        funds = "money_display"
        minimap = "left_hud"
        power_bar = "power_window"
        idle_workers = "button_idle_worker"
        perks = "button_general"
        beacon = "button_place_beacon"
        diplomacy = "popup_communicator"
        [control_bar.texts]
        funds = "control-bar-funds"
        site = "control-bar-site"
        [control_bar.shortcuts.america]
        layout = "shortcuts_us"
        root = "shortcuts"
        buttons = [{ button = "command1", frame = "parent1" }]
        actions = ["paradrop_power", "spy_drone_power"]
    "#;
    let barred = Toml::parse::<HudFile>(text).unwrap();
    let bar = ControlBar {
        choice: name("faction"),
        layouts: BTreeMap::from([
            (name("america"), name("control_bar_america")),
            (name("china"), name("control_bar_china")),
        ]),
        unpicked: name("control_bar_observer"),
        windows: BarWindows {
            panel: name("command_window"),
            places: names(&["button_command01", "button_command02"]),
            queue: names(&["button_queue01"]),
            site: name("under_construction_window"),
            site_text: name("under_construction_desc"),
            site_cancel: name("button_cancel_construction"),
            funds: name("money_display"),
            minimap: name("left_hud"),
            power_bar: name("power_window"),
            idle_workers: name("button_idle_worker"),
            perks: name("button_general"),
            beacon: name("button_place_beacon"),
            diplomacy: name("popup_communicator"),
        },
        texts: BarTexts {
            funds: TextId::new("control-bar-funds").unwrap(),
            site: TextId::new("control-bar-site").unwrap(),
        },
        shortcuts: BTreeMap::from([(
            name("america"),
            ShortcutBar {
                layout: name("shortcuts_us"),
                root: name("shortcuts"),
                buttons: vec![ShortcutButton {
                    button: name("command1"),
                    frame: name("parent1"),
                }],
                actions: names(&["paradrop_power", "spy_drone_power"]),
            },
        )]),
    };
    assert_eq!(barred.control_bar.as_ref(), Some(&bar));
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&barred)).unwrap(),
        barred
    );
    assert!(!Toml::write(&selected).contains("control_bar"));
    // A bar of no shortcut bar writes none.
    let mut plain = barred;
    plain.control_bar.as_mut().unwrap().shortcuts.clear();
    assert!(!Toml::write(&plain).contains("shortcuts"));
    assert_eq!(Toml::parse::<HudFile>(&Toml::write(&plain)).unwrap(), plain);
    // The chat's lines, the captions and the chat's entry; none writes nothing.
    let text = r#"
        [messages]
        at = [10, 10]
        points = 10
        most = 6
        life_ms = 75000
        fade_ms = 400
        [captions]
        at = ["0.25", "0.5"]
        points = 12
        color = [255, 255, 255, 255]
        lines = 4
        letters_per_min = 900
        delay_ms = 750
        blink_ms = 333
        fade_ms = 2533
        [chat]
        layout = "in_game_chat"
        entry = "text_entry_chat"
        label = "static_text_chat_type"
        everyone = "chat-everyone"
        allies = "chat-allies"
    "#;
    let chatty = Toml::parse::<HudFile>(text).unwrap();
    let count = |count: u8| NonZeroU8::new(count).unwrap();
    let lines = MessageLines {
        at: [10, 10],
        points: count(10),
        most: count(6),
        life_ms: 75000,
        fade_ms: 400,
    };
    assert_eq!(chatty.messages, Some(lines));
    let captions = CaptionLook {
        at: [Num::ONE / Num::int(4), Num::ONE / Num::int(2)],
        points: count(12),
        color: [255; 4],
        lines: count(4),
        letters_per_min: NonZeroU16::new(900).unwrap(),
        delay_ms: 750,
        blink_ms: NonZeroU32::new(333).unwrap(),
        fade_ms: 2533,
    };
    assert_eq!(chatty.captions, Some(captions));
    let entry = ChatEntry {
        layout: name("in_game_chat"),
        entry: name("text_entry_chat"),
        label: name("static_text_chat_type"),
        everyone: TextId::new("chat-everyone").unwrap(),
        allies: TextId::new("chat-allies").unwrap(),
    };
    assert_eq!(chatty.chat.as_ref(), Some(&entry));
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&chatty)).unwrap(),
        chatty
    );
    assert!(!Toml::write(&selected).contains("messages"));
    assert!(!Toml::write(&selected).contains("captions"));
    assert!(!Toml::write(&selected).contains("chat"));
    // The diplomacy screen, its sides' texts by the values of its choice; one of no sides writes
    // none, and none writes nothing.
    let text = r#"
        [diplomacy]
        layout = "diplomacy"
        close = "button_hide"
        playing = { text = "diplomacy-alive", color = [0, 255, 0] }
        out = { text = "diplomacy-dead", color = [255, 0, 0] }
        [[diplomacy.rows]]
        player = "static_text_player0"
        side = "static_text_side0"
        team = "static_text_team0"
        state = "static_text_status0"
        [diplomacy.sides]
        choice = "faction"
        texts = { america = "setup-faction-america", china = "setup-faction-china" }
    "#;
    let mut sided = Toml::parse::<HudFile>(text).unwrap();
    let id = |id: &str| TextId::new(id).unwrap();
    let screen = DiplomacyScreen {
        layout: name("diplomacy"),
        close: name("button_hide"),
        rows: vec![DiplomacyRow {
            player: name("static_text_player0"),
            side: name("static_text_side0"),
            team: name("static_text_team0"),
            state: name("static_text_status0"),
        }],
        sides: Some(PickTexts {
            choice: name("faction"),
            texts: BTreeMap::from([
                (name("america"), id("setup-faction-america")),
                (name("china"), id("setup-faction-china")),
            ]),
        }),
        playing: StateText {
            text: id("diplomacy-alive"),
            color: [0, 255, 0],
        },
        out: StateText {
            text: id("diplomacy-dead"),
            color: [255, 0, 0],
        },
    };
    assert_eq!(sided.diplomacy.as_ref(), Some(&screen));
    assert_eq!(Toml::parse::<HudFile>(&Toml::write(&sided)).unwrap(), sided);
    sided.diplomacy.as_mut().unwrap().sides = None;
    assert!(!Toml::write(&sided).contains("sides"));
    assert_eq!(Toml::parse::<HudFile>(&Toml::write(&sided)).unwrap(), sided);
    assert!(!Toml::write(&selected).contains("diplomacy"));
    assert_eq!(Toml::parse::<HudFile>("").unwrap(), HudFile::default());
    assert_eq!(
        (HudFile::default().bars, HudFile::default().hit_mark),
        (ShownBars::All, HitMark::Ring)
    );
    let hidden = HudFile {
        hit_mark: HitMark::Hidden,
        ..selected.clone()
    };
    let text = "bars = \"selected\"\nhit_mark = \"hidden\"";
    assert_eq!(Toml::parse::<HudFile>(text).unwrap(), hidden);
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&hidden)).unwrap(),
        hidden
    );
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&selected)).unwrap(),
        selected
    );
    // A disabled unit's mark: −0.5 over 1 s, stilling clips; a mark stills none by default.
    let text = "[[tag_marks]]\ntag = \"disabled\"\ntint = { color = [\"-0.5\", \"-0.5\", \"-0.5\"] }\nfade_ms = 1000";
    let marked = Toml::parse::<HudFile>(text).unwrap();
    let mark = TagMark {
        tag: DeclaredName::new("disabled").unwrap(),
        tint: MarkTint::Color([-Num::HALF; 3]),
        fade_ms: 1000,
        blink_ms: None,
        stills: false,
        icon: None,
    };
    assert_eq!(marked.tag_marks, std::slice::from_ref(&mark));
    // A mark that stills, and shows two frames of 66 ms each over the bars.
    let frame = |left| PanelIcon {
        texture: PackagePath::parse("textures/sc.ktx2").unwrap(),
        rect: PixelRect::new(left, 0, left + 16, 16).unwrap(),
    };
    let icon = TagIcon::new(vec![frame(0), frame(16)], 66).unwrap();
    assert_eq!((icon.frames().len(), icon.frame_ms()), (2, 66));
    let stilling = HudFile {
        tag_marks: vec![TagMark {
            stills: true,
            icon: Some(icon),
            ..mark
        }],
        ..HudFile::default()
    };
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&stilling)).unwrap(),
        stilling
    );
    // One of the color its unit wears, which blinks each half second.
    let text = "[[tag_marks]]\ntag = \"flash\"\ntint = \"worn\"\nfade_ms = 133\nblink_ms = 500";
    let blinking = Toml::parse::<HudFile>(text).unwrap();
    let flash = &blinking.tag_marks[0];
    assert_eq!(flash.tint, MarkTint::Worn);
    assert_eq!(flash.blink_ms, NonZeroU32::new(500));
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&blinking)).unwrap(),
        blinking
    );
    // A selection's flash of a quarter of white over 133 ms; a file of none flashes none.
    let flash_text =
        "[selection_flash]\ntint = { color = [\"0.25\", \"0.25\", \"0.25\"] }\nfade_ms = 133";
    let flashing = Toml::parse::<HudFile>(flash_text).unwrap();
    let quarter = Num::from_bits(Num::ONE.to_bits() / 4);
    assert_eq!(
        flashing.selection_flash,
        Some(SelectionFlash {
            tint: MarkTint::Color([quarter; 3]),
            fade_ms: 133
        })
    );
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&flashing)).unwrap(),
        flashing
    );
    assert_eq!(blinking.selection_flash, None);
    // A rise's mark of the icon, shown 4 s, fading over its last 1, rising 15 a second, drawn at
    // 1.3 pixels for each of its own; a fade past its show and a scale of none are refused.
    let icon = stilling.tag_marks[0].icon.clone().unwrap();
    let rise = Num::int(15);
    let scale = Num::from_bits(Num::ONE.to_bits() * 13 / 10);
    let shown = NonZeroU32::new(4000).unwrap();
    let mark = PromotionMark::new(icon.clone(), shown, 1000, rise, scale).unwrap();
    assert_eq!([mark.show_ms().get(), mark.fade_ms()], [4000, 1000]);
    assert_eq!([mark.rise(), mark.scale()], [rise, scale]);
    assert_eq!(mark.icon(), &icon);
    // A guard's aim shows its decal.
    let guard = RadiusDecal::new(RadiusDecalFields {
        texture: PackagePath::parse("client/textures/guard.ktx2").unwrap(),
        color: None,
        opacity: [Num::HALF, Num::ONE],
        throb_ms: NonZeroU32::new(1000).unwrap(),
    })
    .unwrap();
    let promoted = HudFile {
        promotion: Some(mark),
        guard_cursor: Some(guard),
        ..HudFile::default()
    };
    assert_eq!(
        Toml::parse::<HudFile>(&Toml::write(&promoted)).unwrap(),
        promoted
    );
    assert_eq!(
        PromotionMark::new(icon.clone(), shown, 4001, rise, scale),
        None
    );
    assert_eq!(PromotionMark::new(icon, shown, 4000, rise, Num::ZERO), None);
    let faded = Toml::write(&promoted).replace("fade_ms = 1000", "fade_ms = 4001");
    assert_eq!(
        Toml::parse::<HudFile>(&faded).unwrap_err().message(),
        "a promotion's mark fades within its show and has a size"
    );
    let refusal = |text: &str| {
        let refused = Toml::parse::<HudFile>(text).unwrap_err();
        refused.message().to_owned()
    };
    // An icon of no frame fails to read, as `TagIcon::new` makes none.
    assert_eq!(TagIcon::new(Vec::new(), 66), None);
    assert_eq!(
        refusal(&format!("{text}\nicon = {{ frames = [], frame_ms = 66 }}")),
        "a tag's icon has a frame"
    );
    assert_eq!(
        refusal("bars = \"some\""),
        "unknown variant `some`, expected `all` or `selected`"
    );
    assert_eq!(
        refusal("rings = \"all\""),
        "unknown field `rings`, expected one of `bars`, `hit_mark`, `panel`, `progress`, `minimap`, `level_icons`, `power_bar`, `tag_marks`, `selection_flash`, `idle_workers`, `control_bar`, `messages`, `captions`, `chat`, `diplomacy`, `promotion`, `guard_cursor`"
    );
}

#[test]
fn a_panel_grid_places_its_buttons_in_its_order_and_holds_each_commands_look() {
    let place = |place: u8| NonZeroU8::new(place).unwrap();
    let cell = |column, row| Some(GridCell { column, row });
    // The default, 5 columns of 3 rows across each row: place 1 the top left, 6 the second row's
    // first, 15 the last, and 16 past it.
    let grid = PanelGrid::default();
    assert_eq!(
        [1, 5, 6, 15].map(|at| grid.cell(place(at))),
        [cell(0, 0), cell(4, 0), cell(0, 1), cell(4, 2)]
    );
    assert_eq!(grid.cell(place(16)), None);
    // Each place's cell gives the place back, from 0: the default's 15, and Zero Hour's 14 below.
    let round_trips = |grid: &PanelGrid, count: u8| {
        (1..=count).all(|at| grid.place_index(grid.cell(place(at)).unwrap()) == usize::from(at - 1))
    };
    assert!(round_trips(&grid, 15));
    // Zero Hour's, 7 columns of 2 down each column: place 2 under 1, 3 the second column's top,
    // 14 the last.
    let text = r#"
        [panel]
        columns = 7
        rows = 2
        order = "columns"
        [panel.commands.sell]
        icon = { texture = "client/textures/ui.ktx2", rect = [187, 1, 247, 49] }
        key = "KeyS"
        description = "tip-command-sell"
        [panel.commands.stop]
        "#;
    let hud = Toml::parse::<HudFile>(text).unwrap();
    let grid = &hud.panel;
    assert_eq!(
        [1, 2, 3, 14].map(|at| grid.cell(place(at))),
        [cell(0, 0), cell(0, 1), cell(1, 0), cell(6, 1)]
    );
    assert_eq!(grid.cell(place(15)), None);
    assert!(round_trips(grid, 14));
    // The second column's top, place 3, at 1 · 2 + 0 = 2.
    assert_eq!(grid.place_index(GridCell { column: 1, row: 0 }), 2);
    let sell = &grid.commands[&PanelCommand::Sell];
    let icon = sell.icon.as_ref().unwrap();
    assert_eq!(
        (icon.texture.as_str(), icon.rect.edges(), sell.key),
        (
            "client/textures/ui.ktx2",
            [187, 1, 247, 49],
            Some(Key::KeyS)
        )
    );
    assert_eq!(
        sell.description.as_ref().map(TextId::as_str),
        Some("tip-command-sell")
    );
    assert_eq!(grid.commands[&PanelCommand::Stop], ButtonLook::default());
    assert_eq!(Toml::parse::<HudFile>(&Toml::write(&hud)).unwrap(), hud);
    // An icon of no pixel across, or a key of no name, fails to read.
    let refused =
        |icon: &str| Toml::parse::<HudFile>(&format!("[panel.commands.sell]\n{icon}")).is_err();
    assert!(refused(
        r#"icon = { texture = "client/textures/ui.ktx2", rect = [5, 1, 5, 9] }"#
    ));
    assert!(refused(r#"key = "KeyFoo""#));
}

#[test]
fn a_minimap_gives_its_radar_cells_darkening_and_squares_and_refuses_what_does_not_hold() {
    // Zero Hour's: shown by a unit of the tag `radar`, 128 cells, 60 % darker at the lowest ground,
    // squares of 2 cells.
    let text = "[minimap]\nradar = \"radar\"\ncells = 128\ndark = 60\ndot = 2";
    let minimap = Toml::parse::<HudFile>(text).unwrap().minimap;
    assert_eq!(
        minimap,
        Minimap {
            radar: Some(DeclaredName::new("radar").unwrap()),
            ..Minimap::default()
        }
    );
    assert_eq!(Toml::parse::<HudFile>("").unwrap().minimap.radar, None);
    for wrong in ["dark = 101", "cells = 2\ndot = 3"] {
        let text = format!("[minimap]\n{wrong}");
        assert!(Toml::parse::<HudFile>(&text).is_err(), "{wrong}");
    }
    // Zero Hour's mark of an attack: red to light red, 4 s, fading over the last 0.5 s, from 76
    // cells to 6, shrinking to nothing in 1.5 s and turning clockwise once in 1.5 s, the next 10 s
    // after; its beacon's information, yellow, the same but for its colors; and its beacon's pulse,
    // each 1033 ms, of 0.5 s, all of it fading, from 15 cells and turning the other way.
    let marks = "[minimap.attack]\nquiet_ms = 10000\n\
                 [minimap.attack.mark]\ncolors = [[255, 0, 0, 255], [255, 128, 128, 255]]\n\
                 life_ms = 4000\nfade_ms = 500\nradius = [76, 6]\nshrink_ms = 1500\n\
                 turn_ms = 1500\nspin = \"clockwise\"\n\
                 [minimap.information]\ncolors = [[255, 255, 0, 255], [255, 255, 128, 255]]\n\
                 life_ms = 4000\nfade_ms = 500\nradius = [76, 6]\nshrink_ms = 1500\n\
                 turn_ms = 1500\nspin = \"clockwise\"\n\
                 [minimap.pulse]\nevery_ms = 1033\n\
                 [minimap.pulse.mark]\ncolors = [[255, 255, 0, 255], [255, 255, 128, 255]]\n\
                 life_ms = 500\nfade_ms = 500\nradius = [15, 6]\nshrink_ms = 1500\n\
                 turn_ms = 1500\nspin = \"counterclockwise\"";
    let hud = Toml::parse::<HudFile>(marks).unwrap();
    let ms = |ms| NonZeroU32::new(ms).unwrap();
    let red = RadarMark {
        colors: [[255, 0, 0, 255], [255, 128, 128, 255]],
        life_ms: 4000,
        fade_ms: 500,
        radius: [76, 6],
        shrink_ms: ms(1500),
        turn_ms: ms(1500),
        spin: RadarSpin::Clockwise,
    };
    let yellow = RadarMark {
        colors: [[255, 255, 0, 255], [255, 255, 128, 255]],
        ..red
    };
    assert_eq!(
        hud.minimap.attack,
        Some(AttackMark {
            mark: red,
            quiet_ms: 10_000,
        })
    );
    assert_eq!(hud.minimap.information, Some(yellow));
    assert_eq!(
        hud.minimap.pulse,
        Some(BeaconPulse {
            mark: RadarMark {
                life_ms: 500,
                radius: [15, 6],
                spin: RadarSpin::Counterclockwise,
                ..yellow
            },
            every_ms: ms(1033),
        })
    );
    assert_eq!(Toml::parse::<HudFile>(&Toml::write(&hud)).unwrap(), hud);
    // A fade of the whole life reads, as the pulse's does; one past it, a mark of no turn, of no
    // spin, or a pulse of no period, does not.
    let fade = marks.replacen("fade_ms = 500", "fade_ms = 4000", 1);
    let faded = Toml::parse::<HudFile>(&fade).unwrap().minimap.attack;
    assert_eq!(faded.map(|attack| attack.mark.fade_ms), Some(4000));
    for (from, to) in [
        ("fade_ms = 500", "fade_ms = 4001"),
        ("turn_ms = 1500", "turn_ms = 0"),
        ("spin = \"clockwise\"", "spin = \"left\""),
        ("every_ms = 1033", "every_ms = 0"),
    ] {
        assert!(
            Toml::parse::<HudFile>(&marks.replacen(from, to, 1)).is_err(),
            "{to}"
        );
    }
}

#[test]
fn a_level_from_2_shows_its_icon_and_level_1_none() {
    // Two icons, of levels 2 and 3, each a rectangle of one texture; level 1 and level 4 show none.
    let text = "[[level_icons]]\ntexture = \"art/veteran.png\"\nrect = [0, 0, 16, 16]\n\n\
                [[level_icons]]\ntexture = \"art/veteran.png\"\nrect = [16, 0, 32, 16]\n";
    let hud = Toml::parse::<HudFile>(text).unwrap();
    assert_eq!(hud.level_icons.len(), 2);
    assert_eq!(hud.level_icon(1), None);
    assert_eq!(hud.level_icon(2), Some(&hud.level_icons[0]));
    assert_eq!(hud.level_icon(3), Some(&hud.level_icons[1]));
    assert_eq!(hud.level_icon(4), None);
    assert_eq!(Toml::parse::<HudFile>(&Toml::write(&hud)).unwrap(), hud);
}
