//! Games: creating, joining and leaving them, rounds, rolls and spectating.

use game_physics::codec::{decode_rest, encode_frames, encode_rest};
use game_physics::{Aim, HZ, Inputs, Still, throw_dice};
use serde_json::{Map, Value, json};

use super::{Services, notify_connections, notify_game_state, with_retry};
use crate::error::{GameError, Result};
use crate::models::{
    ConnectionStatus, Dice, GameAction, GameState, Look, Player, Roll, RollResultNote,
    SessionAction, SessionItem, Spectator, public_player_id,
};
use crate::progress::GameWrite;
use crate::rules;
use crate::store::{AfterCommit, Transaction};
use crate::timing;

/// Puts a session in a game: as a player, or as a big screen.
fn seat(game: &mut GameState, session: &SessionItem, screen: bool) {
    if screen {
        let screen = Spectator::big_screen(&session.id, &session.connection_id);
        game.spectators.push(screen);
    } else {
        game.players.push(Player::joining(
            &session.id,
            session.account_id.clone(),
            session.nickname.clone(),
            Some(session.connection_id.clone()),
            session.look.clone(),
        ));
    }
}

/// A big screen starts a game with nobody playing yet.
pub async fn create_game(services: &Services, session_id: &str, screen: bool) -> Result<GameState> {
    let (game, connection_id) = with_retry(|| async {
        let game_id = services.store.new_game_id().await?;
        let mut session = services.store.get_session(session_id).await?;
        session.game_id = Some(game_id.clone());
        session.modified_action = SessionAction::JoinGame;

        let mut game = GameState {
            id: game_id,
            mr_eleven: String::new(),
            players: vec![],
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
        seat(&mut game, &session, screen);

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
    screen: bool,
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
        seat(&mut game, &session, screen);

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
    let before = GameWrite::from(&game);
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

    tx.put_game_and_round(&before, &mut game);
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
        bench_and_return(&mut game);
        if game.players.is_empty() {
            return Ok(None); // everyone's watching: a round nobody plays could never finish
        }
        game.round_id += 1;
        game.round_finished = false;
        game.modified_action = GameAction::NewRound;
        game.modified_by = session_id;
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

/// Between rounds: whoever said I'm Back Baby plays again, anyone who subbed out leaves, and anyone sent
/// to the shower or told to finish their drink sits this round out. Neither of the last two may leave
/// nobody to play, or the round could never finish: then those players stay.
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

    sit_out(game, |p| p.subbing_out);
    sit_out(game, |p| bench_reason(p).is_some());
    for p in game.players.iter_mut() {
        p.subbing_out = false;
    }
}

fn bench_reason(p: &Player) -> Option<RollResultNote> {
    matches!(
        p.outcome,
        RollResultNote::Shower | RollResultNote::FinishDrink
    )
    .then_some(p.outcome)
}

/// Makes spectators of the players `goes` picks, unless that's all of them.
fn sit_out(game: &mut GameState, goes: impl Fn(&Player) -> bool) {
    if game.players.iter().all(&goes) {
        return;
    }
    let (out, staying): (Vec<_>, Vec<_>) = std::mem::take(&mut game.players)
        .into_iter()
        .partition(|p| goes(p));
    game.players = staying;
    for p in out {
        let reason = bench_reason(&p);
        game.spectators.push(Spectator::from_player(p, reason));
    }
}

/// I'm Back Baby: a spectator (benched or just watching) plays again from the next round.
pub async fn im_back(services: &Services, session_id: &str) -> Result<()> {
    let changed = with_retry(|| async {
        let (session_id, mut game) = session_game(services, session_id).await?;
        let Some(spectator) = game.spectators.iter_mut().find(|s| s.id == session_id) else {
            return Ok(None);
        };
        if spectator.returning || spectator.screen {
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

/// A new name in the game, as part of a bigger transaction. Nothing to do if they're not in it any more,
/// or already have that name (a phone sends its name again each time it reconnects).
pub async fn change_nickname(
    services: &Services,
    session_id: &str,
    game_id: &str,
    nickname: &str,
    tx: &mut Transaction,
) -> Result<()> {
    let Some(mut game) = game_with(services, session_id, game_id).await? else {
        return Ok(());
    };
    let players = game.players.iter_mut().map(|p| (&p.id, &mut p.nickname));
    let spectators = game.spectators.iter_mut().map(|s| (&s.id, &mut s.nickname));
    let Some((_, current)) = players.chain(spectators).find(|(id, _)| *id == session_id) else {
        return Ok(());
    };
    if current.as_deref() == Some(nickname) {
        return Ok(());
    }
    *current = Some(nickname.to_string());
    game.modified_action = GameAction::SetNickname;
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
    with_retry(|| async {
        let (session_id, mut game) = session_game(services, session_id).await?;
        let before = GameWrite::from(&game);
        let is_mr_eleven = game.mr_eleven == session_id;
        let Some(player) = game.players.iter_mut().find(|p| p.id == session_id) else {
            return Ok(()); // spectators can't roll
        };
        if player.finished {
            return Ok(());
        }

        let mut new_roll = rules::decide_dice_values(
            &player.rolls,
            player.win_counter,
            player.nickname.as_deref(),
            services.config.rigged_dice_enabled,
            &*services.pick,
        )?;
        let thrown = throw(&game.id, game.round_id, player, &new_roll, &inputs);
        new_roll.perfect = inputs.perfect;
        player.rolls.push(new_roll);
        let result = rules::calculate_individual_result(&player.rolls, is_mr_eleven);
        player.finished = result.turn_finished;
        player.outcome = result.note;
        if matches!(
            result.note,
            RollResultNote::DualWield | RollResultNote::HeadOnTable
        ) {
            player.drink = Some(result.note);
        }

        game.modified_action = GameAction::RollDice;
        game.modified_by = session_id;
        if game.players.iter().all(|p| p.finished) {
            rules::finish_round(&mut game)?;
        }

        let mut tx = Transaction::new();
        tx.put_game_and_round(&before, &mut game);
        tx.then(AfterCommit::NotifyThrow(game, thrown));
        services.commit(tx).await
    })
    .await
}

/// Changes the game this session is in and tells everyone. `change` returns whether it changed anything;
/// nothing happens if it didn't, or if the session isn't in a game.
async fn change_game(
    services: &Services,
    session_id: &str,
    action: GameAction,
    change: impl Fn(&mut GameState) -> Result<bool>,
) -> Result<()> {
    with_retry(|| async {
        let session = services.store.get_session(session_id).await?;
        let Some(game_id) = session.game_id.filter(|g| !g.is_empty()) else {
            return Ok(());
        };
        let Some(mut game) = game_with(services, session_id, &game_id).await? else {
            return Ok(());
        };
        let before = GameWrite::from(&game);
        if !change(&mut game)? {
            return Ok(());
        }
        game.modified_action = action;
        game.modified_by = session_id.to_string();
        let mut tx = Transaction::new();
        tx.put_game_and_round(&before, &mut game);
        tx.then(AfterCommit::NotifyGameState(game));
        services.commit(tx).await
    })
    .await
}

/// Makes the player at `index` a spectator now, which ends the round if it was only waiting for them.
fn leave_table(game: &mut GameState, index: usize, kicked: bool) -> Result<()> {
    let player = game.players.remove(index);
    let mut spectator = Spectator::from_player(player, None);
    spectator.kicked = kicked;
    game.spectators.push(spectator);
    if !game.round_finished && game.players.iter().all(|p| p.finished) {
        rules::finish_round(game)?;
    }
    Ok(())
}

pub async fn start_spectating(services: &Services, session_id: &str) -> Result<()> {
    change_game(services, session_id, GameAction::StartSpectating, |game| {
        let Some(index) = game.players.iter().position(|p| p.id == session_id) else {
            return Ok(false);
        };
        leave_table(game, index, false)?;
        Ok(true)
    })
    .await
}

/// Anyone in the game can take someone else off the table, by public id. They watch until they say
/// they're back.
pub async fn kick(services: &Services, session_id: &str, player_id: &str) -> Result<()> {
    change_game(services, session_id, GameAction::Kick, |game| {
        let target = |p: &Player| p.id != session_id && public_player_id(&p.id) == player_id;
        let Some(index) = game.players.iter().position(target) else {
            return Ok(false);
        };
        leave_table(game, index, true)?;
        Ok(true)
    })
    .await
}

/// Sits this player out until they say they're back. Once they've rolled, the round has to count, so
/// they leave when the next one starts.
pub async fn sub_out(services: &Services, session_id: &str) -> Result<()> {
    change_game(services, session_id, GameAction::SubOut, |game| {
        let Some(index) = game.players.iter().position(|p| p.id == session_id) else {
            return Ok(false);
        };
        let player = &mut game.players[index];
        if game.round_finished || player.rolls.is_empty() {
            leave_table(game, index, false)?;
        } else if player.subbing_out {
            return Ok(false);
        } else {
            player.subbing_out = true;
        }
        Ok(true)
    })
    .await
}

/// They finished the drink they owed.
pub async fn drank(services: &Services, session_id: &str) -> Result<()> {
    change_game(services, session_id, GameAction::Drank, |game| {
        let player = game.players.iter_mut().find(|p| p.id == session_id);
        Ok(player.is_some_and(|p| p.drink.take().is_some()))
    })
    .await
}

pub async fn stop_spectating(services: &Services, session_id: &str) -> Result<()> {
    let changed = with_retry(|| async {
        let (session_id, mut game) = session_game(services, session_id).await?;
        let watching = |s: &Spectator| s.id == session_id && !s.screen;
        let Some(index) = game.spectators.iter().position(watching) else {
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
