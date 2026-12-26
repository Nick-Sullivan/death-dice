//! API Gateway only passes on the actions terraform lists, so the router's routes and that list must match.

use std::collections::BTreeSet;

use game_core::router::ROUTES;

#[test]
fn every_route_is_in_terraform() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../terraform/modules/game_lambdas/main.tf"
    );
    let tf = std::fs::read_to_string(path).unwrap();
    let list = tf.split("routes = [").nth(1).expect("a routes list");
    let list = list.split(']').next().unwrap();
    let in_terraform: BTreeSet<&str> = list.split('"').skip(1).step_by(2).collect();
    let in_router: BTreeSet<&str> = ROUTES.iter().copied().collect();
    assert_eq!(in_router, in_terraform);
}
