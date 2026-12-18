//! A simple polygon cut into triangles, as a mesh draws its area.

/// The triangles of the polygon of `points`, by their indices, counter-clockwise, its ears cut
/// off one after another (Eberly, *Triangulation by Ear Clipping*), each test exact on the
/// integer points: a corner whose two edges run on one line is dropped, as its ear has no area.
/// None for a polygon of no area, or one no ear is left to cut from, as one that crosses itself.
pub(crate) fn cut(points: &[[i32; 2]]) -> Option<Vec<[usize; 3]>> {
    let cross = |o: usize, a: usize, b: usize| {
        let [o, a, b] = [o, a, b].map(|at| points[at].map(i64::from));
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let count = points.len();
    let twice_area: i64 = (0..count)
        .map(|at| {
            let [a, b] = [points[at], points[(at + 1) % count]].map(|point| point.map(i64::from));
            a[0] * b[1] - a[1] * b[0]
        })
        .sum();
    if twice_area == 0 {
        return None;
    }
    let mut ring: Vec<usize> = (0..count).collect();
    if twice_area < 0 {
        ring.reverse();
    }
    let mut triangles = Vec::with_capacity(count.saturating_sub(2));
    // Each cut or drop takes a corner, so the ring empties within `count` steps of each a pass.
    while ring.len() > 3 {
        let len = ring.len();
        let corner = |at: usize| [ring[(at + len - 1) % len], ring[at], ring[(at + 1) % len]];
        let flat = (0..len).find(|&at| {
            let [prev, this, next] = corner(at);
            cross(prev, this, next) == 0
        });
        if let Some(at) = flat {
            ring.remove(at);
            continue;
        }
        let ear = (0..len).find(|&at| {
            let [prev, this, next] = corner(at);
            cross(prev, this, next) > 0
                && ring.iter().all(|&other| {
                    other == prev
                        || other == this
                        || other == next
                        || cross(prev, this, other) < 0
                        || cross(this, next, other) < 0
                        || cross(next, prev, other) < 0
                })
        })?;
        triangles.push(corner(ear));
        ring.remove(ear);
    }
    if let [a, b, c] = ring[..]
        && cross(a, b, c) > 0
    {
        triangles.push([a, b, c]);
    }
    Some(triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polygon_is_cut_into_its_ears_and_one_that_crosses_itself_is_not() {
        // A square clockwise, turned counter-clockwise to 3, 2, 1, 0: its first ear is the corner
        // at 3, between 0 and 2, as no other point lies in it; then the last three.
        let square = [[0, 0], [0, 10], [10, 10], [10, 0]];
        assert_eq!(cut(&square), Some(vec![[0, 3, 2], [2, 1, 0]]));
        // An L, concave at its corner 3, cuts into four ears.
        let l = [[0, 0], [20, 0], [20, 10], [10, 10], [10, 20], [0, 20]];
        let triangles = cut(&l).unwrap();
        // Every triangle is counter-clockwise and their areas sum to the L's, 300 units.
        let twice: i64 = triangles
            .iter()
            .map(|&[a, b, c]| {
                let [a, b, c] = [a, b, c].map(|at| l[at].map(i64::from));
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
            })
            .inspect(|&twice| assert!(twice > 0))
            .sum();
        assert_eq!(twice, 600);
        assert_eq!(triangles.len(), 4);
        // A point on an edge is dropped as flat: a triangle of four points is one triangle.
        assert_eq!(
            cut(&[[0, 0], [10, 0], [20, 0], [0, 10]]),
            Some(vec![[0, 2, 3]])
        );
        // A bow tie crosses itself, its area 0; a line has none.
        assert_eq!(cut(&[[0, 0], [10, 10], [10, 0], [0, 10]]), None);
        assert_eq!(cut(&[[0, 0], [10, 0], [20, 0]]), None);
    }
}
