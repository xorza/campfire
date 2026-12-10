/// The order of every grid search: the grid's steps within `MAX_STEPS` of the center, by square
/// distance, then by angle from `+x`, as a facing turns, toward `−z`. A search reads it and none
/// builds it, so what searches owns one, made as its match loads, and no tick orders the steps
/// (04-capabilities/navigation.md, A search's order has an owner).
#[derive(Debug)]
pub struct GridOrder(Box<[[i16; 2]]>);

impl GridOrder {
    /// The most steps of its gap a search reaches: its points, about `π` times its square, stay
    /// within a script call's work.
    pub const MAX_STEPS: u32 = 128;

    /// The order, built with no comparison of two steps: each step counted into its square
    /// distance's place, in a walk of the four quarters of the turn from `+x` toward `−z`, each
    /// by the axis along which a quarter's steps of one distance stand in the turn's order.
    pub fn build() -> Self {
        let reach = i16::try_from(Self::MAX_STEPS).expect("the most steps fit i16");
        let most = Self::place([reach, 0]);
        // The start of each square distance's steps, after those of every distance below it.
        let mut starts = vec![0_usize; most + 2];
        for i in -reach..=reach {
            for j in -reach..=reach {
                let place = Self::place([i, j]);
                if place <= most {
                    starts[place + 1] += 1;
                }
            }
        }
        for place in 1..starts.len() {
            starts[place] += starts[place - 1];
        }
        let mut steps = vec![[0_i16; 2]; starts[most + 1]].into_boxed_slice();
        let mut take = |step: [i16; 2]| {
            let place = Self::place(step);
            if place <= most {
                steps[starts[place]] = step;
                starts[place] += 1;
            }
        };
        take([0, 0]);
        // From `+x` to before `−z`: `x` falls as the angle grows.
        for x in (1..=reach).rev() {
            for z in -reach..=0 {
                take([x, z]);
            }
        }
        // From `−z` to before `−x`: `z` rises.
        for z in -reach..0 {
            for x in -reach..=0 {
                take([x, z]);
            }
        }
        // From `−x` to before `+z`: `x` rises.
        for x in -reach..0 {
            for z in 0..=reach {
                take([x, z]);
            }
        }
        // From `+z` to before `+x`: `z` falls.
        for z in (1..=reach).rev() {
            for x in 0..=reach {
                take([x, z]);
            }
        }
        Self(steps)
    }

    /// Its steps, `[x, z]` each, in their order.
    pub(crate) fn steps(&self) -> &[[i16; 2]] {
        &self.0
    }

    /// The square of the distance of `step` from the center, in steps.
    pub(crate) fn square([i, j]: [i16; 2]) -> i64 {
        let [i, j] = [i, j].map(i64::from);
        i * i + j * j
    }

    /// The place of the square distance of `step` among the distances, its square.
    const fn place([i, j]: [i16; 2]) -> usize {
        let (i, j) = (i.unsigned_abs() as usize, j.unsigned_abs() as usize);
        i * i + j * j
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::*;

    #[test]
    fn the_order_holds_each_step_within_the_most_once_by_distance_then_by_angle() {
        let order = GridOrder::build();
        let steps = order.steps();
        // Every step of square distance within 128², 51,433 of them, the center first, then the
        // four at one step, from +x through −z, −x and +z.
        assert_eq!(steps.len(), 51_433);
        assert_eq!(steps[..5], [[0, 0], [1, 0], [0, -1], [-1, 0], [0, 1]]);
        assert_eq!(steps[5..9], [[1, -1], [-1, -1], [-1, 1], [1, 1]]);
        assert_eq!(GridOrder::square(steps[51_432]), 128 * 128);
        // The counted order is the sorted one: the disk's steps sorted by distance, then angle.
        let mut sorted: Vec<[i16; 2]> = (-128..=128)
            .flat_map(|i| (-128..=128).map(move |j| [i, j]))
            .filter(|&step| GridOrder::square(step) <= 128 * 128)
            .collect();
        // Two steps of one length order by angle from `+x`, as a facing turns, toward `−z`: the
        // half from `+x` through `−z`, then the other, each by the sign of the cross product.
        let by_angle = |a: [i16; 2], b: [i16; 2]| {
            let [a, b] = [a, b].map(|step| step.map(i64::from));
            let half = |[x, z]: [i64; 2]| u8::from(!(z < 0 || (z == 0 && x > 0)));
            half(a)
                .cmp(&half(b))
                .then_with(|| (a[1] * b[0] - a[0] * b[1]).cmp(&0).reverse())
        };
        sorted.sort_by(|&a, &b| {
            (GridOrder::square(a).cmp(&GridOrder::square(b))).then_with(|| by_angle(a, b))
        });
        assert_eq!(steps, sorted);
        // No two steps of one distance stand at one angle, so the order is one.
        assert!(sorted.windows(2).all(|pair| {
            let same = GridOrder::square(pair[0]) == GridOrder::square(pair[1]);
            !same || by_angle(pair[0], pair[1]) == Ordering::Less
        }));
    }
}
