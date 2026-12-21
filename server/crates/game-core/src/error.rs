//! Errors a request can end with.

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum GameError {
    #[error("Unable to get game {0}")]
    GameNotFound(String),
    /// Shows the public id: the session id is a secret and this message is logged.
    #[error("Unable to get session {}", crate::models::public_player_id(.0))]
    SessionNotFound(String),
    #[error("Unable to get websocket connection {0}")]
    ConnectionNotFound(String),
    /// A conditional write failed because someone else changed the item first. Retried by `with_retry`.
    #[error("Transaction cancelled")]
    TransactionCanceled,
    /// The request body was missing something the route needs.
    #[error("Bad request: {0}")]
    BadRequest(String),
    /// Something that should never happen (a broken invariant).
    #[error("{0}")]
    Invalid(String),
    /// An error from the infrastructure (DynamoDB, API Gateway, ...).
    #[error("{0}")]
    Infrastructure(String),
}

pub type Result<T> = std::result::Result<T, GameError>;
