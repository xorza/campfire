use super::*;

/// The vertices `triangles` miss in a cache of `SIZE`, first in first out, the test's own.
fn misses(triangles: &[[u32; 3]]) -> usize {
    let mut cache: Vec<u32> = Vec::new();
    let mut misses = 0;
    for &vertex in triangles.as_flattened() {
        if !cache.contains(&vertex) {
            misses += 1;
            cache.push(vertex);
            if cache.len() > SIZE {
                cache.remove(0);
            }
        }
    }
    misses
}

#[test]
fn the_next_triangle_is_the_best_that_touches_the_cache_or_the_first_left() {
    // A strip of four triangles over six vertices, A and D, its ends, then B and C. Vertices
    // 0 and 5 are of one triangle, 995; 1 and 4 of two, 713; 2 and 3 of three, 450: A and D
    // score 2158, B and C 1613. A is first. In the cache, vertex 1, second, with one triangle
    // left, scores 791 + 995, 1073 more, and vertex 2, third, with two left, 789 + 713, 1052
    // more: B, of both, scores 3738, C 2665 and D, untouched, 2158, so B. Then vertex 2,
    // first, with one left, 779 + 995, 272 more, and vertex 3, third, with two left, 1052
    // more: C scores 3989 and D 3210, so C, then D.
    let [a, b, c, d] = [[0, 1, 2], [2, 1, 3], [2, 3, 4], [4, 3, 5]];
    assert_eq!(order(&[a, d, b, c], 6), [a, b, c, d]);
    // Two triangles that share an edge and one apart, between them: the neighbor is next,
    // and then no triangle touches the cache, so the first left of the input.
    let [x, y, z] = [[0, 1, 2], [3, 4, 5], [2, 1, 6]];
    assert_eq!(order(&[x, y, z], 7), [x, z, y]);
    assert_eq!(order(&[], 0), Vec::<[u32; 3]>::new());
    // A fan of ten triangles round vertex 0, past the eight the table of triangles left
    // counts to: each next shares its edge with the one before, so the fan stays as it is.
    let fan: Vec<[u32; 3]> = (1..=10).map(|at| [0, at, at + 1]).collect();
    assert_eq!(order(&fan, 12), fan);
    // A vertex outside the cache scores by its triangles left alone, eight or more as
    // eight; the newest of the cache 779 more, and its last 234.
    assert_eq!(
        [score(None, 1), score(None, 8), score(None, 10)],
        [995, 6, 6]
    );
    assert_eq!(
        [score(Some(0), 1), score(Some(SIZE - 1), 1)],
        [779 + 995, 234 + 995]
    );
}

#[test]
fn a_grid_wider_than_the_cache_misses_fewer_vertices_in_its_order() {
    // 4 rows of 20 quads, 5 rows of 21 vertices, each quad two triangles, row after row. A
    // row's quads miss its 42 vertices, as the row above's left the cache of 16 some 20
    // quads ago: 4 · 42 = 168 misses. In the cache's order each of the 105 vertices misses
    // once, the fewest any order can.
    let vertex = |column: u32, row: u32| row * 21 + column;
    let mut grid = Vec::new();
    for row in 0..4 {
        for column in 0..20 {
            let [a, b] = [vertex(column, row), vertex(column + 1, row)];
            let [c, d] = [vertex(column, row + 1), vertex(column + 1, row + 1)];
            grid.extend([[a, b, c], [c, b, d]]);
        }
    }
    assert_eq!(misses(&grid), 168);
    let ordered = order(&grid, 105);
    assert_eq!(misses(&ordered), 105);
    // The same triangles, each of its winding.
    let sorted = |triangles: &[[u32; 3]]| {
        let mut sorted = triangles.to_vec();
        sorted.sort_unstable();
        sorted
    };
    assert_eq!(sorted(&ordered), sorted(&grid));
    assert_eq!(ordered[0], grid[0]);
}
