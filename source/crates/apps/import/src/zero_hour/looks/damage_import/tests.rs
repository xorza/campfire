use crate::pose::RigidPose;
use crate::zero_hour::format::ini::object_ini::ObjectFiles;
use crate::zero_hour::looks::model_nodes::PivotName;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::samples::declared;

use super::*;

/// A flammable bunker of a structure's body, whose transition plays a list at a place as it is
/// damaged, at a smoke bone drawn and at a bone no model holds as it is really damaged, and
/// makes debris as it falls to rubble, and plays a pristine list no state worsens to, for all
/// damage but water's; whose bones play a list once 3 s into its rubble and a system again and
/// again while it is damaged. A prop of no body that names no bone. A wall whose later list of a
/// slot replaces the earlier, whose thirteenth slot is none of its module's twelve, and whose
/// later filter refuses no damage.
const OBJECTS: &str = "Object Bunker
  Body = StructureBody B
    MaxHealth = 100
  End
  Behavior = FlammableUpdate F
  End
  Behavior = TransitionDamageFX T
    DamagedFXList1 = Loc: X:-7 Y:2 Z:1 FXList:FX_Hit
    ReallyDamagedParticleSystem1 = Bone:Smoke RandomBone:Yes PSys:SmokeBig
    ReallyDamagedParticleSystem2 = Bone:None RandomBone:No PSys:SmokeSmall
    RubbleOCL1 = Bone:Fire01 RandomBone:No OCL:OCL_Debris
    PristineFXList1 = Loc: X:0 Y:0 Z:0 FXList:FX_Never
    DamageFXTypes = ALL -WATER
  End
  Behavior = BoneFXUpdate U
    RubbleFXList1 = bone:Fire01 OnlyOnce:Yes 3000 3000 FXList:FX_Late
    DamagedParticleSystem1 = bone:FIRE02 OnlyOnce:No 100 300 PSys:Embers
  End
  Behavior = BoneFXDamage D
  End
End
Object Prop
End
Object Wall
  Behavior = TransitionDamageFX T
    DamagedFXList1 = Loc: X:0 Y:0 Z:0 FXList:FX_Old
    DamageFXTypes = ALL -WATER
    DamagedFXList1 = Loc: X:0 Y:0 Z:1 FXList:FX_New
    DamagedFXList13 = Loc: X:0 Y:0 Z:0 FXList:FX_Past
    DamageFXTypes = ALL
  End
End
";

/// A model of the pivots `names`, each at the root.
fn model(names: &[&str]) -> ModelNodes {
    let pivot = |name: &&str| PivotName {
        name: (*name).to_owned(),
        parent: None,
        pose: RigidPose::IDENTITY,
    };
    ModelNodes {
        sub_objects: Vec::new(),
        pivots: names.iter().map(pivot).collect(),
    }
}

#[test]
fn an_objects_damage_plays_at_its_bones_by_its_state_and_its_body_spreads_its_fires() {
    let mut files = ObjectFiles::default();
    files.read(OBJECTS.as_bytes()).unwrap();
    let objects = files.finish();
    let object = |name: &str| {
        objects
            .objects()
            .find(|object| object.name == name)
            .unwrap()
    };
    let small_fire = BodySystem {
        prefix: "FireS".to_owned(),
        system: "FireSmall".to_owned(),
        most: 2,
    };
    let medium_fire = BodySystem {
        prefix: "FireM".to_owned(),
        system: "FireMedium".to_owned(),
        most: 1,
    };
    let mut body: [BodySystem; 7] = Default::default();
    body[0] = small_fire;
    body[1] = medium_fire;
    let aflame = declared("aflame");
    let half = Num::from_bits(Num::ONE.to_bits() / 2);
    let tenth = Num::from_bits(Num::ONE.to_bits() / 10);
    let import = DamageImport {
        shares: [half, tenth],
        body: &body,
        aflame: &aflame,
    };

    let bunker = object("Bunker");
    let mut bones = DamageBones::of(bunker, &body);
    // Its first model holds two smokes in a row, the first fire and three small fires; its
    // second one smoke before its third, and the second fire.
    let first = model(&[
        "smoke01", "smoke02", "fire01", "fires01", "fires02", "fires03",
    ]);
    let second = model(&["smoke01", "smoke03", "fire02"]);
    bones.add(&first);
    bones.add(&second);
    let mut losses = LossLog::default();
    let look = import.look(bunker, &bones, &mut losses).unwrap().unwrap();
    let effect = |play, at, when| StageEffect { play, at, when };
    let list = |name: &str| StagePlay::List(declared(name));
    let system = |name: &str| StagePlay::System(declared(name));
    let node = |name: &str| StagePlace::Node(name.to_owned());
    let at_unit = StagePlace::Unit([Num::ZERO; 3]);
    let stages = [
        // Pristine: no list, as no state worsens to it.
        DamageStage {
            above: Some(half),
            effects: Vec::new(),
        },
        // Damaged: the list at (−7, 2, 1) of W3D's axes, (−7, 1, −2) of glTF's; the embers after
        // 100 to 300 ms, each a whole count of frames, again and again, at the second fire of
        // either case.
        DamageStage {
            above: Some(tenth),
            effects: vec![
                effect(
                    list("fx_hit"),
                    StagePlace::Unit([-7, 1, -2].map(Num::int)),
                    StageWhen::Falls,
                ),
                effect(
                    system("embers"),
                    node("fire02"),
                    StageWhen::Every {
                        delay_ms: [100, 300],
                    },
                ),
            ],
        },
        // Really damaged: the big smoke at one of the two smokes the first model holds in a row,
        // the small one at the unit, as no model holds `None`.
        DamageStage {
            above: Some(Num::ZERO),
            effects: vec![
                effect(
                    system("smokebig"),
                    StagePlace::AnyOf(vec!["smoke01".to_owned(), "smoke02".to_owned()]),
                    StageWhen::Falls,
                ),
                effect(system("smokesmall"), at_unit, StageWhen::Falls),
            ],
        },
        // Rubble: the late list once 3 s in, at the first fire; no debris.
        DamageStage {
            above: None,
            effects: vec![effect(
                list("fx_late"),
                node("fire01"),
                StageWhen::After {
                    delay_ms: [3000, 3000],
                },
            )],
        },
    ];
    assert_eq!(look.stages(), stages);
    // Its small fires spread over its three small fire bones, two while it does not burn and
    // four medium fires while it does; no medium fire, of no bone.
    let fires: Vec<String> = ["fires01", "fires02", "fires03"].map(str::to_owned).into();
    let spreads = [
        NodeSpread {
            system: declared("firesmall"),
            nodes: fires.clone(),
            most: NonZeroU8::new(2).unwrap(),
            tag: Some(TagWhen::Lacks(aflame.clone())),
        },
        NodeSpread {
            system: declared("firemedium"),
            nodes: fires,
            most: NonZeroU8::new(4).unwrap(),
            tag: Some(TagWhen::Holds(aflame.clone())),
        },
    ];
    assert_eq!(look.spreads(), spreads);
    let dropped: Vec<_> = losses
        .finish()
        .into_iter()
        .map(|loss| match loss {
            ImportLoss::Effect(dropped) => dropped,
            other => panic!("a damage drops effects alone, not {other:?}"),
        })
        .collect();
    assert_eq!(
        dropped,
        [
            Dropped::of("Bunker", EffectDropCause::DamageKinds),
            Dropped::of("Bunker", EffectDropCause::DamageCreation),
        ]
    );

    // A prop of no body and no damage plays nothing, its models' fires or not.
    let prop = object("Prop");
    let mut bones = DamageBones::of(prop, &body);
    assert_eq!(bones, DamageBones::default());
    bones.add(&first);
    let mut losses = LossLog::default();
    assert_eq!(import.look(prop, &bones, &mut losses).unwrap(), None);
    assert!(losses.finish().is_empty());

    // The wall plays its later list alone, and counts no filter.
    let wall = object("Wall");
    let mut losses = LossLog::default();
    let look = import.look(wall, &DamageBones::of(wall, &body), &mut losses);
    let look = look.unwrap().unwrap();
    let new = effect(
        list("fx_new"),
        StagePlace::Unit([0, 1, 0].map(Num::int)),
        StageWhen::Falls,
    );
    assert_eq!(look.stages()[1].effects, [new]);
    assert!(look.spreads().is_empty());
    assert!(losses.finish().is_empty());
}

#[test]
fn a_damage_field_of_a_word_its_parser_lacks_is_refused() {
    let refused = |field: &str| {
        let text =
            format!("Object Wall\n  Behavior = TransitionDamageFX T\n    {field}\n  End\nEnd\n");
        ObjectFiles::default().read(text.as_bytes()).is_err()
    };
    assert!(!refused("DamageFXTypes = NONE +WATER"));
    assert!(refused("DamageFXTypes = WATER"));
    assert!(!refused("DamagedFXList1 = Bone:A RandomBone:No FXList:FX"));
    assert!(refused(
        "DamagedFXList1 = Bone:A RandomBone:Maybe FXList:FX"
    ));
    assert!(refused("DamagedFXList1 = Bone:A FXList:FX"));
    assert!(refused("DamagedFXList1 = Bone:A RandomBone:No PSys:FX"));
}
