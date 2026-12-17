use campfire_codec::Toml;

use super::*;

fn name(text: &str) -> DeclaredName {
    DeclaredName::new(text).unwrap()
}

fn slider(window: &str, setting: PlayerSetting, own: f32) -> SettingSlider {
    SettingSlider {
        window: name(window),
        setting,
        own,
    }
}

fn fields() -> OptionsMenuFields {
    OptionsMenuFields {
        layout: name("options_menu"),
        accept: name("accept"),
        back: name("back"),
        defaults: Some(name("defaults")),
        sliders: vec![
            slider("sounds", PlayerSetting::Sounds, 80.0),
            slider("music", PlayerSetting::Music, 55.0),
        ],
    }
}

#[test]
fn an_options_menu_reads_as_it_writes_and_refuses_a_slider_of_no_own_value_or_bound_twice() {
    let menu = OptionsMenu::new(fields()).unwrap();
    let text = Toml::write(&menu);
    assert_eq!(
        text,
        "layout = \"options_menu\"\naccept = \"accept\"\nback = \"back\"\n\
         defaults = \"defaults\"\n\n\
         [[sliders]]\nwindow = \"sounds\"\nsetting = \"sounds\"\nown = 80.0\n\n\
         [[sliders]]\nwindow = \"music\"\nsetting = \"music\"\nown = 55.0\n"
    );
    assert_eq!(Toml::parse::<OptionsMenu>(&text).unwrap(), menu);
    let refused = |change: fn(&mut OptionsMenuFields)| {
        let mut fields = fields();
        change(&mut fields);
        OptionsMenu::new(fields).unwrap_err()
    };
    assert_eq!(
        refused(|fields| fields.sliders[1].own = 0.0),
        OptionsMenuError::Own(name("music"))
    );
    assert_eq!(
        refused(|fields| fields.sliders[0].own = f32::INFINITY),
        OptionsMenuError::Own(name("sounds"))
    );
    assert_eq!(
        refused(|fields| fields.sliders[1].setting = PlayerSetting::Sounds),
        OptionsMenuError::SettingTwice(PlayerSetting::Sounds)
    );
    assert_eq!(
        refused(|fields| fields.sliders[1].window = name("accept")),
        OptionsMenuError::WindowTwice(name("accept"))
    );
    assert_eq!(
        refused(|fields| fields.defaults = Some(name("back"))),
        OptionsMenuError::WindowTwice(name("back"))
    );
    // A menu of no defaults button and no slider is a menu.
    let mut bare = fields();
    bare.defaults = None;
    bare.sliders.clear();
    assert!(OptionsMenu::new(bare).is_ok());
}
