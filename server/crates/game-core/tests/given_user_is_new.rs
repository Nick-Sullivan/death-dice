mod common;

use common::World;
use game_core::GameError;
use game_core::store::Store;

#[tokio::test]
async fn when_an_unknown_connection_disconnects_it_errors() {
    let world = World::new();
    assert_eq!(
        world.disconnect("").await,
        Err(GameError::ConnectionNotFound(String::new()))
    );
}

#[tokio::test]
async fn when_user_is_connecting_it_is_saved_in_the_database() {
    let world = World::new();
    let connection_id = world.connect().await;
    let connection = world.store.get_connection(&connection_id).await.unwrap();
    assert_eq!(connection.session_id, None);
}
