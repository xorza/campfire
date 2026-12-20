use campfire_client_files::PixelRect;

use crate::zero_hour::format::ini::game_data_ini::LevelGain;

use super::*;

#[test]
fn the_power_bar_is_the_game_datas_of_its_four_icons_or_none() {
    let icon = |left| PanelIcon {
        texture: PackagePath::parse("art/bar.ktx2").unwrap(),
        rect: PixelRect::new(left, 0, left + 6, 6).unwrap(),
    };
    let icons = [icon(0), icon(6), icon(12), icon(18)];
    // The game's defaults: base 7, 3 intervals, a yellow range of 5.
    let mut game = ZeroHourRules::default();
    let bar = GameWrite::power_bar(&game, &icons).unwrap();
    assert_eq!(
        (bar.base(), bar.intervals(), bar.margin()),
        (7, Num::int(3), 5)
    );
    assert_eq!(bar.fills().near, icon(6));
    assert_eq!(bar.needle(), &icon(18));
    // Three icons, a base of 1 or past a byte, or a range below 0 give none.
    assert_eq!(GameWrite::power_bar(&game, &icons[..3]), None);
    game.game_data.power_bar.base = 1;
    assert_eq!(GameWrite::power_bar(&game, &icons), None);
    game.game_data.power_bar.base = 300;
    assert_eq!(GameWrite::power_bar(&game, &icons), None);
    game.game_data.power_bar.base = 7;
    game.game_data.power_bar.yellow_range = -1;
    assert_eq!(GameWrite::power_bar(&game, &icons), None);
}

#[test]
fn a_disabled_unit_is_marked_dark_gray_and_stilled_and_a_flashed_one_blinks() {
    // `DARK_GRAY_DISABLED_COLOR`, −0.5 on each channel, over the tint envelope's 30 frames.
    let names = RulesNames::default();
    let mark = GameWrite::disabled_mark(&names, None);
    assert_eq!(mark.tag, names.disabled);
    assert_eq!(mark.tint, MarkTint::Color([Num::int(-1) / Num::int(2); 3]));
    assert_eq!((mark.fade_ms, mark.stills, &mark.icon), (1000, true, &None));
    assert_eq!(mark.blink_ms, None);
    // A flash each 15 frames, gone in 4 of 30 a second: 133 ms.
    let flash = GameWrite::flash_mark(MapScripts::FLASHES[0], MarkTint::Worn);
    assert_eq!((flash.tag.as_str(), flash.tint), ("flash", MarkTint::Worn));
    assert_eq!((flash.fade_ms, flash.blink_ms), (133, NonZeroU32::new(500)));
    assert!(!flash.stills);
}

#[test]
fn a_selection_flashes_white_saturated_by_the_game_data_or_worn_as_a_loss() {
    // The game's 0.5: `saturateRGB` gives 0.5 × 1 − 0.5 / 2, a quarter, over 4 frames, 133 ms.
    let mut losses = LossLog::default();
    let mut flash = ZeroHourRules::default().game_data.selection_flash;
    let white = GameWrite::selection_flash(flash, &mut losses);
    let quarter = Num::int(1) / Num::int(4);
    assert_eq!(white.tint, MarkTint::Color([quarter; 3]));
    assert_eq!(white.fade_ms, 133);
    assert_eq!(losses.losses(), []);
    // A factor of 2 gives 2 − 1, the whole white.
    flash.saturation = 2.0;
    let whole = GameWrite::selection_flash(flash, &mut losses).tint;
    assert_eq!(whole, MarkTint::Color([Num::ONE; 3]));
    // The house's color is the color worn, short of its saturation, written as a loss.
    flash.house_color = true;
    let worn = GameWrite::selection_flash(flash, &mut losses);
    assert_eq!(worn.tint, MarkTint::Worn);
    assert_eq!(worn.fade_ms, 133);
    assert_eq!(losses.losses(), [ImportLoss::HouseFlash]);
}

#[test]
fn a_rise_is_marked_by_the_game_datas_animation_for_its_whole_frames_or_none() {
    // No animation by default: no mark.
    let mut game = ZeroHourRules::default();
    game.images
        .read(
            b"MappedImage SCPChev000\n Texture = SCSmShellUserInterface512.tga\n \
              Coords = Left:0 Top:0 Right:16 Bottom:8\nEnd\n",
        )
        .unwrap();
    game.animations
        .read(
            b"Animation LevelGainedAnimation\n NumberImages = 1\n \
              ImageSequence = SCPChev\n AnimationMode = LOOP\n AnimationDelay = 30\nEnd\n",
        )
        .unwrap();
    let atlas = ArchivePath::of("art\\textures\\scsmshelluserinterface512.tga");
    let texture = |name: &str| (name == "SCSmShellUserInterface512.tga").then(|| atlas.clone());
    let mut panel = PanelImport::default();
    let mut losses = LossLog::default();
    let mut mark = |game: &ZeroHourRules| {
        let found = |name: Option<&str>| PanelImport::found(&game.images, texture, name);
        GameWrite::promotion_mark(game, &mut panel, found, &mut losses).unwrap()
    };
    assert_eq!(mark(&game), None);
    // The shipped gain: 4 s, 120 frames, 4000 ms; faded over its last 30 frames, 1000 ms; 15 up
    // a second; each pixel 1.3 of the screen's, 13 × 2²⁴ / 10 = 21,810,380.8, to the nearest
    // 2⁻²⁴.
    let gain = LevelGain {
        animation: "LevelGainedAnimation".to_owned(),
        seconds: 4.0,
        rise: 15.0,
    };
    game.game_data.level_gain = gain.clone();
    let icon = TagIcon::new(
        vec![PanelIcon {
            texture: game_path::texture(&atlas).unwrap(),
            rect: PixelRect::new(0, 0, 16, 8).unwrap(),
        }],
        30,
    )
    .unwrap();
    let scale = Num::from_bits(21_810_381);
    let shown = NonZeroU32::new(4000).unwrap();
    let shipped = PromotionMark::new(icon.clone(), shown, 1000, Num::int(15), scale);
    assert_eq!(mark(&game), shipped);
    // A tenth of a second, 3 frames, 100 ms, fades over all of them; a fortieth, 0.75 of a
    // frame, keeps none and shows nothing.
    game.game_data.level_gain.seconds = 0.1;
    let shown = NonZeroU32::new(100).unwrap();
    let short = PromotionMark::new(icon, shown, 100, Num::int(15), scale);
    assert_eq!(mark(&game), short);
    game.game_data.level_gain.seconds = 0.025;
    assert_eq!(mark(&game), None);
    // An animation no INI defines: none, its name and cause written.
    game.game_data.level_gain = LevelGain {
        animation: "Lost".to_owned(),
        ..gain
    };
    assert_eq!(mark(&game), None);
    let dropped = losses.finish().into_iter().map(|loss| match loss {
        ImportLoss::Panel(dropped) => (dropped.name, dropped.cause),
        other => panic!("a mark drops its animation alone, not {other:?}"),
    });
    let lost = ("Lost".to_owned(), PanelDropCause::NoImage);
    assert_eq!(dropped.collect::<Vec<_>>(), [lost]);
}
