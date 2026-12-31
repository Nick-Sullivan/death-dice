//! Reporting a bug: the server answers with somewhere to upload the report.

mod common;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use common::{User, World};
use game_core::models::public_player_id;
use game_core::services::bugs::{BugReports, MAX_BYTES};
use game_core::{Result, Router, Status};
use serde_json::{Value, json};

#[derive(Default)]
struct Asked(Mutex<Vec<(String, i64)>>);

#[async_trait]
impl BugReports for Asked {
    async fn upload_url(&self, name: &str, bytes: i64) -> Result<String> {
        self.0.lock().unwrap().push((name.into(), bytes));
        Ok(format!("https://bugs.example/{name}"))
    }
}

async fn world() -> (World, Arc<Asked>) {
    let mut world = World::new();
    let asked = Arc::new(Asked::default());
    let mut services = world.router.services.clone();
    services.bugs = asked.clone();
    world.router = Router::new(services);
    (world, asked)
}

async fn report(world: &World, phone: &str, data: Value) -> Value {
    world.clear(phone);
    world.send(phone, "reportBug", data).await.unwrap();
    world.messages(phone, "reportBug").remove(0)
}

#[tokio::test]
async fn when_i_report_it_only_i_get_an_upload_url_named_after_me() {
    let (world, asked) = world().await;
    let (me, other) = (User::new(&world).await, User::new(&world).await);
    let answer = report(&world, &me.connection_id, json!({"bytes": 1234})).await;

    let (name, bytes) = asked.0.lock().unwrap().remove(0);
    assert_eq!(bytes, 1234);
    assert!(name.contains(&public_player_id(&me.session_id)), "{name}");
    assert!(!name.contains(&me.session_id), "session ids are secret");
    assert_eq!(
        answer["data"]["url"],
        format!("https://bugs.example/{name}")
    );
    assert!(world.messages(&other.connection_id, "reportBug").is_empty());
}

#[tokio::test]
async fn when_the_report_is_empty_or_too_big_it_is_refused() {
    let (world, asked) = world().await;
    let me = User::new(&world).await;
    for bytes in [0, -1, MAX_BYTES + 1] {
        let answer = report(&world, &me.connection_id, json!({"bytes": bytes})).await;
        assert!(answer["error"].is_string(), "{bytes}");
    }
    assert!(asked.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn when_i_have_no_session_i_am_not_given_a_url() {
    let (world, asked) = world().await;
    let stranger = world.connect().await;
    let status = world
        .send(&stranger, "reportBug", json!({"bytes": 5}))
        .await;
    assert_eq!(status.unwrap(), Status::Forbidden);
    assert!(asked.0.lock().unwrap().is_empty());
}
