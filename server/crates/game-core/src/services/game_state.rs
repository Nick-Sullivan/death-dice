//! Games: creating, joining and leaving them, rounds, rolls and spectating.

use serde_json::json;

use super::{Services, notify_connections, notify_game_state, with_retry};
use crate::error::{GameError, Result};
use crate::models::{
    ConnectionStatus, GameAction, GameState, Player, RollResultNote, SessionAction, Spectator,
};
use crate::rules;
use crate::store::{AfterCommit, Transaction};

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
        for player in game.players.iter_mut() {
            player.outcome = RollResultNote::None;
            player.finished = false;
            player.rolls.clear();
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

pub async fn roll_dice(services: &Services, session_id: &str) -> Result<()> {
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
        Ok(Some(game))
    })
    .await?;

    if let Some(game) = changed {
        notify_game_state(services, &game).await?;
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
        game.spectators.push(Spectator {
            id: player.id,
            account_id: player.account_id,
            nickname: player.nickname,
            connection_id: player.connection_id,
        });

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
