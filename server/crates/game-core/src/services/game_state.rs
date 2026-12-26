//! Games: creating, joining and leaving them, rounds, rolls and spectating.

use game_physics::codec::{decode_rest, encode_frames, encode_rest};
use game_physics::{Aim, HZ, Inputs, Still, throw_dice};
use serde_json::{Map, Value, json};

use super::{Services, notify_connections, notify_game_state, notify_game_state_with, with_retry};
use crate::error::{GameError, Result};
use crate::models::{
    ConnectionStatus, Dice, GameAction, GameState, Look, Player, Roll, RollResultNote,
    SessionAction, Spectator, public_player_id,
};
use crate::rules;
use crate::store::{AfterCommit, Transaction};
use crate::timing;

pub async fn create_game(services: &Services, session_id: &str) -> Result<GameState> {
    let (game, connection_id) = with_retry(|| async {
        let game_id = services.store.new_game_id().await?;
        let mut session = services.store.get_session(session_id).await?;
        session.game_id = Some(game_id.clone());
        session.modified_action = SessionAction::JoinGame;

        let mut game = GameState {
            id: game_id,
            mr_eleven: String::new(),
            players: vec![Player::joining(
                &session.id,
                session.account_id.clone(),
                session.nickname.clone(),
                Some(session.connection_id.clone()),
                session.look.clone(),
            )],
            spectators: vec![],
            round_id: 0,
            round_finished: true,
            modified_action: GameAction::CreateGame,
            modified_by: session.id.clone(),
            modified_at: chrono::Utc::now(),
            table: "Game".into(),
            expires_at: None,
            version: 0,
        };

        let mut tx = Transaction::new();
        tx.create_game(&mut game);
        tx.put_session(&mut session);
        services.commit(tx).await?;
        Ok((game, session.connection_id))
    })
    .await?;

    notify_connections(
        services,
        &[connection_id],
        "joinGame",
        Some(json!(game.id)),
        None,
        None,
    )
    .await;
    notify_game_state(services, &game).await?;
    services
        .events
        .publish("GameCreated", "Game created", json!({"game_id": game.id}))
        .await?;
    Ok(game)
}

pub async fn join_game(
    services: &Services,
    session_id: &str,
    game_id: &str,
) -> Result<Option<GameState>> {
    with_retry(|| async {
        let mut session = services.store.get_session(session_id).await?;
        let to = [session.connection_id.clone()];

        let mut game = match services.store.get_game(game_id).await {
            Ok(g) => g,
            Err(GameError::GameNotFound(_)) => {
                let error = format!("Unable to join game: {game_id}");
                notify_connections(services, &to, "joinGame", None, Some(&error), None).await;
                return Ok(None);
            }
            Err(e) => return Err(e),
        };

        let already_in_game = game.players.iter().any(|p| p.id == session.id)
            || game.spectators.iter().any(|s| s.id == session.id);
        if already_in_game {
            notify_connections(services, &to, "joinGame", Some(json!(game.id)), None, None).await;
            notify_game_state(services, &game).await?;
            return Ok(Some(game));
        }

        let previous_game_id = session
            .game_id
            .clone()
            .filter(|g| !g.is_empty() && *g != game.id);

        game.modified_action = GameAction::JoinGame;
        game.modified_by = session.id.clone();
        session.game_id = Some(game.id.clone());
        session.modified_action = SessionAction::JoinGame;
        game.players.push(Player::joining(
            &session.id,
            session.account_id.clone(),
            session.nickname.clone(),
            Some(session.connection_id.clone()),
            session.look.clone(),
        ));

        let mut tx = Transaction::new();
        if let Some(previous) = &previous_game_id {
            leave_game(services, &session.id, previous, &mut tx).await?;
        }
        tx.put_game(&mut game);
        tx.put_session(&mut session);
        services.commit(tx).await?;

        notify_connections(services, &to, "joinGame", Some(json!(game.id)), None, None).await;
        notify_game_state(services, &game).await?;
        Ok(Some(game))
    })
    .await
}

/// Removes the session from a game, as part of a bigger transaction. The last one out deletes the game.
/// The game, if the session is still in it. `None` when the game is gone (everyone left, or its
/// TTL expired) or its code now belongs to a newer game without this session.
async fn game_with(
    services: &Services,
    session_id: &str,
    game_id: &str,
) -> Result<Option<GameState>> {
    match services.store.get_game(game_id).await {
        Ok(game)
            if game.players.iter().any(|p| p.id == session_id)
                || game.spectators.iter().any(|s| s.id == session_id) =>
        {
            Ok(Some(game))
        }
        Ok(_) | Err(GameError::GameNotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Takes the session out of the game. Nothing to do if it's no longer there.
pub async fn leave_game(
    services: &Services,
    session_id: &str,
    game_id: &str,
    tx: &mut Transaction,
) -> Result<()> {
    let Some(mut game) = game_with(services, session_id, game_id).await? else {
        return Ok(());
    };
    game.modified_action = GameAction::LeaveGame;
    game.modified_by = session_id.to_string();

    if game.players.len() + game.spectators.len() <= 1 {
        tx.delete_game(&game);
        return Ok(());
    }

    if game.spectators.iter().any(|s| s.id == session_id) {
        game.spectators.retain(|s| s.id != session_id);
    } else {
        game.players.retain(|p| p.id != session_id);
        // Only finish a round that's in progress; re-finishing would count wins twice
        if !game.round_finished && game.players.iter().all(|p| p.finished) {
            rules::finish_round(&mut game)?;
        }
    }

    tx.put_game(&mut game);
    tx.then(AfterCommit::NotifyGameState(game));
    Ok(())
}

/// The player (or spectator) is back, on a new connection.
/// Returns whether the session is still in the game; if not, there was nothing to mark.
pub async fn mark_player_as_connected(
    services: &Services,
    session_id: &str,
    connection_id: &str,
    game_id: &str,
    tx: &mut Transaction,
) -> Result<bool> {
    let Some(mut game) = game_with(services, session_id, game_id).await? else {
        return Ok(false);
    };
    if let Some(player) = game.players.iter_mut().find(|p| p.id == session_id) {
        player.connection_status = ConnectionStatus::Connected;
        player.connection_id = Some(connection_id.to_string());
    } else if let Some(spectator) = game.spectators.iter_mut().find(|s| s.id == session_id) {
        // Spectators have no connection status, but the game is still re-saved and re-sent.
        spectator.connection_id = Some(connection_id.to_string());
    }
    tx.put_game(&mut game);
    tx.then(AfterCommit::NotifyGameState(game));
    Ok(true)
}

pub async fn mark_player_as_pending(
    services: &Services,
    session_id: &str,
    game_id: &str,
    tx: &mut Transaction,
) -> Result<()> {
    let Some(mut game) = game_with(services, session_id, game_id).await? else {
        return Ok(());
    };
    let Some(player) = game.players.iter_mut().find(|p| p.id == session_id) else {
        return Ok(()); // spectators have no connection status to show
    };
    player.connection_status = ConnectionStatus::PendingTimeout;
    tx.put_game(&mut game);
    tx.then(AfterCommit::NotifyGameState(game));
    Ok(())
}

async fn session_game(services: &Services, session_id: &str) -> Result<(String, GameState)> {
    let session = services.store.get_session(session_id).await?;
    let game_id = session.game_id.unwrap_or_default();
    let game = services.store.get_game(&game_id).await?;
    Ok((session.id, game))
}

pub async fn new_round(services: &Services, session_id: &str) -> Result<()> {
    let changed = with_retry(|| async {
        let (session_id, mut game) = session_game(services, session_id).await?;
        if !game.round_finished {
            return Ok(None);
        }
        game.round_id += 1;
        game.round_finished = false;
        game.modified_action = GameAction::NewRound;
        game.modified_by = session_id;
        bench_and_return(&mut game);
        for player in game.players.iter_mut() {
            player.outcome = RollResultNote::None;
            player.finished = false;
            player.rolls.clear();
            player.rest = None;
        }
        let mut tx = Transaction::new();
        tx.put_game(&mut game);
        services.commit(tx).await?;
        Ok(Some(game))
    })
    .await?;

    if let Some(game) = changed {
        notify_game_state(services, &game).await?;
    }
    Ok(())
}

/// Between rounds: whoever said I'm Back Baby plays again, and anyone sent to the shower or told to
/// finish their drink sits this round out. Unless that would leave nobody to play: then nobody is benched,
/// or the round could never finish and nobody could start another.
fn bench_and_return(game: &mut GameState) {
    let (back, watching): (Vec<_>, Vec<_>) = std::mem::take(&mut game.spectators)
        .into_iter()
        .partition(|s| s.returning);
    game.spectators = watching;
    for s in back {
        game.players.push(Player::joining(
            &s.id,
            s.account_id,
            s.nickname,
            s.connection_id,
            s.look,
        ));
    }

    let benched = |p: &Player| {
        matches!(
            p.outcome,
            RollResultNote::Shower | RollResultNote::FinishDrink
        )
    };
    if game.players.iter().all(benched) {
        return;
    }
    let (out, staying): (Vec<_>, Vec<_>) = std::mem::take(&mut game.players)
        .into_iter()
        .partition(|p| benched(p));
    game.players = staying;
    for p in out {
        let reason = p.outcome;
        game.spectators
            .push(Spectator::from_player(p, Some(reason)));
    }
}

/// I'm Back Baby: a spectator (benched or just watching) plays again from the next round.
pub async fn im_back(services: &Services, session_id: &str) -> Result<()> {
    let changed = with_retry(|| async {
        let (session_id, mut game) = session_game(services, session_id).await?;
        let Some(spectator) = game.spectators.iter_mut().find(|s| s.id == session_id) else {
            return Ok(None);
        };
        if spectator.returning {
            return Ok(None);
        }
        spectator.returning = true;
        game.modified_action = GameAction::ImBack;
        game.modified_by = session_id;
        let mut tx = Transaction::new();
        tx.put_game(&mut game);
        services.commit(tx).await?;
        Ok(Some(game))
    })
    .await?;

    if let Some(game) = changed {
        notify_game_state(services, &game).await?;
    }
    Ok(())
}

/// Changes someone's look in the game, as part of a bigger transaction. Nothing to do if they're not
/// in it any more, or already look like that.
pub async fn change_look(
    services: &Services,
    session_id: &str,
    game_id: &str,
    look: &Look,
    tx: &mut Transaction,
) -> Result<()> {
    let Some(mut game) = game_with(services, session_id, game_id).await? else {
        return Ok(());
    };
    let players = game.players.iter_mut().map(|p| (&p.id, &mut p.look));
    let spectators = game.spectators.iter_mut().map(|s| (&s.id, &mut s.look));
    let Some((_, current)) = players.chain(spectators).find(|(id, _)| *id == session_id) else {
        return Ok(());
    };
    if current.as_ref() == Some(look) {
        return Ok(());
    }
    *current = Some(look.clone());
    game.modified_action = GameAction::SetLook;
    game.modified_by = session_id.to_string();
    tx.put_game(&mut game);
    tx.then(AfterCommit::NotifyGameState(game));
    Ok(())
}

/// How the phone threw, from `rollDice`'s optional data: `{intensity, perfect, aim: {fx, fz, dx, dz}}`.
/// Anything missing or odd falls back to an ordinary throw (the website and the app send nothing).
pub fn throw_inputs(data: Option<&Map<String, Value>>) -> Inputs {
    let mut inputs = Inputs::default();
    let Some(data) = data else {
        return inputs;
    };
    let num = |m: &Map<String, Value>, k: &str| m.get(k).and_then(Value::as_f64);
    if let Some(i) = num(data, "intensity") {
        inputs.intensity = i;
    }
    inputs.perfect = data
        .get("perfect")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if let Some(a) = data.get("aim").and_then(Value::as_object)
        && let (Some(fx), Some(fz), Some(dx), Some(dz)) =
            (num(a, "fx"), num(a, "fz"), num(a, "dx"), num(a, "dz"))
    {
        inputs.aim = Some(Aim { fx, fz, dx, dz });
    }
    inputs
}

/// FNV-1a: the throw's seed, from things every retry of the same roll agrees on.
fn seed(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// Simulates `roll` landing in `player`'s tray among their earlier dice this round, records where
/// everything rests on the player, and returns the throw for every phone to play back.
fn throw(game_id: &str, round_id: i64, player: &mut Player, roll: &Roll, inputs: &Inputs) -> Value {
    let start = std::time::Instant::now();
    let earlier: Vec<&Dice> = player.rolls.iter().flat_map(|r| &r.dice).collect();
    let mut rest = player
        .rest
        .as_deref()
        .and_then(decode_rest)
        .unwrap_or_default();
    // Rest poses that don't match the dice (an item from before server physics) are no use
    let known = rest.len() == earlier.len();
    let still: Vec<Still> = if known {
        earlier
            .iter()
            .zip(&rest)
            .map(|(d, (pose, _))| Still {
                die: d.id.clone(),
                pose: *pose,
            })
            .collect()
    } else {
        vec![]
    };
    let dice: Vec<&str> = roll.dice.iter().map(|d| d.id.as_str()).collect();
    let pid = public_player_id(&player.id);
    let count = player.rolls.len() + 1;
    let thrown = throw_dice(
        &dice,
        &still,
        inputs,
        seed(&format!("{game_id}:{round_id}:{pid}:{count}")),
    );
    rest.extend(
        thrown
            .rest()
            .iter()
            .copied()
            .zip(thrown.slots.iter().copied()),
    );
    player.rest = known.then(|| encode_rest(&rest));
    timing::record(|s| s.sim += start.elapsed());
    json!({
        "pid": pid,
        "count": count,
        "hz": HZ,
        "frames": encode_frames(&thrown.frames),
        "slots": thrown.slots,
        "hits": thrown.hits.iter().map(|&(f, s)| json!([f, (s * 100.0).round() / 100.0])).collect::<Vec<_>>(),
        "intensity": inputs.intensity,
        "perfect": inputs.perfect,
    })
}

pub async fn roll_dice(services: &Services, session_id: &str, inputs: Inputs) -> Result<()> {
    let changed = with_retry(|| async {
        let (session_id, mut game) = session_game(services, session_id).await?;
        let is_mr_eleven = game.mr_eleven == session_id;
        let Some(player) = game.players.iter_mut().find(|p| p.id == session_id) else {
            return Ok(None); // spectators can't roll
        };
        if player.finished {
            return Ok(None);
        }

        let new_roll = rules::decide_dice_values(
            &player.rolls,
            player.win_counter,
            player.nickname.as_deref(),
            services.config.rigged_dice_enabled,
            &*services.pick,
        )?;
        let thrown = throw(&game.id, game.round_id, player, &new_roll, &inputs);
        player.rolls.push(new_roll);
        let result = rules::calculate_individual_result(&player.rolls, is_mr_eleven);
        player.finished = result.turn_finished;
        player.outcome = result.note;

        game.modified_action = GameAction::RollDice;
        game.modified_by = session_id;
        if game.players.iter().all(|p| p.finished) {
            rules::finish_round(&mut game)?;
        }

        let mut tx = Transaction::new();
        tx.put_game(&mut game);
        services.commit(tx).await?;
        Ok(Some((game, thrown)))
    })
    .await?;

    if let Some((game, thrown)) = changed {
        notify_game_state_with(services, &game, Some(thrown)).await?;
    }
    Ok(())
}

pub async fn start_spectating(services: &Services, session_id: &str) -> Result<()> {
    let changed = with_retry(|| async {
        let (session_id, mut game) = session_game(services, session_id).await?;
        let Some(index) = game.players.iter().position(|p| p.id == session_id) else {
            return Ok(None);
        };
        game.modified_action = GameAction::StartSpectating;
        game.modified_by = session_id;
        let player = game.players.remove(index);
        game.spectators.push(Spectator::from_player(player, None));

        if !game.round_finished && game.players.iter().all(|p| p.finished) {
            rules::finish_round(&mut game)?;
        }

        let mut tx = Transaction::new();
        tx.put_game(&mut game);
        services.commit(tx).await?;
        Ok(Some(game))
    })
    .await?;

    if let Some(game) = changed {
        notify_game_state(services, &game).await?;
    }
    Ok(())
}

pub async fn stop_spectating(services: &Services, session_id: &str) -> Result<()> {
    let changed = with_retry(|| async {
        let (session_id, mut game) = session_game(services, session_id).await?;
        let Some(index) = game.spectators.iter().position(|s| s.id == session_id) else {
            return Ok(None);
        };
        game.modified_action = GameAction::StopSpectating;
        game.modified_by = session_id;
        let spectator = game.spectators.remove(index);
        game.players.push(Player::joining(
            &spectator.id,
            spectator.account_id,
            spectator.nickname,
            spectator.connection_id,
            spectator.look,
        ));

        let mut tx = Transaction::new();
        tx.put_game(&mut game);
        services.commit(tx).await?;
        Ok(Some(game))
    })
    .await?;

    if let Some(game) = changed {
        notify_game_state(services, &game).await?;
    }
    Ok(())
}
