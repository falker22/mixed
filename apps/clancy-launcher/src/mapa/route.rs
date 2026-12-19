//! Mixed: the route through the collectibles still missing (map units).
//!
//! The nearest [`MOST`] missing pins from the player, ordered by nearest
//! neighbour from the player and then improved by 2-opt (reversing a
//! stretch while that shortens the walk). Straight lines between pins:
//! roads and water are not known here, so it is an order to visit them in,
//! not a road route.

/// How many pins a route takes (the nearest ones).
pub const MOST: usize = 25;

fn d(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// The walk's length from `start` through `order` of `pts`.
pub fn length(start: (f32, f32), pts: &[(f32, f32)], order: &[usize]) -> f32 {
    let mut at = start;
    let mut sum = 0.0;
    for &i in order {
        sum += d(at, pts[i]);
        at = pts[i];
    }
    sum
}

/// The order to visit the nearest [`MOST`] of `pts` from `start`: indexes
/// into `pts`.
pub fn plan(start: (f32, f32), pts: &[(f32, f32)]) -> Vec<usize> {
    let mut near: Vec<usize> = (0..pts.len()).collect();
    near.sort_by(|&a, &b| d(start, pts[a]).total_cmp(&d(start, pts[b])));
    near.truncate(MOST);
    // Nearest neighbour.
    let mut order = Vec::with_capacity(near.len());
    let mut at = start;
    while !near.is_empty() {
        let (k, _) = near
            .iter()
            .enumerate()
            .min_by(|a, b| d(at, pts[*a.1]).total_cmp(&d(at, pts[*b.1])))
            .expect("not empty");
        let i = near.swap_remove(k);
        at = pts[i];
        order.push(i);
    }
    // 2-opt on an open path that starts at `start`.
    let point = |order: &[usize], k: usize| if k == 0 { start } else { pts[order[k - 1]] };
    let mut better = true;
    let mut rounds = 0;
    while better && rounds < 50 {
        better = false;
        rounds += 1;
        for i in 1..order.len() {
            for j in i + 1..=order.len() {
                // Reversing order[i-1..j] (1-based stretch i..=j in the walk).
                let a = point(&order, i - 1);
                let b = pts[order[i - 1]];
                let c = pts[order[j - 1]];
                let before = d(a, b)
                    + if j < order.len() {
                        d(c, pts[order[j]])
                    } else {
                        0.0
                    };
                let after = d(a, c)
                    + if j < order.len() {
                        d(b, pts[order[j]])
                    } else {
                        0.0
                    };
                if after + 1e-4 < before {
                    order[i - 1..j].reverse();
                    better = true;
                }
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_route_takes_the_nearest_and_never_gets_longer() {
        let pts: Vec<(f32, f32)> = (0..60)
            .map(|i| (((i * 37) % 100) as f32, ((i * 53) % 100) as f32))
            .collect();
        let order = plan((50.0, 50.0), &pts);
        assert_eq!(order.len(), MOST);
        let mut seen = order.clone();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), MOST);
        // Not longer than the plain nearest-first order of the same pins.
        let mut by_distance = order.clone();
        by_distance.sort_by(|&a, &b| d((50.0, 50.0), pts[a]).total_cmp(&d((50.0, 50.0), pts[b])));
        assert!(
            length((50.0, 50.0), &pts, &order) <= length((50.0, 50.0), &pts, &by_distance) + 1e-3
        );
    }

    #[test]
    fn a_line_is_walked_in_order() {
        let pts = vec![(3.0, 0.0), (1.0, 0.0), (2.0, 0.0)];
        assert_eq!(plan((0.0, 0.0), &pts), vec![1, 2, 0]);
    }
}
