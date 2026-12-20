use campfire_codec::Toml;

use super::*;

#[test]
fn each_sides_level_changes_its_life_and_its_rate_of_fire() {
    // The shipped data's: a person's health 150 % on easy and 80 % on hard, an AI's rate of
    // fire 80 % and 120 %, each factor less 1 in the game's `f32`.
    let bonus = |rate_of_fire, health| SoloBonus {
        rate_of_fire,
        health,
    };
    let bonuses = SoloBonuses {
        person: [bonus(1.0, 1.5), bonus(1.0, 1.0), bonus(1.0, 0.8)],
        ai: [bonus(0.8, 1.0), bonus(1.0, 1.0), bonus(1.2, 1.0)],
    };
    let names = RulesNames::default();
    let mut modifiers = ModeModifiers::default();
    SoloModifier::declare(&mut modifiers, &bonuses, &names).unwrap();
    let written: Vec<_> = modifiers
        .iter()
        .map(|(name, modifier)| (name.to_string(), Toml::write(modifier)))
        .collect();
    let [less, more] = [0.8_f32, 1.2].map(|by| game_float::to_num(by - 1.0).unwrap());
    let expected = [
        ("solo_ai_easy", format!("[stats]\nsolo_rate = \"{less}\"\n")),
        ("solo_ai_hard", format!("[stats]\nsolo_rate = \"{more}\"\n")),
        ("solo_ai_normal", String::new()),
        (
            "solo_person_easy",
            "[stats.life]\npct = \"0.5\"\n".to_owned(),
        ),
        (
            "solo_person_hard",
            format!("[stats.life]\npct = \"{less}\"\n"),
        ),
        ("solo_person_normal", String::new()),
    ];
    assert_eq!(
        written,
        expected.map(|(name, text)| (name.to_owned(), text))
    );
    let infinite = SoloBonuses {
        ai: [bonus(f32::INFINITY, 1.0); 3],
        ..bonuses
    };
    let refused = SoloModifier::declare(&mut ModeModifiers::default(), &infinite, &names);
    assert!(matches!(refused, Err(ZeroHourError::SoloBonus)));
}
