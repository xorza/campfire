use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;

#[test]
fn a_ping_scans_for_the_cell_time_its_range_reveals() {
    // The Radar Van's ping: 150 m, held to 7.5 s, shrinking over 2.5 s to its deletion at
    // 10 s: 7500 + 2500 / 3 = 8333.3 ms, 250 frames of 33.3 ms, 8333 ms. The same of no
    // deletion shrinks whole, alike. The Spy Satellite's: 300 m, grown over 1 s, held to
    // 10 s, shrinking over 5 s but deleted at 13 s: 10000 − ⅔ · 1000 = 9333.3, and with
    // c = 3000 and a = 0.4, 3000 · 0.16 + 5000 · (⅓ − 0.16 + ⅔ · 0.064) = 1560, so
    // 10893.3 ms, 327 frames, 10900 ms.
    let ini = ObjectIni::of(&["Object Van
  VisionRange = 150.0
  Behavior = DynamicShroudClearingRangeUpdate M1
ShrinkDelay = 7500
ShrinkTime = 2500
  End
  Behavior = DeletionUpdate M2
MinLifetime = 10000
MaxLifetime = 10000
  End
End
Object Endless
  VisionRange = 150.0
  Behavior = DynamicShroudClearingRangeUpdate M1
ShrinkDelay = 7500
ShrinkTime = 2500
  End
End
Object Satellite
  VisionRange = 300.0
  Behavior = DynamicShroudClearingRangeUpdate M1
ShrinkDelay = 10000
ShrinkTime = 5000
GrowTime = 1000
GridDecalTemplate
  Texture = EXGrid
End
  End
  Behavior = DeletionUpdate M2
MinLifetime = 13000
MaxLifetime = 13000
  End
End
Object Lingers
  VisionRange = 150.0
  Behavior = DynamicShroudClearingRangeUpdate M1
ShrinkDelay = 7500
FinalVision = 50
  End
End
Object Late
  VisionRange = 150.0
  Behavior = DynamicShroudClearingRangeUpdate M1
GrowDelay = 500
GrowTime = 1000
ShrinkDelay = 1000
  End
End
Object Gone
  VisionRange = 150.0
  Behavior = DynamicShroudClearingRangeUpdate M1
ShrinkDelay = 7500
  End
  Behavior = DeletionUpdate M2
MinLifetime = 7000
MaxLifetime = 7000
  End
End
Object Blind
  Behavior = DynamicShroudClearingRangeUpdate M1
  End
End
Object Plain
  VisionRange = 150.0
End
"]);
    let scan = |name: &str| PingScan::of(ini.named(name).unwrap());
    let of = |range: i64, duration_ms| {
        Ok(PingScan {
            range: Num::int(range),
            duration_ms,
        })
    };
    assert_eq!(scan("Van"), of(150, 8333));
    assert_eq!(scan("Endless"), of(150, 8333));
    assert_eq!(scan("Satellite"), of(300, 10900));
    // One that shrinks to above 0, grows past its shrink, or goes before it shrinks holds
    // no scan; one of no range, or of no change, is no ping.
    for name in ["Lingers", "Late", "Gone"] {
        assert_eq!(scan(name), Err(PowerDropCause::Scan), "{name}");
    }
    for name in ["Blind", "Plain"] {
        assert_eq!(scan(name), Err(PowerDropCause::NoMarker), "{name}");
    }
}
