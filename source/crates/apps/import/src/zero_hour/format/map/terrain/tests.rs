use super::*;

/// A class of `tiles` tiles from `first_tile`, `width` to a row.
fn class(first_tile: u32, tiles: u32, width: u32) -> TextureClass {
    TextureClass {
        first_tile,
        tiles,
        width,
        name: "Sand".to_owned(),
    }
}

/// A terrain of 2 × 2 cells, each naming each list's one entry, of two classes of a tile each.
fn fields() -> TerrainFields {
    let cell = TerrainCell {
        tile: 7,
        blend: Some(0),
        extra_blend: None,
        cliff_uv: Some(0),
        cliff: true,
    };
    TerrainFields {
        cells: vec![cell; 4],
        tiles: 2,
        classes: vec![class(0, 1, 1), class(1, 1, 1)],
        edge_tiles: 0,
        edge_classes: Vec::new(),
        blends: vec![BlendTile {
            tile: 4,
            shape: BlendShape::LeftDiagonal { long: true },
            inverted: true,
            flipped: false,
            custom_edge: None,
        }],
        cliffs: vec![CliffUv {
            tile: 0,
            corners: [[0.0, 1.0], [0.0, 0.0], [1.5, 0.0], [1.5, 1.0]],
            flip: false,
            mutant: true,
        }],
    }
}

#[test]
fn a_terrain_holds_only_with_each_index_in_its_list() {
    let fields = fields();
    assert_eq!(Terrain::new(fields.clone(), 2).unwrap().fields(), &fields);
    // Tile 7 is source tile 1 of 2; tile 8 would be source tile 2. Each list holds one entry,
    // so index 1 is past it.
    let with = |change: fn(&mut TerrainFields)| {
        let mut fields = fields.clone();
        change(&mut fields);
        Terrain::new(fields, 2).unwrap_err()
    };
    assert_eq!(
        with(|fields| fields.cells.pop().map(drop).unwrap()),
        TerrainError::Shape
    );
    assert_eq!(
        Terrain::new(fields.clone(), 0).unwrap_err(),
        TerrainError::Shape
    );
    assert_eq!(
        with(|fields| fields.cells[3].tile = 8),
        TerrainError::Tile(8)
    );
    assert_eq!(
        with(|fields| fields.cells[1].blend = Some(1)),
        TerrainError::Blend(1)
    );
    assert_eq!(
        with(|fields| fields.cells[2].extra_blend = Some(1)),
        TerrainError::Blend(1)
    );
    assert_eq!(
        with(|fields| fields.cells[0].cliff_uv = Some(1)),
        TerrainError::CliffUv(1)
    );
    assert_eq!(
        with(|fields| fields.blends[0].tile = 9),
        TerrainError::Tile(9)
    );
    assert_eq!(
        with(|fields| fields.blends[0].custom_edge = Some(0)),
        TerrainError::EdgeClass(0)
    );
    assert_eq!(
        with(|fields| fields.cliffs[0].tile = 12),
        TerrainError::Tile(12)
    );
    // A class of the atlas's 28 tiles a side holds, its 784 tiles before the second class's
    // one; of 29, past its grid, not.
    let mut widest = fields.clone();
    widest.tiles = 785;
    widest.classes = vec![class(0, 784, 28), class(784, 1, 1)];
    assert!(Terrain::new(widest, 2).is_ok());
    let wide = |width| with_width(&fields, width);
    assert_eq!(wide(29), TerrainError::ClassWidth(0));
    assert_eq!(wide(u32::MAX), TerrainError::ClassWidth(0));
    // The first class's tile 0 and the second's tile 1 are the terrain's 2; the second from 2
    // would reach a third.
    assert_eq!(
        with(|fields| fields.classes[1].first_tile = 2),
        TerrainError::Class(1)
    );
    // A class holds its width squared of tiles, which the atlas places as a square from its
    // first: one of width 2 and 3 tiles would leave the next class's first tile its fourth
    // square, and one of width 1 and 2 tiles would take none for its second.
    let mut short = fields.clone();
    short.tiles = 4;
    short.classes = vec![class(0, 3, 2), class(3, 1, 1)];
    assert_eq!(
        Terrain::new(short, 2).unwrap_err(),
        TerrainError::ClassTiles(0)
    );
    assert_eq!(
        with(|fields| fields.classes = vec![class(0, 2, 1)]),
        TerrainError::ClassTiles(0)
    );
    // An edge class reaches past the edge tiles, of which the terrain holds none; within them,
    // it is no wider than the atlas holds, of any count of tiles.
    assert_eq!(
        with(|fields| fields.edge_classes.push(class(0, 1, 1))),
        TerrainError::EdgeClassTiles(0)
    );
    let edged = |width| {
        let mut fields = fields.clone();
        fields.edge_tiles = 3;
        fields.edge_classes = vec![class(0, 3, width)];
        Terrain::new(fields, 2)
    };
    assert!(edged(28).is_ok());
    assert_eq!(edged(29).unwrap_err(), TerrainError::EdgeClassWidth(0));
    // A cliff's corners are finite.
    assert_eq!(
        with(|fields| fields.cliffs[0].corners[2][1] = f32::NAN),
        TerrainError::CliffUvNotFinite(0)
    );
    assert_eq!(
        with(|fields| fields.cliffs[0].corners[0][0] = f32::INFINITY),
        TerrainError::CliffUvNotFinite(0)
    );
}

/// The error of `fields` with its first class `width` tiles a side.
fn with_width(fields: &TerrainFields, width: u32) -> TerrainError {
    let mut fields = fields.clone();
    fields.classes[0].width = width;
    Terrain::new(fields, 2).unwrap_err()
}
