use campfire_codec::Toml;

use super::*;

#[test]
fn a_projectile_reads_only_with_a_positive_speed_a_width_of_0_to_4096_m_and_no_negative_range() {
    let read = |text: &str| Toml::parse::<ProjectileData>(text);
    let refusal = |text: &str| read(text).unwrap_err().message().to_owned();
    let plain = ProjectileData::flying(Num::HALF);
    assert_eq!(read("speed = \"0.5\"").unwrap(), plain);
    let ranged = StraightData {
        range: Some(Num::ZERO),
        ..StraightData::default()
    };
    assert_eq!(
        read("speed = 20\nwidth = 0\nrange = 0").unwrap(),
        ProjectileData::flying_as(Num::int(20), ProjectileFlightData::Line(ranged))
    );
    // A width of 4,096 m flies as a circle of 2,048 m, the widest body; a bit more does not read.
    let widest = read("speed = 20\nwidth = 4096").unwrap();
    assert_eq!(widest.width, Num::int(4096));
    // `new` holds what the read does: a speed above 0, a width from 0, a range from 0 and a
    // steer that leaves no faster than its projectile.
    let made = |speed: i64, width: i64, flight| {
        let (speed, width) = (Num::int(speed), Num::int(width));
        ProjectileData::new(speed, width, ProjectileHits::Nothing, flight).err()
    };
    let line = |range: i64| {
        ProjectileFlightData::Line(StraightData {
            range: Some(Num::int(range)),
            ..StraightData::default()
        })
    };
    let leaving = |launch: i64| {
        let steer = SteerData::builder(SteerTurn::Rate(Num::int(90)))
            .fuel_ms(1000)
            .launch_speed(Num::int(launch));
        ProjectileFlightData::Steered(steer.build().unwrap())
    };
    assert_eq!(made(0, 0, line(0)), Some(ProjectileDataError::Speed));
    assert_eq!(made(1, 0, line(0)), None);
    assert_eq!(
        made(1, -1, line(0)),
        Some(ProjectileDataError::NegativeWidth)
    );
    assert_eq!(made(1, 4097, line(0)), Some(ProjectileDataError::WideWidth));
    assert_eq!(made(1, 4096, line(-1)), Some(ProjectileDataError::Range));
    assert_eq!(made(20, 0, leaving(20)), None);
    assert_eq!(
        made(20, 0, leaving(21)),
        Some(ProjectileDataError::SteerLaunch)
    );
    // `hits` is `none`, a filter or a list of filters, `enemies` when it is absent; a list of
    // none, and a list of a filter that is none, do not read.
    let hits = |text: &str| read(&format!("speed = 1\nhits = {text}")).map(|data| data.hits);
    let filter = |text: &str| FilterData::parse(text).unwrap();
    assert_eq!(hits("\"none\"").unwrap(), ProjectileHits::Nothing);
    assert_eq!(
        hits("\"allies:avatar\"").unwrap(),
        ProjectileHits::Units(AnyOf::from(filter("allies:avatar")))
    );
    assert_eq!(
        hits("[\"enemies:structure\", \"all:wall\"]").unwrap(),
        ProjectileHits::Units(
            AnyOf::new(vec![filter("enemies:structure"), filter("all:wall")]).unwrap()
        )
    );
    assert_eq!(
        plain.hits,
        ProjectileHits::Units(AnyOf::from(filter("enemies")))
    );
    for text in ["\"nobody\"", "[\"all\", \"nobody\"]"] {
        let message = hits(text).unwrap_err().message().to_owned();
        assert!(message.starts_with("filter \"nobody\""), "{message}");
    }
    assert_eq!(
        hits("[]").unwrap_err().message(),
        "a list of hits holds a filter at least; `none` hits no unit"
    );
    for (text, message) in [
        ("speed = 0", "a projectile's speed is positive"),
        ("speed = \"-0.5\"", "a projectile's speed is positive"),
        (
            "speed = 9223372036854775807",
            "9223372036854775807 is past what a number holds",
        ),
        (
            "speed = 20\nwidth = -1",
            "a projectile's width is not negative",
        ),
        (
            "speed = 20\nwidth = \"-0.001\"",
            "a projectile's width is not negative",
        ),
        (
            "speed = 20\nwidth = \"4096.00000006\"",
            "a projectile's width is at most 4,096 m",
        ),
        (
            "speed = 20\nrange = -1",
            "a projectile's range is not negative",
        ),
        // A steer takes nothing of another flight, leaves no faster than its speed, flies for
        // some time, turns and speeds up by rates not negative, and holds its other numbers
        // within 2,048.
        // A curve and a steer each take nothing of another flight, a curve beside a steer the
        // steer's error, and a curve beside both a line's key and a steer its own.
        (
            "speed = 20\nhoming = true\nsteer = { turn_rate = 90, fuel_ms = 1000 }",
            "a steer takes no `homing`",
        ),
        (
            "speed = 20\nrange = 5\nsteer = { turn_rate = 90, fuel_ms = 1000 }",
            "a steer takes no `homing`",
        ),
        (
            "speed = 20\ncurve = { first = [0, 1], second = [1, 1] }\nsteer = { turn_rate = 90, fuel_ms = 1000 }",
            "a steer takes no `homing`",
        ),
        (
            "speed = 20\nstop_on_hit = true\ncurve = { first = [0, 1], second = [1, 1] }",
            "a curve takes no `homing`",
        ),
        (
            "speed = 20\ngravity = 9\ncurve = { first = [0, 1], second = [1, 1] }\nsteer = { turn_rate = 90, fuel_ms = 1000 }",
            "a curve takes no `homing`",
        ),
        (
            "speed = 20\nsteer = { launch_speed = 21, turn_rate = 90, fuel_ms = 1000 }",
            "a steer leaves no faster than its projectile's speed",
        ),
        (
            "speed = 20\nsteer = { turn_rate = 90, fuel_ms = 0 }",
            "a steer's `fuel_ms` is positive",
        ),
        (
            "speed = 20\nsteer = { turn_rate = 90, fall_gravity = 9 }",
            "a steer's `fall_gravity` goes with its `fuel_ms`",
        ),
        (
            "speed = 20\nsteer = { turn_rate = -1, fuel_ms = 1000 }",
            "a steer's turn rate and acceleration are not negative",
        ),
        (
            "speed = 20\nsteer = { turn_rate = 90, fuel_ms = 1000, lock = 2049 }",
            "a steer's turn rate and acceleration are not negative",
        ),
        (
            "speed = 20\nsteer = { turn_rate = 90, acceleration = -1, fuel_ms = 1000 }",
            "a steer's turn rate and acceleration are not negative",
        ),
        (
            "speed = 20\nsteer = { turn_rate = 90, fuel_ms = 1000, point_lock = -1 }",
            "a steer's turn rate and acceleration are not negative",
        ),
        (
            "speed = 20\nsteer = { turn_rate = 90, fuel_ms = 1000, fall_gravity = 0 }",
            "a steer's turn rate and acceleration are not negative",
        ),
        // A steer turns by a rate or a thrust, not both; a thrust's angle, gravity and lock's speed
        // are from 0 to 2,048, and it names its angle.
        (
            "speed = 20\nsteer = { turn_rate = 90, thrust = { angle_deg = 30 } }",
            "a steer names one of `turn_rate` and `thrust`",
        ),
        (
            "speed = 20\nsteer = { fuel_ms = 1000 }",
            "a steer names one of `turn_rate` and `thrust`",
        ),
        (
            "speed = 20\nsteer = { thrust = { angle_deg = -1 } }",
            "a steer's turn rate and acceleration are not negative",
        ),
        (
            "speed = 20\nsteer = { thrust = { angle_deg = 30, gravity = 2049 } }",
            "a steer's turn rate and acceleration are not negative",
        ),
        (
            "speed = 20\nsteer = { thrust = { angle_deg = 30, lock_speed = -1 } }",
            "a steer's turn rate and acceleration are not negative",
        ),
        (
            "speed = 20\nsteer = { thrust = { gravity = 9 } }",
            "missing field `angle_deg`",
        ),
        // A fall takes nothing of another flight, beside a curve or a steer its own error, and
        // falls by a gravity above 0 to an end height from 0, each within 2,048.
        (
            "speed = 20\nrange = 5\nfall = { gravity = 64 }",
            "a fall takes no `homing`",
        ),
        (
            "speed = 20\nfall = { gravity = 64 }\nsteer = { turn_rate = 90, fuel_ms = 1000 }",
            "a fall takes no `homing`",
        ),
        (
            "speed = 20\nfall = { gravity = 64 }\ncurve = { first = [0, 1], second = [1, 1] }",
            "a fall takes no `homing`",
        ),
        (
            "speed = 20\nfall = { gravity = 0 }",
            "a fall's gravity is above 0 and at most 2,048 m/s²",
        ),
        (
            "speed = 20\nfall = { gravity = \"2048.0000001\" }",
            "a fall's gravity is above 0 and at most 2,048 m/s²",
        ),
        (
            "speed = 20\nfall = { gravity = 64, end_height = -1 }",
            "a fall's `end_height` is from 0 to 2,048",
        ),
        (
            "speed = 20\nfall = { gravity = 64, end_height = 2049 }",
            "a fall's `end_height` is from 0 to 2,048",
        ),
    ] {
        assert!(refusal(text).starts_with(message), "{text}");
    }
    // A projectile writes each key but its defaults, the text it read, and each text reads to
    // its flight: a steer of every key and of the fewest, which tracks its target, leaves at its
    // speed and flies on with no fuel, a line of its speed alone, a homing one of every key a straight flight
    // takes, a curve that hits nothing, and a fall of every key and of the fewest.
    let steered =
        read("speed = 20\nsteer = { turn_rate = 9000, acceleration = 9160, fuel_ms = 1 }").unwrap();
    let steer = SteerData::builder(SteerTurn::Rate(Num::int(9000)))
        .fuel_ms(1)
        .acceleration(Num::int(9160))
        .build()
        .unwrap();
    assert_eq!(
        (steered.flight(), steered.kind()),
        (
            &ProjectileFlightData::Steered(steer),
            ProjectileFlight::Steered
        )
    );
    let kinds = [
        ProjectileFlight::Steered,
        ProjectileFlight::Steered,
        ProjectileFlight::Line,
        ProjectileFlight::Homing,
        ProjectileFlight::Curve,
        ProjectileFlight::Fall,
        ProjectileFlight::Fall,
    ];
    let texts = [
        "speed = \"20\"\n\n[steer]\nlaunch_speed = \"15\"\nignition_ms = 30\nacceleration = \"675\"\nstraight = \"3\"\nlock = \"75\"\npoint_lock = \"37.5\"\nfuel_ms = 1800\nfall_gravity = \"900\"\ntracks = false\n\n[steer.thrust]\nangle_deg = \"360\"\ngravity = \"900\"\nlock_speed = \"10\"\n\n[steer.cruise]\nheight = \"120\"\ndive = \"100\"\n",
        "speed = \"20\"\n\n[steer]\nturn_rate = \"100\"\n",
        "speed = \"0.5\"\n",
        "speed = \"20\"\nwidth = \"2\"\nrange = \"9\"\nhoming = true\nstop_on_hit = true\nonce_per_cast = true\nhits = [\"enemies:structure\", \"all:wall\"]\n",
        "speed = \"20\"\nhits = \"none\"\n\n[curve]\nfirst = [\"0.5\", \"10\"]\nsecond = [\"1\", \"-2\"]\nfollow = \"3\"\nlife_ms = 900\n",
        "speed = \"64\"\nhits = \"none\"\n\n[fall]\ngravity = \"64\"\nend_height = \"50\"\ndrag = \"none\"\nover = \"all:structure\"\n",
        "speed = \"64\"\n\n[fall]\ngravity = \"2048\"\n",
    ];
    for (text, kind) in texts.into_iter().zip(kinds) {
        let data = read(text).unwrap();
        assert_eq!(data.kind(), kind, "{text}");
        assert_eq!(Toml::write(&data), text);
    }
}
