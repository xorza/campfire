use bevy::ecs::change_detection::Mut;
use bevy::ecs::world::World;
use bevy::math::Vec3A;

use super::*;

/// Fills `quads`, as a frame's build does, with `count` squares of side 1 in the plane of
/// `x` and `y`, 2 apart along `x` from `at`.
fn fill(quads: &mut GroupQuads, count: u32, at: Vec3) {
    quads.positions.clear();
    quads.uvs.clear();
    quads.colors.clear();
    quads.indices.clear();
    for square in 0..count {
        #[expect(clippy::cast_precision_loss, reason = "a few squares")]
        let middle = at + Vec3::new(2.0 * square as f32, 0.0, 0.0);
        for [x, y] in [[-0.5, 0.5], [-0.5, -0.5], [0.5, -0.5], [0.5, 0.5]] {
            quads
                .positions
                .push((middle + Vec3::new(x, y, 0.0)).to_array());
            quads.uvs.push([0.0; 2]);
            quads.colors.push([1.0; 4]);
        }
        let first = 4 * square;
        quads
            .indices
            .extend([0, 1, 2, 0, 2, 3].map(|at| first + at));
    }
}

/// A world of meshes, a group and the scratch a frame fills for it.
struct Drawing {
    world: World,
    group: GroupMesh,
    scratch: GroupQuads,
}

impl Drawing {
    fn new(kind: GroupKind) -> Self {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        Self {
            world,
            group: GroupMesh::new(Handle::default(), kind),
            scratch: GroupQuads::default(),
        }
    }

    /// A frame that draws `count` squares from (100, 0, 50).
    fn frame(&mut self, count: u32) {
        self.frame_from(count, Vec3::new(100.0, 0.0, 50.0));
    }

    /// A frame that draws `count` squares from `at`.
    fn frame_from(&mut self, count: u32, at: Vec3) {
        fill(&mut self.scratch, count, at);
        let Self {
            world,
            group,
            scratch,
        } = self;
        world.resource_scope(|world, mut meshes: Mut<'_, Assets<Mesh>>| {
            group.show(scratch, &mut meshes, &mut world.commands());
        });
        world.flush();
    }

    /// The group's entity; none before it is made.
    fn entity(&mut self) -> Option<Entity> {
        let mut drawn = self.world.query_filtered::<Entity, With<Mesh3d>>();
        drawn.iter(&self.world).next()
    }

    /// The vertices its mesh holds, those its scratch holds, and the capacities of the two
    /// buffers of positions, the smaller first.
    fn sizes(&mut self) -> ([usize; 2], [usize; 2]) {
        let entity = self.entity().unwrap();
        let handle = &self.world.get::<Mesh3d>(entity).unwrap().0;
        let mesh = self.world.resource::<Assets<Mesh>>().get(handle).unwrap();
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("a mesh of positions");
        };
        let mut capacities = [positions.capacity(), self.scratch.positions.capacity()];
        capacities.sort_unstable();
        (
            [mesh.count_vertices(), self.scratch.positions.len()],
            capacities,
        )
    }
}

#[test]
fn a_groups_mesh_takes_its_quads_buffers_and_gives_its_last_frames() {
    let mut drawing = Drawing::new(GroupKind::Particles);
    // No quad, no mesh. Its first 3 squares make its mesh of their buffers, 12 vertices,
    // and leave the scratch none.
    drawing.frame(0);
    assert_eq!(drawing.entity(), None);
    drawing.frame(3);
    let entity = drawing.entity().unwrap();
    assert_eq!(drawing.sizes().0, [12, 0]);
    // Then 5: the mesh holds their 20 vertices, and the scratch the 12 of the frame before.
    drawing.frame(5);
    assert_eq!(drawing.sizes().0, [20, 12]);
    // Both buffers held 20 after a second frame of 5, so a third grows neither.
    drawing.frame(5);
    let (sizes, capacities) = drawing.sizes();
    assert_eq!(sizes, [20, 20]);
    drawing.frame(5);
    assert_eq!(drawing.sizes(), ([20, 20], capacities));
    // A group that empties is hidden, its mesh as it was, and shown again of the same
    // entity.
    let shown = |drawing: &Drawing| drawing.world.get::<Visibility>(entity).copied();
    assert_eq!(shown(&drawing), Some(Visibility::Inherited));
    drawing.frame(0);
    assert_eq!(shown(&drawing), Some(Visibility::Hidden));
    assert_eq!(drawing.sizes().0, [20, 0]);
    drawing.frame(0);
    assert_eq!(shown(&drawing), Some(Visibility::Hidden));
    drawing.frame(2);
    assert_eq!(shown(&drawing), Some(Visibility::Inherited));
    assert_eq!(drawing.entity(), Some(entity));
    // Its 2 squares take the place of the 20 vertices its mesh kept while it was hidden.
    assert_eq!(drawing.sizes().0, [8, 20]);
}

#[test]
fn a_group_of_particles_holds_the_box_about_them_and_marks_are_never_culled() {
    // 3 squares of side 1, 2 apart from (100, 0, 50): from 99.5 to 104.5 along `x` and from
    // −0.5 to 0.5 along `y`, flat at 50; then 1 square.
    let mut drawing = Drawing::new(GroupKind::Particles);
    drawing.frame(3);
    let entity = drawing.entity().unwrap();
    let world = &drawing.world;
    let bounds = |world: &World| *world.get::<Aabb>(entity).unwrap();
    assert_eq!(bounds(world).center, Vec3A::new(102.0, 0.0, 50.0));
    assert_eq!(bounds(world).half_extents, Vec3A::new(2.5, 0.5, 0.0));
    assert!(world.get::<NoAutoAabb>(entity).is_some());
    assert!(world.get::<NoFrustumCulling>(entity).is_none());
    assert!(world.get::<NotShadowReceiver>(entity).is_some());
    drawing.frame(1);
    assert_eq!(bounds(&drawing.world).center, Vec3A::new(100.0, 0.0, 50.0));
    assert_eq!(
        bounds(&drawing.world).half_extents,
        Vec3A::new(0.5, 0.5, 0.0)
    );
    // Across the map's origin, from (−3, 0, −5): from −3.5 to 1.5 along `x`, its middle at −1,
    // so the transparent phase orders the group by where its particles are on either side.
    drawing.frame_from(3, Vec3::new(-3.0, 0.0, -5.0));
    assert_eq!(bounds(&drawing.world).center, Vec3A::new(-1.0, 0.0, -5.0));
    assert_eq!(
        bounds(&drawing.world).half_extents,
        Vec3A::new(2.5, 0.5, 0.0)
    );
    // Marks take the ground's shadows, and hold no box.
    let mut marks = Drawing::new(GroupKind::Marks);
    marks.frame(3);
    let entity = marks.entity().unwrap();
    assert!(marks.world.get::<NoFrustumCulling>(entity).is_some());
    assert!(marks.world.get::<Aabb>(entity).is_none());
    assert!(marks.world.get::<NotShadowReceiver>(entity).is_none());
}
