use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, IniText};

/// The road types and the bridge templates of Zero Hour's `Roads.ini` files, as
/// `TerrainRoadCollection` reads them, each in the order it is read.
#[derive(Debug, Default)]
pub(crate) struct RoadsIni {
    roads: Vec<RoadIni>,
    bridges: Vec<BridgeIni>,
    /// The roads and bridges read, whose count numbers the next.
    read: u32,
}

/// A road type: its id, the game's, counting the roads and bridges from 1 in the order they are
/// read (`TerrainRoadCollection::m_idCounter`); its name, as the INI writes it, which a map's road
/// names exactly; its texture's file; `RoadWidth`, in world units; and `RoadWidthInTexture`, the
/// share of its width the texture draws across it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RoadIni {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) texture: String,
    pub(crate) width: f32,
    pub(crate) width_in_texture: f32,
}

/// A bridge template: its name, which a drawn bridge's ends and a landmark bridge's object name
/// exactly (`findBridge`); `BridgeScale`, which scales its model across and up; its model's
/// render object, `BridgeModelName`; the texture its model is drawn with, `Texture`; and the
/// object of each tower of a landmark bridge, `TowerObjectNameFromLeft`, `FromRight`, `ToLeft`
/// and `ToRight` in that order (`BridgeTowerType`), none for a name not given.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BridgeIni {
    pub(crate) name: String,
    pub(crate) scale: f32,
    pub(crate) model: String,
    pub(crate) texture: String,
    pub(crate) towers: [Option<String>; 4],
}

impl RoadIni {
    /// Whether its widths lay a texture: each positive and finite, as one of none, below 0 or
    /// not finite repeats the texture without end along the road.
    pub(crate) fn lays(&self) -> bool {
        [self.width, self.width_in_texture]
            .iter()
            .all(|&width| width.is_finite() && width > 0.0)
    }
}

/// A road type of a `RoadsIni`, by its place in the order the types are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RoadId(pub(crate) usize);

/// The type whose fields a new type starts with.
const DEFAULT: &str = "DefaultRoad";
/// The template whose scale, model and texture a new bridge template starts with
/// (`TerrainRoadCollection::newBridge`).
const DEFAULT_BRIDGE: &str = "DefaultBridge";
/// The id of the type the game gives a segment before it looks its template up
/// (`W3DRoadBuffer::addMapObjects`).
const UNTYPED: u32 = 1;

impl RoadsIni {
    /// Reads one INI file, adding its road types and bridge templates to those read before: a new
    /// road starts with `DefaultRoad`'s fields and a new bridge with `DefaultBridge`'s scale, model
    /// and texture, or with none, and a name read before of its kind is an error, as
    /// `parseTerrainRoadDefinition` and `parseTerrainBridgeDefinition` throw on it.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes).lines().blocks(BlockKinds::Any) {
            let block = block?;
            match block.head.word() {
                "road" => {}
                "bridge" => {
                    let name = block.name()?;
                    if self.bridge(name).is_some() {
                        return Err(IniError::Redefined {
                            line: block.head.number,
                        });
                    }
                    self.read += 1;
                    let mut bridge = BridgeIni {
                        name: name.to_owned(),
                        scale: 1.0,
                        model: String::new(),
                        texture: String::new(),
                        towers: Default::default(),
                    };
                    if let Some(default) = self.bridge(DEFAULT_BRIDGE) {
                        bridge.scale = default.scale;
                        default.model.clone_into(&mut bridge.model);
                        default.texture.clone_into(&mut bridge.texture);
                    }
                    for line in &block.fields {
                        let tower = match line.word() {
                            "bridgescale" => {
                                bridge.scale = line.real()?;
                                continue;
                            }
                            "bridgemodelname" => {
                                line.value()?.clone_into(&mut bridge.model);
                                continue;
                            }
                            "texture" => {
                                line.value()?.clone_into(&mut bridge.texture);
                                continue;
                            }
                            "towerobjectnamefromleft" => 0,
                            "towerobjectnamefromright" => 1,
                            "towerobjectnametoleft" => 2,
                            "towerobjectnametoright" => 3,
                            _ => continue,
                        };
                        bridge.towers[tower] = Some(line.value()?.to_owned());
                    }
                    self.bridges.push(bridge);
                    continue;
                }
                _ => continue,
            }
            let name = block.name()?;
            if self.road(name).is_some() {
                return Err(IniError::Redefined {
                    line: block.head.number,
                });
            }
            self.read += 1;
            let mut road = self.road(DEFAULT).map_or_else(
                || RoadIni {
                    id: 0,
                    name: String::new(),
                    texture: String::new(),
                    width: 0.0,
                    width_in_texture: 0.0,
                },
                |id| self[id].clone(),
            );
            road.id = self.read;
            name.clone_into(&mut road.name);
            for line in &block.fields {
                match line.word() {
                    "texture" => line.value()?.clone_into(&mut road.texture),
                    "roadwidth" => road.width = line.real()?,
                    "roadwidthintexture" => road.width_in_texture = line.real()?,
                    _ => {}
                }
            }
            self.roads.push(road);
        }
        Ok(())
    }

    /// The type of the name `name`, matched of its case, as `findRoad` compares a map road's
    /// template; none for a name no type has.
    pub(crate) fn road(&self, name: &str) -> Option<RoadId> {
        self.roads
            .iter()
            .position(|road| road.name == name)
            .map(RoadId)
    }

    /// The bridge template of the name `name`, matched of its case, as `findBridge` compares it;
    /// none for a name no template has.
    pub(crate) fn bridge(&self, name: &str) -> Option<&BridgeIni> {
        self.bridges.iter().find(|bridge| bridge.name == name)
    }

    /// The type the game gives a map's road whose template no type names, the one of id 1
    /// (09-zero-hour.md, A road's type is `Roads.ini`'s); none when that is a bridge, or no type.
    pub(crate) fn untyped(&self) -> Option<RoadId> {
        self.roads
            .iter()
            .position(|road| road.id == UNTYPED)
            .map(RoadId)
    }
}

impl std::ops::Index<RoadId> for RoadsIni {
    type Output = RoadIni;

    fn index(&self, RoadId(at): RoadId) -> &RoadIni {
        &self.roads[at]
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// Two road types, a gravel road and a sidewalk, and a bridge.
    pub(crate) const ROADS: &str = "Road GravelRoad\n  Texture = TRGravelRoad.tga\n  \
        RoadWidth = 35.0\n  RoadWidthInTexture = 0.9\nEnd\nBridge Wooden\n  Texture = W.tga\n\
        End\nRoad Sidewalk\n  Texture = TRSidewalk.tga\n  RoadWidth = 24\n  \
        RoadWidthInTexture = .95\nEnd\n";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::roads_ini::samples::ROADS;

    #[test]
    fn a_road_or_a_bridge_takes_its_fields_the_default_s_first_and_a_name_read_again_is_refused() {
        let mut ini = RoadsIni::default();
        ini.read(ROADS.as_bytes()).unwrap();
        assert_eq!(ini.roads.len(), 2);
        let gravel = ini.road("GravelRoad").unwrap();
        assert_eq!(gravel, RoadId(0));
        assert_eq!(
            ini[gravel],
            RoadIni {
                id: 1,
                name: "GravelRoad".to_owned(),
                texture: "TRGravelRoad.tga".to_owned(),
                width: 35.0,
                width_in_texture: 0.9,
            }
        );
        // The bridge read between them takes id 2, so the sidewalk 3.
        let sidewalk = &ini[ini.road("Sidewalk").unwrap()];
        assert_eq!((sidewalk.id, sidewalk.width_in_texture), (3, 0.95));
        // A road of no type is the type of id 1, the gravel road.
        assert_eq!(ini.untyped(), Some(gravel));
        // Names match of their case; a bridge is no road.
        assert_eq!(ini.road("gravelroad"), None);
        assert_eq!(ini.road("Wooden"), None);
        assert_eq!(ini.road(""), None);

        // A type read after `DefaultRoad` starts with its fields, one read before with none.
        let mut ini = RoadsIni::default();
        ini.read(b"Road Before\nEnd\nRoad DefaultRoad\n  Texture = D.tga\n  RoadWidth = 48\n  RoadWidthInTexture = 0.8\nEnd\nRoad After\n  RoadWidth = 30\nEnd\n")
            .unwrap();
        let fields = |name: &str| {
            let road = &ini[ini.road(name).unwrap()];
            (road.texture.as_str(), road.width, road.width_in_texture)
        };
        assert_eq!(fields("Before"), ("", 0.0, 0.0));
        assert_eq!(fields("After"), ("D.tga", 30.0, 0.8));
        // One of no width lays no texture, as one below 0 or not finite does; the default's
        // widths lay it.
        let lays = |name: &str| ini[ini.road(name).unwrap()].lays();
        assert!(!lays("Before") && lays("After"));
        let widths = [
            (-1.0, 0.8),
            (f32::NAN, 0.8),
            (30.0, f32::INFINITY),
            (30.0, 0.0),
        ];
        for (width, width_in_texture) in widths {
            let road = RoadIni {
                width,
                width_in_texture,
                ..ini[ini.road("After").unwrap()].clone()
            };
            assert!(!road.lays(), "{width} {width_in_texture}");
        }
        // Of a second file, the ids count on from the first's: 4 and 5.
        ini.read(b"Bridge B\nEnd\nRoad Later\nEnd\n").unwrap();
        assert_eq!(ini[ini.road("Later").unwrap()].id, 5);

        // A bridge first leaves no road of id 1.
        let mut ini = RoadsIni::default();
        ini.read(b"Bridge B\nEnd\nRoad R\nEnd\n").unwrap();
        assert_eq!(ini.untyped(), None);

        // A bridge takes its fields, `DefaultBridge`'s scale, model and texture first, and no
        // tower of it; one read before it, the scale 1 and nothing else.
        let mut ini = RoadsIni::default();
        ini.read(b"Bridge Before\nEnd\nBridge DefaultBridge\n  Texture = D.tga\n  BridgeScale = 0.5\n  BridgeModelName = Dm\n  TowerObjectNameToLeft = T\nEnd\nBridge Iron\n  BridgeScale = 0.85\n  BridgeModelName = TBDoubWide\n  TowerObjectNameFromLeft = L1\n  TowerObjectNameToRight = R2\nEnd\nBridge Plain\nEnd\n")
            .unwrap();
        let before = ini.bridge("Before").unwrap();
        assert_eq!(
            (before.scale, &*before.model, &*before.texture),
            (1.0, "", "")
        );
        assert_eq!(
            ini.bridge("Iron").unwrap(),
            &BridgeIni {
                name: "Iron".to_owned(),
                scale: 0.85,
                model: "TBDoubWide".to_owned(),
                texture: "D.tga".to_owned(),
                towers: [Some("L1".to_owned()), None, None, Some("R2".to_owned())],
            }
        );
        let plain = ini.bridge("Plain").unwrap();
        assert_eq!(
            (plain.scale, &*plain.model, &*plain.texture, &plain.towers),
            (0.5, "Dm", "D.tga", &[None, None, None, None])
        );
        // Names match of their case, and a road is no bridge.
        assert_eq!(ini.bridge("iron"), None);
        assert_eq!(RoadsIni::default().bridge("Wooden"), None);
        let mut roads = RoadsIni::default();
        roads.read(ROADS.as_bytes()).unwrap();
        assert_eq!(roads.bridge("Wooden").unwrap().texture, "W.tga");
        assert_eq!(roads.bridge("GravelRoad"), None);

        let fails = |text: &[u8]| RoadsIni::default().read(text).unwrap_err();
        assert_eq!(
            fails(b"Bridge A\nEnd\nRoad B\nEnd\nBridge A\nEnd\n"),
            IniError::Redefined { line: 5 }
        );
        assert_eq!(
            fails(b"Road A\nEnd\nRoad A\nEnd\n"),
            IniError::Redefined { line: 3 }
        );
        assert_eq!(fails(b"Road\nEnd\n"), IniError::NoName { line: 1 });
        assert!(matches!(
            fails(b"Road A\n  RoadWidth = wide\nEnd\n"),
            IniError::Real { line: 2, .. }
        ));
    }
}
