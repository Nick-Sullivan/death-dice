mod common;

use common::{User, World};

/// Everyone rolls at the same moment: optimistic locking makes them queue up, and nobody's roll is lost.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn when_everyone_rolls_at_once() {
    let world = std::sync::Arc::new(World::new());
    let mut users = vec![];
    for name in [
        "LUCKY_JOE",
        "AVERAGE_JOE",
        "SHOWER",
        "AVERAGE_PETE",
        "QUANTAM_COCKRING1",
        "QUANTAM_COCKRING2",
    ] {
        users.push(User::named(&world, name).await);
    }
    let game_id = world.create_game(&users[0].connection_id).await;
    for u in &users[1..] {
        world.join_game(&u.connection_id, &game_id).await;
    }
    world.new_round(&users[0].connection_id).await;

    // Keep rolling until every turn is over (LUCKY_JOE rolls doubles and goes again).
    for _ in 0..3 {
        let handles: Vec<_> = users
            .iter()
            .map(|u| {
                let world = world.clone();
                let connection_id = u.connection_id.clone();
                tokio::spawn(async move { world.roll(&connection_id).await })
            })
            .collect();
        for h in handles {
            h.await.unwrap();
        }
    }

    let game = world.game(&game_id).await;
    assert!(game.round_finished);
    let rolls: Vec<usize> = users
        .iter()
        .map(|u| common::player(&game, &u.session_id).rolls.len())
        .collect();
    assert_eq!(rolls, vec![2, 1, 2, 1, 1, 1]);
    let winner = common::player(&game, &users[0].session_id); // 6,6,5 = 17
    assert_eq!(winner.win_counter, 1);
}
