//! Checks against recorded data in `tests/fixtures/`: the rules on known cases and thousands of random
//! rounds, existing DynamoDB items in both directions, and the messages sent to clients.

use std::collections::BTreeMap;

use game_core::attr::Item;
use game_core::models::{
    Dice, GameState, Roll, RollResult, RollResultNote, RollResultType, SessionItem,
    WebsocketConnectionItem, public_player_id,
};
use game_core::rules;
use game_core::services::{game_state_message, game_state_recipients};
use serde_json::{Value, json};

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `[[1, 2], [3]]` → D6 rolls (the format of the recorded cases).
fn d6_rolls(v: &Value) -> Vec<Roll> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|roll| Roll {
            dice: roll
                .as_array()
                .unwrap()
                .iter()
                .map(|x| Dice::new("D6", x.as_i64().unwrap(), false))
                .collect(),
        })
        .collect()
}

/// `[[["D6", 1, false], ...], ...]` → rolls (the compact format of the random rounds).
fn compact_rolls(v: &Value) -> Vec<Roll> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|roll| Roll {
            dice: roll
                .as_array()
                .unwrap()
                .iter()
                .map(|d| {
                    Dice::new(
                        d[0].as_str().unwrap(),
                        d[1].as_i64().unwrap(),
                        d[2].as_bool().unwrap(),
                    )
                })
                .collect(),
        })
        .collect()
}

fn result_from_object(v: &Value) -> RollResult {
    RollResult {
        note: RollResultNote::parse(v["note"].as_str().unwrap()).unwrap(),
        kind: RollResultType::from_value(v["type"].as_i64().unwrap()).unwrap(),
        turn_finished: v["turn_finished"].as_bool().unwrap(),
    }
}

fn result_from_row(v: &Value) -> RollResult {
    RollResult {
        note: RollResultNote::parse(v[0].as_str().unwrap()).unwrap(),
        kind: RollResultType::from_value(v[1].as_i64().unwrap()).unwrap(),
        turn_finished: v[2].as_bool().unwrap(),
    }
}

fn players(v: &Value, rolls: fn(&Value) -> Vec<Roll>) -> Vec<(String, Vec<Roll>)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_str().unwrap().to_string(), rolls(&p[1])))
        .collect()
}

fn as_map(results: Vec<(String, RollResult)>) -> BTreeMap<String, RollResult> {
    results.into_iter().collect()
}

#[test]
fn individual_results_match_the_known_cases() {
    let rules = fixture("rules");
    for case in rules["individual_cases"].as_array().unwrap() {
        let got = rules::calculate_individual_result(
            &d6_rolls(&case["rolls"]),
            case["is_mr_eleven"].as_bool().unwrap(),
        );
        assert_eq!(
            got,
            result_from_object(&case["expected"]),
            "case '{}'",
            case["id"]
        );
    }
}

#[test]
fn group_results_match_the_known_cases() {
    let rules = fixture("rules");
    for case in rules["group_cases"].as_array().unwrap() {
        let (results, _) = rules::calculate_group_result(
            &players(&case["players"], d6_rolls),
            case["mr_eleven"].as_str().unwrap(),
        )
        .unwrap();
        let expected: BTreeMap<String, RollResult> = case["expected"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(p, r)| (p.clone(), result_from_object(r)))
            .collect();
        assert_eq!(as_map(results), expected, "case '{}'", case["id"]);
    }
    for case in rules["new_mr_eleven_cases"].as_array().unwrap() {
        let (_, mr_eleven) = rules::calculate_group_result(
            &players(&case["players"], d6_rolls),
            case["mr_eleven"].as_str().unwrap(),
        )
        .unwrap();
        assert_eq!(
            mr_eleven,
            case["expected"].as_str().unwrap(),
            "case '{}'",
            case["id"]
        );
    }
}

#[test]
fn random_rounds_match_their_recorded_results() {
    let rules = fixture("rules");
    let rounds = rules["random_rounds"].as_array().unwrap();
    assert!(rounds.len() >= 2000);
    for (i, round) in rounds.iter().enumerate() {
        let players = players(&round["players"], compact_rolls);
        let mr_eleven = round["mr_eleven"].as_str().unwrap();

        for (p, rolls) in &players {
            let got = rules::calculate_individual_result(rolls, p == mr_eleven);
            assert_eq!(
                got,
                result_from_row(&round["individual"][p]),
                "round {i}, individual {p}"
            );
        }

        let (results, new_mr_eleven) = rules::calculate_group_result(&players, mr_eleven).unwrap();
        let expected: BTreeMap<String, RollResult> = round["group"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(p, r)| (p.clone(), result_from_row(r)))
            .collect();
        assert_eq!(as_map(results), expected, "round {i}, group");
        assert_eq!(
            new_mr_eleven,
            round["new_mr_eleven"].as_str().unwrap(),
            "round {i}, new Mr Eleven"
        );
    }
}

#[test]
fn death_dice_tiers_match_the_win_counts() {
    let rules = fixture("rules");
    let first_pick = |_: usize| 0;
    for case in rules["death_dice"].as_array().unwrap() {
        let wins = case["win_counter"].as_i64().unwrap();
        let ids = |roll: Roll| -> Value {
            serde_json::to_value(
                roll.dice
                    .iter()
                    .map(|d| (d.id.clone(), d.is_death_dice))
                    .collect::<Vec<_>>(),
            )
            .unwrap()
        };
        let first = rules::decide_dice_values(&[], wins, None, false, &first_pick).unwrap();
        let second = rules::decide_dice_values(
            &d6_rolls(&serde_json::json!([[1, 1]])),
            wins,
            None,
            false,
            &first_pick,
        )
        .unwrap();
        assert_eq!(ids(first), case["first"], "win counter {wins}, first roll");
        assert_eq!(
            ids(second),
            case["second"],
            "win counter {wins}, second roll"
        );
    }
}

fn items(kind: &str) -> Vec<(Item, Value)> {
    fixture("items")[kind]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                serde_json::from_value(c["item"].clone()).unwrap(),
                c["domain"].clone(),
            )
        })
        .collect()
}

#[test]
fn game_items_round_trip() {
    for (item, domain) in items("games") {
        let game = GameState::from_item(&item).unwrap();
        assert_eq!(
            serde_json::to_value(&game).unwrap(),
            domain,
            "reading a stored item"
        );
        assert_eq!(game.to_item(), item, "writing back the same item");
    }
}

#[test]
fn session_items_round_trip() {
    for (item, domain) in items("sessions") {
        let session = SessionItem::from_item(&item).unwrap();
        assert_eq!(serde_json::to_value(&session).unwrap(), domain);
        assert_eq!(session.to_item(), item);
    }
}

#[test]
fn connection_items_round_trip() {
    for (item, domain) in items("connections") {
        let connection = WebsocketConnectionItem::from_item(&item).unwrap();
        assert_eq!(serde_json::to_value(&connection).unwrap(), domain);
        assert_eq!(connection.to_item(), item);
    }
}

#[test]
fn game_state_messages_match_the_recorded_payloads() {
    let payloads = fixture("payloads");
    for case in payloads["game_states"].as_array().unwrap() {
        let game: GameState = serde_json::from_value(case["game"].clone()).unwrap();
        let mut message = game_state_message(&game);
        // Added after these payloads were recorded
        assert_eq!(message["version"], game.version);
        message.as_object_mut().unwrap().remove("version");
        assert_eq!(message["round"]["id"], game.round_id);
        message["round"].as_object_mut().unwrap().remove("id");
        for sent in message["players"].as_array_mut().unwrap() {
            let player = game
                .players
                .iter()
                .find(|p| public_player_id(&p.id) == sent["id"])
                .unwrap();
            let grouped: Vec<_> = player.rolls.iter().map(|r| json!(r.dice)).collect();
            assert_eq!(
                sent.as_object_mut().unwrap().remove("rolls"),
                Some(json!(grouped))
            );
        }
        assert_eq!(message, case["data"]);
        assert_eq!(
            serde_json::to_value(game_state_recipients(&game)).unwrap(),
            case["session_ids"]
        );
    }
}

#[test]
fn public_player_ids_match_the_recorded_values() {
    for pair in fixture("payloads")["public_player_ids"].as_array().unwrap() {
        assert_eq!(
            public_player_id(pair[0].as_str().unwrap()),
            pair[1].as_str().unwrap()
        );
    }
}
