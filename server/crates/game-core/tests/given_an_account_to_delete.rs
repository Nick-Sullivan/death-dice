//! Deleting your account: only an ID token says whose it is.

mod common;

use std::sync::Arc;

use common::{User, World};
use game_core::account::{NoAccounts, TrustEveryone};
use serde_json::{Value, json};

async fn ask(world: &World, me: &User, data: Value) -> Value {
    world
        .send(&me.connection_id, "deleteAccount", data)
        .await
        .unwrap();
    world.messages(&me.connection_id, "deleteAccount").remove(0)
}

#[tokio::test]
async fn when_i_ask_with_my_token_my_account_is_queued() {
    let world = World::with_accounts(Arc::new(TrustEveryone));
    let me = User::new(&world).await;
    let answer = ask(&world, &me, json!({"idToken": "joe"})).await;
    assert!(answer.get("error").is_none_or(Value::is_null), "{answer}");
    assert_eq!(world.store.deletions(), ["joe"]);
}

#[tokio::test]
async fn when_i_ask_without_a_token_it_is_refused_even_if_i_am_playing_as_the_account() {
    let world = World::with_accounts(Arc::new(TrustEveryone));
    let me = User::new(&world).await;
    let login = json!({"nickname": "joe", "idToken": "joe"});
    world
        .send(&me.connection_id, "setNickname", login)
        .await
        .unwrap();
    let answer = ask(&world, &me, json!({"accountId": "joe"})).await;
    assert!(answer["error"].is_string());
    assert!(world.store.deletions().is_empty());
}

#[tokio::test]
async fn when_my_token_is_no_good_it_is_refused() {
    let world = World::with_accounts(Arc::new(NoAccounts));
    let me = User::new(&world).await;
    let answer = ask(&world, &me, json!({"idToken": "joe"})).await;
    assert!(answer["error"].is_string());
    assert!(world.store.deletions().is_empty());
}
