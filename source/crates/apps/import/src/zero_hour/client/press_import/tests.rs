use super::*;

#[test]
fn the_press_is_the_mouse_s_drag_and_click_time_and_the_game_s_lacks_take_no_key() {
    let mouse = MouseIni {
        drag_tolerance: 4,
        drag_tolerance_ms: 167,
    };
    let keys = keys_file(&mouse);
    assert_eq!(
        keys.press,
        Press {
            drag: 4.0,
            click: 0.167,
            double: 0.5,
        }
    );
    // The game has no avatar, no inventory and no shop: their keys are free for its panel.
    assert!(keys.cast.is_empty());
    assert!(keys.learn.is_empty());
    assert!(keys.items.is_empty());
    assert!(keys.shop.is_empty());
    // The rest are the engine's.
    let engine = KeysFile::default();
    assert_eq!((&keys.stop, &keys.perks), (&engine.stop, &engine.perks));
    assert_eq!(
        keys.chords().count(),
        engine.chords().count() - 4 - 4 - 6 - 1
    );
}
