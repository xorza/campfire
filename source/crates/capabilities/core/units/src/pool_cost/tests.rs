use super::*;

#[test]
fn two_costs_add_by_pool() {
    // 2 + 3 in pool 0, 0 + 1.5 in pool 1; a sum past the largest amount is none.
    let [first, second] = [0, 1].map(|at| PoolId::new(at).unwrap());
    let one = PoolCost::new([(first, Num::int(2))]);
    let other = PoolCost::new([(first, Num::int(3)), (second, Num::ONE + Num::HALF)]);
    let both = one.checked_add(&other).unwrap();
    assert_eq!(
        both.iter().collect::<Vec<_>>(),
        [(first, Num::int(5)), (second, Num::ONE + Num::HALF)]
    );
    let full = PoolCost::new([(first, Num::MAX)]);
    assert_eq!(full.checked_add(&one), None);
}
#[test]
#[should_panic(expected = "a cost is not negative")]
fn a_cost_below_none_is_refused() {
    let _ = PoolCost::new([(PoolId::new(0).unwrap(), -Num::EPSILON)]);
}

#[test]
#[should_panic(expected = "a pool is named once")]
fn a_cost_that_names_a_pool_twice_is_refused() {
    let pool = PoolId::new(0).unwrap();
    let _ = PoolCost::new([(pool, Num::ONE), (pool, Num::ONE)]);
}
