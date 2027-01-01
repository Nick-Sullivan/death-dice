//! The items with every field filled in, saved as `fixtures/every_field.json` for the history code to read
//! (`tests/unit_tests/history/test_every_field.py`). A new field that history can't take fails there, rather
//! than in the daily job.
//!
//! Every struct here is written out in full, never with `..`, so a new field doesn't compile until it's added.

use chrono::{TimeZone, Utc};
use game_core::attr::Item;
use game_core::models::{
    ConnectionStatus, Dice, GameAction, GameState, Look, Player, Roll, RollResultNote,
    SessionAction, SessionItem, Spectator,
};
use serde_json::json;

fn look() -> Option<Look> {
    Some(Look {
        skins: ["lager".into(), "red-white".into()],
        mat: "tide".into(),
    })
}

fn roll(values: [i64; 2], death_dice: bool, perfect: bool) -> Roll {
    let die = |value, is_death_dice| Dice {
        id: if is_death_dice { "D4" } else { "D6" }.into(),
        value,
        is_death_dice,
    };
    Roll {
        dice: vec![die(values[0], false), die(values[1], death_dice)],
        perfect,
    }
}

fn player(name: &str, outcome: RollResultNote, rolls: Vec<Roll>) -> Player {
    Player {
        id: format!("session-{name}"),
        account_id: Some(name.into()),
        nickname: Some(name.into()),
        win_counter: 3,
        finished: true,
        outcome,
        rolls,
        connection_status: ConnectionStatus::Connected,
        connection_id: Some(format!("connection-{name}")),
        rest: Some("9AFkAAz/AAAAAAAA/38CAA==".into()),
        look: look(),
        drink: Some(RollResultNote::DualWield),
        subbing_out: true,
    }
}

fn game() -> GameState {
    GameState {
        id: "ABCD".into(),
        mr_eleven: "session-joe".into(),
        players: vec![
            player(
                "joe",
                RollResultNote::Winner,
                vec![roll([6, 5], false, true)],
            ),
            player(
                "pete",
                RollResultNote::DualWield,
                vec![roll([2, 2], false, false), roll([2, 1], true, false)],
            ),
        ],
        spectators: vec![Spectator {
            id: "session-sam".into(),
            account_id: Some("sam".into()),
            nickname: Some("sam".into()),
            connection_id: Some("connection-sam".into()),
            benched: Some(RollResultNote::Shower),
            returning: true,
            kicked: true,
            screen: true,
            look: look(),
        }],
        round_id: 4,
        round_finished: true,
        modified_action: GameAction::RollDice,
        modified_by: "session-pete".into(),
        modified_at: Utc.with_ymd_and_hms(2026, 12, 1, 10, 0, 5).unwrap(),
        table: "Game".into(),
        expires_at: Some(1_796_205_605),
        version: 7,
    }
}

fn session() -> SessionItem {
    SessionItem {
        id: "session-joe".into(),
        connection_id: "connection-joe".into(),
        modified_action: SessionAction::SetNickname,
        modified_at: Utc.with_ymd_and_hms(2026, 12, 1, 9, 59, 0).unwrap(),
        account_id: Some("joe".into()),
        game_id: Some("ABCD".into()),
        nickname: Some("joe".into()),
        look: look(),
        table: "Connection".into(),
        expires_at: Some(1_796_205_540),
        version: 2,
    }
}

#[test]
fn the_saved_items_have_every_field() {
    let (game, session) = (game(), session());
    let items: [Item; 2] = [game.to_item(), session.to_item()];
    // Fields left out of `to_item` would be missing from the file too
    assert_eq!(GameState::from_item(&items[0]).unwrap(), game);
    assert_eq!(SessionItem::from_item(&items[1]).unwrap(), session);

    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/every_field.json"
    );
    let now = serde_json::to_string_pretty(&json!(items)).unwrap() + "\n";
    if std::env::var("UPDATE_FIXTURES").is_ok() {
        std::fs::write(path, &now).unwrap();
    }
    assert!(
        std::fs::read_to_string(path).unwrap_or_default() == now,
        "the items have changed: run `mise run server:fixtures`, then `mise run py:test` to see if history can take them"
    );
}
