use bevy_math::{Mat3, Vec3};

use crate::pose::RigidPose;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::w3d::w3d_mesh::W3dMesh;
use crate::zero_hour::looks::model_assets::ModelAssets;
use crate::zero_hour::looks::model_import::{Found, RenderObject};

/// A bridge template's model as `W3DBridge::load` takes it: its left section, and its span and its
/// right section where it has them, each placed in the model by its sub-object's transform; the
/// sides of its left section, which every section is taken to share; the least and greatest `x`
/// of each section, the span's and the right's the left's greatest of a model that lacks either;
/// and whether its span repeats along a bridge, of a model of all three whose sections overlap by
/// no more than 5 % of its length, and of a span of some length.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BridgeModel {
    left: BridgeSection,
    span: Option<BridgeSection>,
    right: Option<BridgeSection>,
    sides: [f32; 2],
    left_x: [f32; 2],
    span_x: [f32; 2],
    right_x: [f32; 2],
    repeats: bool,
}

/// A section of a bridge's model: each vertex placed and each normal turned by its sub-object's
/// transform, in the game's frame, each vertex's texture coordinates of its first pass as the game
/// reads them, and its triangles.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BridgeSection {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    coordinates: Vec<[f32; 2]>,
    triangles: Vec<[u32; 3]>,
}

/// A bridge as its model lays it: its two ends in the game's frame, `from` and `to`, and its
/// template's `BridgeScale`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BridgeEnds {
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    pub(crate) scale: f32,
}

/// Where a bridge's deck lies, as `W3DBridge::getBridgeInfo` gives it: the middle of each end
/// between its sides, in the game's frame, and its width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BridgeDeck {
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    pub(crate) width: f32,
}

/// The sections of a map's bridges, laid one after another: their vertices and normals in the
/// game's frame, each vertex's texture coordinates, and their triangles. It holds every section,
/// as no budget of the original's buffer of what a view draws is the map's
/// (09-zero-hour.md, A drawn bridge is a map's deck and a map's model).
#[derive(Debug, Default)]
pub(crate) struct LaidSections {
    pub(crate) positions: Vec<Vec3>,
    pub(crate) normals: Vec<Vec3>,
    pub(crate) coordinates: Vec<[f32; 2]>,
    pub(crate) triangles: Vec<[u32; 3]>,
}

/// The parts of a bridge's model, as `W3DBridge::load` names its sub-objects.
const LEFT: &str = "bridge_left";
const SPAN: &str = "bridge_span";
const RIGHT: &str = "bridge_right";

/// The share of its length by which a model's sections may overlap and still repeat its span.
const OVERLAP: f32 = 0.05;

/// The vertices the original's buffer of bridges holds of what a view draws (`MAX_BRIDGE_VERTEX`).
const MOST_VERTICES: usize = 12_000;

impl BridgeModel {
    /// The model `name`, a render object's name as a template writes it, of `assets`, which reads
    /// its files: none when no file holds it or its left section, as `W3DBridge::load` then fails.
    /// A section is the render object of the model's name, `.` and its part, at no transform, a
    /// mesh; or, as `W3DBridge::load` walks the sub-objects, of the name of each sub-object whose
    /// name starts with that name or the last such sub-object's, at its transform.
    pub(crate) fn load(
        name: &str,
        assets: &mut ModelAssets<'_>,
    ) -> Result<Option<Self>, ZeroHourError> {
        let name = name.to_ascii_lowercase();
        RenderObject::load(&name, assets)?;
        let assets = &*assets;
        let error = |error| ZeroHourError::Model {
            model: name.clone(),
            error,
        };
        let Found::Object(object) = RenderObject::find(&name, assets).map_err(error)? else {
            return Ok(None);
        };
        let subs = object.sub_objects().map_err(error)?;
        let section = |part: &str| -> Result<Option<BridgeSection>, ZeroHourError> {
            let named = format!("{name}.{part}");
            let mut own = (named.as_str(), RigidPose::IDENTITY);
            for &(sub, pose) in &subs {
                if sub.starts_with(own.0) {
                    own = (sub, pose);
                }
            }
            let (own, pose) = own;
            Ok(match RenderObject::find(own, assets).map_err(error)? {
                Found::Object(RenderObject::Mesh(mesh)) => Some(BridgeSection::of(mesh, pose)),
                _ => None,
            })
        };
        let Some(left) = section(LEFT)? else {
            return Ok(None);
        };
        Ok(Some(Self::of(left, section(SPAN)?, section(RIGHT)?)))
    }

    /// The model of `left`, `span` and `right`, its extents measured as `W3DBridge::load`
    /// measures them.
    fn of(left: BridgeSection, span: Option<BridgeSection>, right: Option<BridgeSection>) -> Self {
        let left_x = left.extent(0);
        let sides = left.extent(1);
        let (span_x, right_x) = match (&span, &right) {
            (Some(span), Some(right)) => (span.extent(0), right.extent(0)),
            _ => ([left_x[1]; 2], [left_x[1]; 2]),
        };
        let allowed = OVERLAP * Self::length_of(left_x, right_x);
        let repeats = span.is_some()
            && right.is_some()
            && left_x[1] <= span_x[0] + allowed
            && right_x[0] >= span_x[1] - allowed
            && right_x[0] - left_x[1] > 0.0;
        Self {
            left,
            span,
            right,
            sides,
            left_x,
            span_x,
            right_x,
            repeats,
        }
    }

    /// The most spans a bridge of it lays: as many as `MAX_BRIDGE_VERTEX`, the vertices the
    /// original's buffer holds of what a view draws, holds beside its two ends, so no bridge lays
    /// more than the original draws of it.
    fn most_spans(&self) -> u32 {
        let ends = self.left.positions.len()
            + self.right.as_ref().map_or(0, |right| right.positions.len());
        let span = self
            .span
            .as_ref()
            .map_or(0, |span| span.positions.len())
            .max(1);
        let spans = MOST_VERTICES.saturating_sub(ends) / span;
        u32::try_from(spans).expect("a count below `MOST_VERTICES` fits a u32")
    }

    /// Its length, from its left section's least `x` to its right's greatest, 1 at least.
    fn length_of(left_x: [f32; 2], right_x: [f32; 2]) -> f32 {
        (right_x[1] - left_x[0]).max(1.0)
    }

    /// The deck of the bridge `ends`: each end moved across to the middle of the sides, which
    /// stand at its sides' `y` times its scale to the left of the line from its start to its end,
    /// and as wide as they are apart.
    pub(crate) fn deck(&self, ends: BridgeEnds) -> BridgeDeck {
        let BridgeEnds { from, to, scale } = ends;
        let along = to - from;
        let across = Vec3::new(-along.y, along.x, 0.0).normalize_or_zero();
        let [right, left] = self.sides;
        let middle = across * (f32::midpoint(left, right) * scale);
        BridgeDeck {
            from: from + middle,
            to: to + middle,
            width: (left - right) * scale,
        }
    }

    /// Lays the sections of the bridge `ends` into `laid`, as `W3DBridge::getIndicesNVertices`
    /// lays them: of a model of no span, its left section alone, stretched from end to end; else
    /// its left section from its start, as many spans as fill its length, or one where the span
    /// does not repeat, and its right section, all stretched along to reach its end. Each is
    /// scaled across and up by its scale, and stands square to its line as it rises, as the
    /// original stands a bridge along `x` (09-zero-hour.md, A drawn bridge stands square to its
    /// line). The ends lie apart on the ground plane, as a deck's do.
    pub(crate) fn lay(&self, ends: BridgeEnds, laid: &mut LaidSections) {
        let BridgeEnds { from, to, scale } = ends;
        let mut along = to - from;
        if along.length_squared() < 1.0 {
            along = along.normalize();
        }
        let flat = Vec3::new(along.x, along.y, 0.0).normalize();
        let across = Vec3::new(-flat.y, flat.x, 0.0) * scale;
        let length = along.length();
        let rise = along.z / length;
        let up = (Vec3::new(0.0, 0.0, (1.0 - rise * rise).sqrt()) - flat * rise) * scale;
        let offset = -self.left_x[0];
        let model_length = Self::length_of(self.left_x, self.right_x);
        let Some(span) = &self.span else {
            let frame = Mat3::from_cols(along / model_length, across, up);
            laid.section(&self.left, frame, offset, from);
            return;
        };
        let span_length = self.right_x[0] - self.left_x[1];
        let spans = if self.repeats {
            let spannable = length - (model_length - span_length);
            let spans = ((spannable + span_length / 2.0) / span_length).floor();
            #[expect(
                clippy::cast_sign_loss,
                reason = "a count below 0 is none, as `numSpans` is, and one past a `u32` saturates"
            )]
            let spans = spans.max(0.0) as u32;
            spans.min(self.most_spans())
        } else {
            1
        };
        let bridge_length = model_length + (spans as f32 - 1.0) * span_length;
        let frame = Mat3::from_cols(along / bridge_length, across, up);
        laid.section(&self.left, frame, offset, from);
        for at in 0..spans {
            laid.section(span, frame, offset + at as f32 * span_length, from);
        }
        if let Some(right) = &self.right {
            let offset = offset + (spans as f32 - 1.0) * span_length;
            laid.section(right, frame, offset, from);
        }
    }
}

impl BridgeSection {
    /// The section of `mesh`, placed by `pose`.
    fn of(mesh: &W3dMesh, pose: RigidPose) -> Self {
        let vertices = mesh.positions.len();
        let coordinates = mesh
            .passes
            .first()
            .and_then(|pass| pass.stage.as_ref())
            .map_or_else(
                || vec![[0.0; 2]; vertices],
                |stage| stage.game_coordinates(vertices),
            );
        Self {
            positions: (mesh.positions.iter())
                .map(|&position| pose.place(Vec3::from_array(position)))
                .collect(),
            normals: (mesh.normals.iter())
                .map(|&normal| pose.rotate(Vec3::from_array(normal)))
                .collect(),
            coordinates,
            triangles: mesh.triangles.clone(),
        }
    }

    /// The least and greatest of its vertices along `axis`.
    fn extent(&self, axis: usize) -> [f32; 2] {
        self.positions
            .iter()
            .fold([f32::MAX, -f32::MAX], |[low, high], position| {
                [low.min(position[axis]), high.max(position[axis])]
            })
    }
}

impl LaidSections {
    /// Lays `section` at `start`, each vertex's `x` moved by `offset`, then each axis taken by
    /// the column of `frame`, and each normal by its inverse transpose.
    fn section(&mut self, section: &BridgeSection, frame: Mat3, offset: f32, start: Vec3) {
        let first = u32::try_from(self.positions.len()).expect("a map's bridges' vertices fit u32");
        let turn = frame.inverse().transpose();
        debug_assert!(
            turn.is_finite(),
            "a bridge's frame of ends apart is invertible"
        );
        self.positions.extend(
            (section.positions.iter())
                .map(|&vertex| start + frame * Vec3::new(vertex.x + offset, vertex.y, vertex.z)),
        );
        self.normals
            .extend((section.normals.iter()).map(|&normal| (turn * normal).normalize_or_zero()));
        self.coordinates.extend_from_slice(&section.coordinates);
        self.triangles.extend(
            (section.triangles.iter()).map(|triangle| triangle.map(|corner| first + corner)),
        );
    }
}

#[cfg(test)]
pub(crate) mod samples;

#[cfg(test)]
mod tests;
