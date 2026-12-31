//! Finished rounds are saved for the stats of the accounts that played them.

mod common;

use std::sync::Arc;

use common::{User, World};
use game_core::account::TrustEveryone;
use game_core::models::public_player_id;
use game_core::progress::{Progress, Stats, Total};
use game_core::store::Store;
use serde_json::{Value, json};

struct Game {
    world: World,
    users: Vec<User>,
    id: String,
}

impl Game {
    /// Everyone's account is their nickname in lower case.
    async fn of(names: &[&str]) -> Self {
        let world = World::with_accounts(Arc::new(TrustEveryone));
        let mut users = vec![];
        for name in names {
            let user = User::new(&world).await;
            let me = json!({"nickname": name, "idToken": name.to_lowercase()});
            world
                .send(&user.connection_id, "setNickname", me)
                .await
                .unwrap();
            users.push(user);
        }
        let id = world.create_game(&users[0].connection_id).await;
        for u in &users[1..] {
            world.join_game(&u.connection_id, &id).await;
        }
        Self { world, users, id }
    }

    async fn play_round(&self) {
        self.world.new_round(&self.users[0].connection_id).await;
        for _ in 0..7 {
            for u in &self.users {
                self.world.roll(&u.connection_id).await;
            }
        }
        assert!(self.world.game(&self.id).await.round_finished);
    }

    async fn stats(&self, account: &str) -> Stats {
        self.world.store.get_stats(account).await.unwrap()
    }

    /// What `getProgress` answers this user.
    async fn asked(&self, i: usize, data: Value) -> Value {
        let phone = &self.users[i].connection_id;
        self.world.clear(phone);
        self.world.send(phone, "getProgress", data).await.unwrap();
        let mut sent = self.world.messages(phone, "getProgress");
        assert_eq!(sent.len(), 1);
        sent.remove(0)["data"]["counts"].clone()
    }
}

#[tokio::test]
async fn when_a_round_ends_it_counts_straight_away() {
    let g = Game::of(&["AVERAGE_JOE", "POOL"]).await;
    g.play_round().await;
    let counts = g.asked(1, json!({})).await;
    assert_eq!(counts["rounds_played"], 1);
    assert_eq!(counts["outcome_pool"], 1);
    assert_eq!(counts["dice_rolled"], 5, "a pair, then four more");
    assert_eq!(counts["four_of_a_kind"], 1);
    let counts = g.asked(0, json!({})).await;
    assert_eq!(counts["outcome_winner"], 1, "a pool can't win");
    assert_eq!(counts["best_streak"], 1);
}

#[tokio::test]
async fn when_nobody_else_plays_nothing_counts() {
    let g = Game::of(&["AVERAGE_JOE"]).await;
    g.play_round().await;
    assert_eq!(g.stats("average_joe").await, Stats::default());
    assert_eq!(g.asked(0, json!({})).await, json!({}));
}

#[tokio::test]
async fn when_someone_watches_they_get_a_round_watched() {
    let g = Game::of(&["AVERAGE_JOE", "AVERAGE_PETE", "AVERAGE_GREG"]).await;
    g.world.start_spectating(&g.users[2].connection_id).await;
    g.play_round().await;
    let watched = g.asked(2, json!({})).await;
    assert_eq!(watched, json!({"rounds_spectated": 1}));
}

#[tokio::test]
async fn when_the_last_one_rolling_leaves_the_round_counts_for_the_rest() {
    for how in ["kick", "startSpectating", "destroySession"] {
        let g = Game::of(&["AVERAGE_JOE", "AVERAGE_GREG", "ABOVE_AVERAGE_JOE"]).await;
        let phone = |i: usize| g.users[i].connection_id.as_str();
        g.world.new_round(phone(0)).await;
        g.world.roll(phone(0)).await;
        g.world.roll(phone(1)).await;
        assert!(g.stats("average_joe").await.rounds.is_empty());
        if how == "kick" {
            let id = public_player_id(&g.users[2].session_id);
            g.world.kick(phone(0), &id).await;
        } else {
            g.world.send(phone(2), how, json!({})).await.unwrap();
        }
        for account in ["average_joe", "average_greg"] {
            let progress = g.stats(account).await.progress();
            assert_eq!(progress.get("rounds_played"), 1, "{how}: {account}");
        }
        let left = g.stats("above_average_joe").await.progress();
        assert_eq!(left.get("rounds_played"), 0, "{how}");
    }
}

#[tokio::test]
async fn when_three_tie_the_round_isnt_over_so_nothing_counts_yet() {
    let g = Game::of(&["AVERAGE_JOE", "AVERAGE_JOE", "AVERAGE_JOE"]).await;
    g.world.new_round(&g.users[0].connection_id).await;
    for u in &g.users {
        g.world.roll(&u.connection_id).await;
    }
    assert!(!g.world.game(&g.id).await.round_finished);
    assert_eq!(g.stats("average_joe").await, Stats::default());
}

#[tokio::test]
async fn when_everyone_rolls_at_once_each_round_is_saved_once() {
    let g = Game::of(&["AVERAGE_JOE", "AVERAGE_GREG", "ABOVE_AVERAGE_PETE"]).await;
    g.world.new_round(&g.users[0].connection_id).await;
    for _ in 0..4 {
        let phone = |i: usize| g.users[i].connection_id.as_str();
        tokio::join!(
            g.world.roll(phone(0)),
            g.world.roll(phone(1)),
            g.world.roll(phone(2))
        );
    }
    for _ in 0..30 {
        g.world.roll(&g.users[2].connection_id).await;
    }
    assert!(g.world.game(&g.id).await.round_finished);
    for account in ["average_joe", "average_greg", "above_average_pete"] {
        assert_eq!(g.stats(account).await.rounds.len(), 1, "{account}");
    }
}

#[tokio::test]
async fn when_the_same_account_plays_on_two_phones_the_round_still_saves() {
    let g = Game::of(&["AVERAGE_GREG", "AVERAGE_GREG"]).await;
    g.play_round().await;
    assert_eq!(g.stats("average_greg").await.rounds.len(), 1);
}

#[tokio::test]
async fn when_asked_with_a_token_it_answers_for_that_account() {
    let g = Game::of(&["AVERAGE_JOE", "POOL"]).await;
    g.play_round().await;
    let stranger = User::new(&g.world).await;
    let g = Game {
        users: vec![stranger],
        ..g
    };
    assert_eq!(g.asked(0, json!({})).await, json!({}));
    let theirs = g.asked(0, json!({"idToken": "pool"})).await;
    assert_eq!(theirs["outcome_pool"], 1);
}

#[tokio::test]
async fn when_history_has_a_total_the_rounds_it_covers_arent_counted_again() {
    let g = Game::of(&["AVERAGE_JOE", "POOL"]).await;
    let mut before = Progress::default();
    before.counts.insert("rounds_played".into(), 40);
    let total = |date: &str| Total {
        latest_processed_date: date.into(),
        progress: before.clone(),
    };
    g.play_round().await;
    g.world.store.put_total("pool", total("2020-01-01"));
    assert_eq!(g.asked(1, json!({})).await["rounds_played"], 41);
    let today = g.stats("pool").await.rounds[0].date().to_string();
    g.world.store.put_total("pool", total(&today));
    assert_eq!(g.asked(1, json!({})).await["rounds_played"], 40);
}
