//! A package's human text, found in a language: the player's from the package or a locale
//! package, else the package's own.

use campfire_package::{
    Language, LoadError, LoadProblem, LocalePackage, LocaleProblem, PackageRef, ShownText, Texts,
};
use campfire_test_packages::{Edit, PackageTree};
use campfire_values::{PackageName, TextId};

use crate::moba;
use crate::moba::{edited, edited_at, load};

fn named(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

fn language(text: &str) -> Language {
    Language::parse(text).unwrap()
}

/// The German locale package of the MOBA packages `base`, with `edits` made.
fn german<'a>(
    base: &PackageTree,
    edits: impl IntoIterator<Item = (&'a str, Edit<'a>)>,
) -> Result<LocalePackage, LoadError> {
    LocalePackage::read(&edited_at(base, "moba/locales/de", edits).files().unwrap())
}

#[test]
fn a_heros_name_reads_in_the_players_language_or_else_in_the_heros_own() {
    let base = moba::tree();
    let packages = load(&edited(&base, [])).unwrap();
    let name = TextId::new("hero-name").unwrap();
    let texts = Texts::new(&packages.read(), &[german(&base, []).unwrap()]).unwrap();
    let text = |package, language_text| {
        texts.text(ShownText {
            package: &named(package),
            id: &name,
            language: &language(language_text),
        })
    };
    // German from the locale package; English, the hero's own; French, which no package gives,
    // in the hero's own.
    assert_eq!(text("hero-husk", "de").as_deref(), Some("Hülse"));
    assert_eq!(text("hero-rime", "de").as_deref(), Some("Raureif"));
    assert_eq!(text("hero-husk", "en").as_deref(), Some("Husk"));
    assert_eq!(text("hero-husk", "fr").as_deref(), Some("Husk"));
    // No message of that id, and no package of that name, give none.
    let title = TextId::new("hero-title").unwrap();
    assert_eq!(
        texts.text(ShownText {
            package: &named("hero-husk"),
            id: &title,
            language: &language("en")
        }),
        None
    );
    assert_eq!(text("hero-nobody", "en"), None);

    // Without the locale package, German is the hero's own language.
    let texts = Texts::new(&packages.read(), &[]).unwrap();
    assert_eq!(
        texts
            .text(ShownText {
                package: &named("hero-husk"),
                id: &name,
                language: &language("de")
            })
            .as_deref(),
        Some("Husk")
    );

    // The hero's own German file comes before the locale package's.
    let own = (
        "moba/heroes/husk/locale/de.ftl",
        Edit::Create("hero-name = Hüllenwesen\n"),
    );
    let packages = load(&edited(&base, [own])).unwrap();
    let texts = Texts::new(&packages.read(), &[german(&base, []).unwrap()]).unwrap();
    assert_eq!(
        texts
            .text(ShownText {
                package: &named("hero-husk"),
                id: &name,
                language: &language("de")
            })
            .as_deref(),
        Some("Hüllenwesen")
    );
    assert_eq!(
        texts
            .text(ShownText {
                package: &named("hero-gale"),
                id: &name,
                language: &language("de")
            })
            .as_deref(),
        Some("Bö")
    );
}

#[test]
fn a_locale_package_translates_only_the_messages_of_the_packages_it_depends_on() {
    let base = moba::tree();
    let file_name = |error: LoadError, file: &str| {
        assert_eq!(
            error.package,
            PackageRef::Name(PackageName::new("moba-de").unwrap())
        );
        assert!(
            matches!(&*error.problem, LoadProblem::Locale { path, problem: LocaleProblem::FileName } if path.as_str() == file),
            "{error:?}"
        );
    };
    // A package it does not depend on, a file outside a package's directory, and a file name
    // that is no language.
    let lancer = "moba/locales/de/locale/hero-lancer/de.ftl";
    file_name(
        german(&base, [(lancer, Edit::Create("hero-name = Lanzer\n"))]).unwrap_err(),
        "locale/hero-lancer/de.ftl",
    );
    let loose = "moba/locales/de/locale/de.ftl";
    file_name(
        german(&base, [(loose, Edit::Create("hero-name = Hülse\n"))]).unwrap_err(),
        "locale/de.ftl",
    );
    let english = "moba/locales/de/locale/hero-husk/english.ftl.txt";
    file_name(
        german(&base, [(english, Edit::Create("hero-name = Husk\n"))]).unwrap_err(),
        "locale/hero-husk/english.ftl.txt",
    );

    // A translation of a message its package does not define.
    let stray = (
        "moba/locales/de/locale/hero-husk/de.ftl",
        Edit::Replace("hero-name", "hero-nme"),
    );
    let packages = load(&edited(&base, [])).unwrap();
    let error = Texts::new(&packages.read(), &[german(&base, [stray]).unwrap()]).unwrap_err();
    assert_eq!(
        error.package,
        PackageRef::Name(PackageName::new("moba-de").unwrap())
    );
    assert!(
        matches!(&*error.problem, LoadProblem::Locale { path, problem: LocaleProblem::Stray(id) } if path.as_str() == "locale/hero-husk/de.ftl" && id.as_str() == "hero-nme"),
        "{error:?}"
    );

    // A mode is no locale package.
    let mode = LocalePackage::read(&edited(&base, []).files().unwrap()).unwrap_err();
    assert!(matches!(*mode.problem, LoadProblem::WrongKind), "{mode}");
}

#[test]
fn a_text_takes_its_arguments_by_name_as_numbers() {
    let base = moba::tree();
    let coins = (
        "moba/heroes/husk/locale/en.ftl",
        Edit::Append(
            "hero-coins = { $coins ->\n    [one] One coin\n   *[other] { $coins } coins\n}\n",
        ),
    );
    let packages = load(&edited(&base, [coins])).unwrap();
    let texts = Texts::new(&packages.read(), &[]).unwrap();
    let (package, id, language) = (
        named("hero-husk"),
        TextId::new("hero-coins").unwrap(),
        language("en"),
    );
    let shown = ShownText {
        package: &package,
        id: &id,
        language: &language,
    };
    let write = |args: &[(&str, i64)]| {
        let mut out = String::from("> ");
        let wrote = texts.write(shown, args, &mut out);
        (wrote, out)
    };
    // A number selects its plural's variant, and shows with no isolation marks around it.
    assert_eq!(write(&[("coins", 1)]), (true, "> One coin".to_owned()));
    assert_eq!(write(&[("coins", 3)]), (true, "> 3 coins".to_owned()));
    // An argument the text does not name changes nothing; one it names and is not given leaves
    // the text as it was, as does the text of no argument.
    assert_eq!(
        write(&[("gems", 2), ("coins", 3)]),
        (true, "> 3 coins".to_owned())
    );
    assert_eq!(write(&[]), (false, "> ".to_owned()));
    assert_eq!(texts.text(shown), None);
}
