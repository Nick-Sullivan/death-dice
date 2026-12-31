//! Real Parquet files, made by `tests/unit_tests/history/make_history_files.py` with the history Lambda's
//! own writer. That script says what's in them.

use game_core::progress::replay::Replay;
use history_replay::file::game_writes;

fn read(name: &str) -> Vec<game_core::progress::GameWrite> {
    let path = format!(
        "{}/tests/fixtures/{name}.parquet",
        env!("CARGO_MANIFEST_DIR")
    );
    game_writes(std::fs::read(path).unwrap().into()).unwrap()
}

#[test]
fn a_file_from_the_history_lambda() {
    for (name, perfect) in [("current", true), ("before_perfect", false)] {
        let facts = Replay::default().day(read(name));
        assert_eq!(facts.len(), 2, "{name}");
        let joe = facts[0].played.as_ref().unwrap();
        assert_eq!(joe.outcome, "WINNER");
        assert!(joe.won && joe.is_eleven && !joe.was_eleven);
        assert_eq!(joe.throws[0].dice[0].value, 6);
        assert_eq!(joe.throws[0].is_perfect(), perfect, "{name}");
        assert_eq!(facts[1].account_id, "watcher");
        assert!(facts[1].played.is_none());
    }
}

/// Written by pandas with no schema: empty lists have no type, which Athena can't read, and whole
/// numbers can be floats.
#[test]
fn a_file_from_2023() {
    let writes = read("from_2023");
    assert_eq!(writes.len(), 3);
    assert_eq!(writes[1].version, Some(2));
    let facts = Replay::default().day(writes);
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].played.as_ref().unwrap().win_counter, 1);
}
