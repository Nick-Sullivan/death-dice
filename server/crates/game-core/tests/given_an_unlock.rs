//! Earning an achievement: the player hears about it as the round ends, once, and nobody else does.

mod common;

use std::sync::Arc;

use common::{User, World};
use game_core::account::TrustEveryone;
use game_core::progress::Total;
use serde_json::{Value, json};

/// POOL jumps in the pool every round and AVERAGE_JOE just loses to it, each logged in as their own name.
struct Game {
    world: World,
    pool: User,
    joe: User,
}

impl Game {
    /// `pools`: how many times POOL's account has done it before today.
    async fn new(pools: i64) -> Self {
        let world = World::with_accounts(Arc::new(TrustEveryone));
        let mut total = Total::default();
        total.progress.counts.insert("outcome_pool".into(), pools);
        world.store.put_total("POOL", total);
        let pool = Self::join(&world, "POOL").await;
        let joe = Self::join(&world, "AVERAGE_JOE").await;
        let id = world.create_game(&pool.connection_id).await;
        world.join_game(&joe.connection_id, &id).await;
        Self { world, pool, joe }
    }

    async fn join(world: &World, name: &str) -> User {
        let user = User::new(world).await;
        let me = json!({"nickname": name, "idToken": name});
        world
            .send(&user.connection_id, "setNickname", me)
            .await
            .unwrap();
        user
    }

    /// Both roll until they're done.
    async fn play(&self) {
        self.world.new_round(&self.pool.connection_id).await;
        for u in [&self.pool, &self.joe] {
            for _ in 0..7 {
                self.world.roll(&u.connection_id).await;
            }
        }
    }

    fn told(&self, u: &User) -> Vec<Value> {
        self.world.messages(&u.connection_id, "unlocked")
    }
}

#[tokio::test]
async fn when_the_round_earns_it_only_they_are_told_and_only_once() {
    let g = Game::new(1).await;
    g.play().await;
    assert!(g.told(&g.pool).is_empty(), "two of three");
    g.play().await;
    let told = g.told(&g.pool);
    assert_eq!(told.len(), 1);
    assert_eq!(
        told[0]["data"]["achievements"],
        json!([{"id": "pool3", "title": "Cannonball", "how": "Roll six 6s 3 times", "need": 3, "skin": "cannonball"}])
    );
    g.play().await;
    assert_eq!(g.told(&g.pool).len(), 1, "not again");
    assert!(g.told(&g.joe).is_empty());
}

#[tokio::test]
async fn when_the_round_ends_everyone_sees_it_before_the_unlock() {
    let g = Game::new(2).await;
    g.play().await;
    let all = g.world.notifier.messages(&g.pool.connection_id);
    let actions: Vec<&str> = all.iter().filter_map(|m| m["action"].as_str()).collect();
    assert_eq!(actions[actions.len() - 2..], ["gameState", "unlocked"]);
}

#[tokio::test]
async fn when_someone_leaving_ends_the_round_the_unlock_still_comes() {
    let g = Game::new(2).await;
    let third = Game::join(&g.world, "AVERAGE_PETE").await;
    let code = g.world.session(&g.pool.session_id).await.game_id.unwrap();
    g.world.join_game(&third.connection_id, &code).await;
    g.play().await;
    assert!(g.told(&g.pool).is_empty(), "still waiting for the third");
    g.world.start_spectating(&third.connection_id).await;
    assert_eq!(g.told(&g.pool).len(), 1);
}

#[tokio::test]
async fn when_asked_the_list_has_how_far_along_each_is_and_keeps_the_secret() {
    let g = Game::new(2).await;
    let ask = async |u: &User, data: Value| {
        g.world.clear(&u.connection_id);
        g.world
            .send(&u.connection_id, "getProgress", data)
            .await
            .unwrap();
        g.world.messages(&u.connection_id, "getProgress").remove(0)["data"].clone()
    };
    let find = |data: &Value, id: &str| {
        let all = data["achievements"].as_array().unwrap();
        all.iter().find(|a| a["id"] == id).cloned()
    };
    let mine = ask(&g.pool, json!({})).await;
    assert_eq!(mine["loggedIn"], true);
    let pool3 = find(&mine, "pool3").unwrap();
    assert_eq!((&pool3["have"], &pool3["need"]), (&json!(2), &json!(3)));
    assert_eq!(find(&mine, "threes333"), None);

    let stranger = User::named(&g.world, "Browser").await;
    let theirs = ask(&stranger, json!({})).await;
    assert_eq!(theirs["loggedIn"], false);
    assert_eq!(find(&theirs, "pool3").unwrap()["have"], 0);

    let mut total = Total::default();
    total.progress.counts.insert("outcome_shower".into(), 333);
    g.world.store.put_total("POOL", total);
    let mine = ask(&g.pool, json!({})).await;
    assert_eq!(find(&mine, "threes333").unwrap()["skin"], "splash");
}
