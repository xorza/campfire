//! The order of a primitive's triangles that a GPU's cache of transformed vertices misses least
//! in, by the vertex cache optimizer of meshoptimizer (`src/vcacheoptimizer.cpp` of
//! `github.com/zeux/meshoptimizer`, under the MIT license), after Forsyth's Linear-Speed Vertex
//! Cache Optimisation: each vertex scores by its
//! place in a simulated cache and by the count of its triangles left, the triangle of the
//! greatest sum among those that touch the cache is drawn next, and the first one left of the
//! input when none touches it. Its scores are meshoptimizer's tables in thousandths, so every OS
//! adds the same integers (09-zero-hour.md, An opaque primitive's triangles go in vertex cache
//! order).

/// The vertices the simulated cache holds; a primitive of no more fits it whole, in any order.
pub(super) const SIZE: usize = 16;

/// A vertex's score by its place in the cache, from the newest, after its score outside it:
/// meshoptimizer's `kVertexScoreTable.cache`, "tuned to minimize the ACMR of a GPU that has a
/// cache profile similar to NVidia and AMD", in thousandths.
const PLACE_SCORES: [i32; 1 + SIZE] = [
    0, 779, 791, 789, 981, 843, 726, 847, 882, 867, 799, 642, 613, 600, 568, 372, 234,
];

/// A vertex's score by the count of its triangles left, the last for that count or more:
/// meshoptimizer's `kVertexScoreTable.live`, in thousandths.
const LEFT_SCORES: [i32; 9] = [0, 995, 713, 450, 404, 59, 5, 147, 6];

/// `triangles`, each three of `vertices` vertices, no two the same, in the cache's order: the
/// same triangles of the same windings, the first staying first.
pub(super) fn order(triangles: &[[u32; 3]], vertices: usize) -> Vec<[u32; 3]> {
    debug_assert!(
        triangles.iter().all(|[a, b, c]| a != b && b != c && a != c),
        "three vertices a triangle"
    );
    let place = |vertex: u32| usize::try_from(vertex).expect("a u32 fits usize");
    // Each vertex's triangles: `touching[starts[v]..starts[v + 1]]`.
    let mut starts = vec![0_usize; vertices + 1];
    for &vertex in triangles.as_flattened() {
        starts[place(vertex) + 1] += 1;
    }
    for vertex in 0..vertices {
        starts[vertex + 1] += starts[vertex];
    }
    let mut touching = vec![0_usize; triangles.len() * 3];
    let mut filled = starts.clone();
    for (at, triangle) in triangles.iter().enumerate() {
        for &vertex in triangle {
            touching[filled[place(vertex)]] = at;
            filled[place(vertex)] += 1;
        }
    }
    let mut left: Vec<usize> = (0..vertices)
        .map(|vertex| starts[vertex + 1] - starts[vertex])
        .collect();
    let mut vertex_scores: Vec<i32> = left.iter().map(|&left| score(None, left)).collect();
    let mut triangle_scores: Vec<i32> = triangles
        .iter()
        .map(|triangle| triangle.iter().map(|&v| vertex_scores[place(v)]).sum())
        .collect();
    let mut drawn = vec![false; triangles.len()];
    let mut ordered = Vec::with_capacity(triangles.len());
    // The cache, the newest vertex first, and its three places more before the oldest leave it.
    let mut cache: Vec<u32> = Vec::with_capacity(SIZE + 3);
    let mut before: Vec<u32> = Vec::with_capacity(SIZE + 3);
    // The first triangle of the input not known drawn.
    let mut cursor = 0;
    let mut next = (!triangles.is_empty()).then_some(0);
    while let Some(at) = next {
        let triangle = triangles[at];
        ordered.push(triangle);
        drawn[at] = true;
        for vertex in triangle {
            left[place(vertex)] -= 1;
        }
        std::mem::swap(&mut cache, &mut before);
        cache.clear();
        cache.extend(triangle);
        cache.extend(before.iter().filter(|vertex| !triangle.contains(vertex)));
        // Each vertex of the cache, and each about to leave it, takes its new score, and each of
        // its triangles left the change; the greatest of those is next, the first on a tie.
        let mut best: Option<(i32, usize)> = None;
        for (at, &vertex) in cache.iter().enumerate() {
            let vertex = place(vertex);
            if left[vertex] == 0 {
                continue;
            }
            let new = score((at < SIZE).then_some(at), left[vertex]);
            let change = new - vertex_scores[vertex];
            vertex_scores[vertex] = new;
            for &triangle in &touching[starts[vertex]..starts[vertex + 1]] {
                if drawn[triangle] {
                    continue;
                }
                triangle_scores[triangle] += change;
                if best.is_none_or(|(score, _)| score < triangle_scores[triangle]) {
                    best = Some((triangle_scores[triangle], triangle));
                }
            }
        }
        cache.truncate(SIZE);
        next = best.map(|(_, triangle)| triangle).or_else(|| {
            while cursor < triangles.len() && drawn[cursor] {
                cursor += 1;
            }
            (cursor < triangles.len()).then_some(cursor)
        });
    }
    debug_assert_eq!(ordered.len(), triangles.len(), "each triangle once");
    ordered
}

/// The score of a vertex at `place` of the cache, none for one outside it, with `left` of its
/// triangles left.
fn score(place: Option<usize>, left: usize) -> i32 {
    PLACE_SCORES[place.map_or(0, |place| place + 1)] + LEFT_SCORES[left.min(LEFT_SCORES.len() - 1)]
}

#[cfg(test)]
mod tests;
