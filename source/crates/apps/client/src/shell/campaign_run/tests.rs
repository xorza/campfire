use std::path::PathBuf;

use campfire_common::DeclaredName;
use campfire_values::Scalar;

use super::*;

#[test]
fn a_victory_plays_the_next_mission_and_no_other_end_does() {
    let map = |text: &str| MapName::parse(text).unwrap();
    let hard = OptionValue {
        name: DeclaredName::new("difficulty").unwrap(),
        value: Scalar::Int(2),
    };
    let run = CampaignRun::new(vec![map("md_usa01"), map("md_usa02")], hard);
    let args = ShellArgs {
        mode: PathBuf::from("zh"),
        data: PathBuf::from("d"),
    };
    let line = |run: &CampaignRun| -> Vec<String> {
        (run.line(&args).into_iter())
            .map(|arg| arg.into_string().unwrap())
            .collect()
    };
    assert_eq!(
        line(&run),
        [
            "local",
            "--data",
            "d",
            "--map",
            "md_usa01",
            "--option",
            "difficulty=2",
            "--outcome",
            "stdout",
            "zh",
        ]
    );
    for outcome in [None, Some(OwnResult::Defeat), Some(OwnResult::Draw)] {
        assert_eq!(run.clone().after(outcome), None, "{outcome:?}");
    }
    let next = run.after(Some(OwnResult::Victory)).unwrap();
    assert_eq!(line(&next)[4], "md_usa02");
    assert_eq!(line(&next)[6], "difficulty=2");
    // The last mission's victory ends the campaign.
    assert_eq!(next.after(Some(OwnResult::Victory)), None);
}
