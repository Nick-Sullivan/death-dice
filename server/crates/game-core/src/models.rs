//! Items stored in DynamoDB (games, sessions, websocket connections) and the dice inside them.
//!
//! The shape `to_item`/`from_item` write is fixed: history (DynamoDB Streams → S3 → Athena) reads it,
//! and so does every item already in the table. Optional strings are written as `NULL`, numbers as `N`.
//! The serde derives give the plain-JSON form used by the recorded test fixtures.

use std::fmt;

use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::attr::{Attr, Item, Reader, as_map};
use crate::error::{GameError, Result};

/// Timestamps are stored as `%Y-%m-%d %H:%M:%S%.6f`: UTC, no timezone suffix.
const TIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S%.6f";

pub fn format_time(t: &DateTime<Utc>) -> String {
    t.format(TIME_FORMAT).to_string()
}

pub fn parse_time(s: &str) -> Result<DateTime<Utc>> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S"))
        .map(|t| t.and_utc())
        .or_else(|_| DateTime::parse_from_rfc3339(s).map(|t| t.with_timezone(&Utc)))
        .map_err(|_| GameError::Invalid(format!("unreadable timestamp '{s}'")))
}

mod time_serde {
    use super::*;
    pub fn serialize<S: Serializer>(
        t: &DateTime<Utc>,
        s: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&format_time(t))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> std::result::Result<DateTime<Utc>, D::Error> {
        let s = String::deserialize(d)?;
        parse_time(&s).map_err(serde::de::Error::custom)
    }
}

/// How a player appears to everyone else.
///
/// The session id is a secret (it resumes the session), so it must never be broadcast. This is a
/// one-way hash of it: stable for the session, but useless for impersonating anyone.
pub fn public_player_id(session_id: &str) -> String {
    let digest = Sha256::digest(session_id.as_bytes());
    digest.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Declares an enum that is stored and sent as a string.
macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $value:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $value),+ }
            }

            pub fn parse(s: &str) -> Result<Self> {
                match s {
                    $($value => Ok($name::$variant),)+
                    _ => Err(GameError::Invalid(format!("unknown {} '{}'", stringify!($name), s))),
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
                let s = String::deserialize(d)?;
                $name::parse(&s).map_err(serde::de::Error::custom)
            }
        }
    };
}

string_enum!(
    /// The note shown next to a player's result.
    RollResultNote {
        None = "",
        DualWield = "DUAL_WIELD",
        HeadOnTable = "HEAD_ON_TABLE",
        FinishDrink = "FINISH_DRINK",
        Pool = "POOL",
        SipDrink = "SIP_DRINK",
        Shower = "SHOWER",
        ThreeWayTie = "THREE_WAY_TIE",
        Tie = "TIE",
        UhOh = "UH_OH",
        Winner = "WINNER",
        WishPurchase = "WISH_PURCHASE",
        CockringHands = "COCKRING_HANDS",
        DontLose = "DONT_LOSE",
    }
);

string_enum!(ConnectionStatus {
    Connected = "CONNECTED",
    PendingTimeout = "PENDING_TIMEOUT",
});

string_enum!(GameAction {
    CreateGame = "CREATE_GAME",
    JoinGame = "JOIN_GAME",
    LeaveGame = "LEAVE_GAME",
    NewRound = "NEW_ROUND",
    RollDice = "ROLL_DICE",
    StartSpectating = "START_SPECTATING",
    StopSpectating = "STOP_SPECTATING",
    ImBack = "IM_BACK",
    SetLook = "SET_LOOK",
    Kick = "KICK",
    SubOut = "SUB_OUT",
    Drank = "DRANK",
    SetNickname = "SET_NICKNAME",
});

string_enum!(SessionAction {
    CreateConnection = "CREATE_CONNECTION",
    SetNickname = "SET_NICKNAME",
    SetLook = "SET_LOOK",
    JoinGame = "JOIN_GAME",
    PendingTimeout = "PENDING_TIMEOUT",
    Reconnected = "RECONNECTED",
});

/// Whether a result wins, loses, or leaves the win streak alone. Serialised as a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RollResultType {
    None = 0,
    Loser = 1,
    NoChange = 2,
    Winner = 3,
}

impl RollResultType {
    pub fn from_value(v: i64) -> Result<Self> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Loser),
            2 => Ok(Self::NoChange),
            3 => Ok(Self::Winner),
            _ => Err(GameError::Invalid(format!("unknown RollResultType {v}"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollResult {
    pub note: RollResultNote,
    pub kind: RollResultType,
    pub turn_finished: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dice {
    pub id: String,
    pub value: i64,
    pub is_death_dice: bool,
}

impl Dice {
    pub fn new(id: &str, value: i64, is_death_dice: bool) -> Self {
        Self {
            id: id.to_string(),
            value,
            is_death_dice,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Roll {
    pub dice: Vec<Dice>,
    /// Let go right at the top of the strength bar (the phone says so). Written only when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub perfect: bool,
}

impl Roll {
    pub fn values(&self) -> impl Iterator<Item = i64> + '_ {
        self.dice.iter().map(|d| d.value)
    }
}

/// What a player picked for their dice and their area of the table. The ids are the clients' (website2's
/// `dice3d.js` and `mats.js`): the server knows only which achievement unlocks each one
/// (`progress::achievements`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// One skin for each of the first two dice; later dice alternate.
    pub skins: [String; 2],
    pub mat: String,
}

impl Look {
    /// The look, if every id could be one: 1 to 24 of `a-z`, `0-9` and `-`.
    pub fn new(skins: [&str; 2], mat: &str) -> Option<Self> {
        let ok = |id: &str| {
            (1..=24).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
        };
        (skins.iter().all(|s| ok(s)) && ok(mat)).then(|| Self {
            skins: skins.map(str::to_string),
            mat: mat.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: String,
    pub account_id: Option<String>,
    pub nickname: Option<String>,
    pub win_counter: i64,
    pub finished: bool,
    pub outcome: RollResultNote,
    pub rolls: Vec<Roll>,
    pub connection_status: ConnectionStatus,
    /// The websocket connection this player was last seen on, so messages need no session lookup.
    /// Missing on items written before it was added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<String>,
    /// Where this round's dice came to rest, encoded by `game_physics::codec::encode_rest`, so every
    /// phone (and the next throw's physics) has them in the same place. Missing before the first throw
    /// of a round, and on items written before server physics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<String>,
    /// Missing until they pick one, and for clients that can't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    /// The result whose drink they still have to finish (`DUAL_WIELD`, `HEAD_ON_TABLE` or
    /// `COCKRING_HANDS`). It lasts across rounds, until they say they drank it or leave the table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drink: Option<RollResultNote>,
    /// They subbed out after rolling: this round still counts, and they sit out from the next one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub subbing_out: bool,
}

impl Player {
    /// A player as they join: no rolls, no streak, connected.
    pub fn joining(
        id: &str,
        account_id: Option<String>,
        nickname: Option<String>,
        connection_id: Option<String>,
        look: Option<Look>,
    ) -> Self {
        Self {
            id: id.to_string(),
            account_id,
            nickname,
            win_counter: 0,
            finished: false,
            outcome: RollResultNote::None,
            rolls: vec![],
            connection_status: ConnectionStatus::Connected,
            connection_id,
            rest: None,
            look,
            drink: None,
            subbing_out: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spectator {
    pub id: String,
    pub account_id: Option<String>,
    pub nickname: Option<String>,
    /// As on `Player`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<String>,
    /// Why the game sat this player out (`SHOWER` or `FINISH_DRINK`), or None if they chose to watch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub benched: Option<RollResultNote>,
    /// They tapped I'm Back Baby: they play again from the next round.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub returning: bool,
    /// Someone else took them off the table.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kicked: bool,
    /// A TV or laptop showing the table. Nobody's playing on it, so it never becomes a player.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub screen: bool,
    /// As on `Player`, kept for when they play again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
}

impl Spectator {
    /// A player leaving the table: benched for `benched`, or just watching.
    pub fn from_player(player: Player, benched: Option<RollResultNote>) -> Self {
        Self {
            id: player.id,
            account_id: player.account_id,
            nickname: player.nickname,
            connection_id: player.connection_id,
            benched,
            returning: false,
            kicked: false,
            screen: false,
            look: player.look,
        }
    }

    /// A big screen. It has no account, so watching counts in nobody's stats, and its name is for clients
    /// that show it as an ordinary spectator.
    pub fn big_screen(id: &str, connection_id: &str) -> Self {
        Self {
            id: id.to_string(),
            account_id: None,
            nickname: Some("Big screen".into()),
            connection_id: Some(connection_id.to_string()),
            benched: None,
            returning: false,
            kicked: false,
            screen: true,
            look: None,
        }
    }
}

fn game_table() -> String {
    "Game".to_string()
}

fn connection_table() -> String {
    "Connection".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    pub id: String,
    /// A player id (session id), or "" when nobody is Mr Eleven yet.
    pub mr_eleven: String,
    pub players: Vec<Player>,
    pub spectators: Vec<Spectator>,
    pub round_id: i64,
    pub round_finished: bool,
    pub modified_action: GameAction,
    pub modified_by: String,
    #[serde(with = "time_serde")]
    pub modified_at: DateTime<Utc>,
    #[serde(default = "game_table")]
    pub table: String,
    /// When DynamoDB may delete the item (epoch seconds, its TTL attribute). Every write pushes it
    /// out; items written before TTL existed have none and are never deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    pub version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionItem {
    pub id: String,
    pub connection_id: String,
    pub modified_action: SessionAction,
    #[serde(with = "time_serde")]
    pub modified_at: DateTime<Utc>,
    pub account_id: Option<String>,
    pub game_id: Option<String>,
    pub nickname: Option<String>,
    /// The look they take into games.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    #[serde(default = "connection_table")]
    pub table: String,
    /// When DynamoDB may delete the item (epoch seconds, its TTL attribute). Every write pushes it
    /// out; items written before TTL existed have none and are never deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    pub version: i64,
}

impl SessionItem {
    pub fn new(id: &str, connection_id: &str) -> Self {
        Self {
            id: id.to_string(),
            connection_id: connection_id.to_string(),
            modified_action: SessionAction::CreateConnection,
            modified_at: Utc::now(),
            account_id: None,
            game_id: None,
            nickname: None,
            look: None,
            table: connection_table(),
            expires_at: None,
            version: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebsocketConnectionItem {
    pub connection_id: String,
    pub session_id: Option<String>,
    #[serde(with = "time_serde")]
    pub modified_at: DateTime<Utc>,
    /// When DynamoDB may delete the item (epoch seconds, its TTL attribute). Every write pushes it
    /// out; items written before TTL existed have none and are never deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    pub version: i64,
}

// --- DynamoDB items ---

fn dice_to_attr(d: &Dice) -> Attr {
    Attr::M(
        [
            ("id".into(), Attr::s(&d.id)),
            ("value".into(), Attr::n(d.value)),
            ("is_death_dice".into(), Attr::Bool(d.is_death_dice)),
        ]
        .into(),
    )
}

fn dice_from_attr(a: &Attr) -> Result<Dice> {
    let m = as_map(a, "dice")?;
    let r = Reader::new(m, "dice");
    Ok(Dice {
        id: r.s("id")?,
        value: r.n("value")?,
        is_death_dice: r.bool("is_death_dice")?,
    })
}

fn roll_to_attr(roll: &Roll) -> Attr {
    let dice = Attr::L(roll.dice.iter().map(dice_to_attr).collect());
    let mut m: Item = [("dice".into(), dice)].into();
    if roll.perfect {
        m.insert("perfect".into(), Attr::Bool(true));
    }
    Attr::M(m)
}

fn roll_from_attr(a: &Attr) -> Result<Roll> {
    let m = as_map(a, "roll")?;
    let r = Reader::new(m, "roll");
    let dice = r
        .list("dice")?
        .iter()
        .map(dice_from_attr)
        .collect::<Result<_>>()?;
    Ok(Roll {
        dice,
        perfect: m.contains_key("perfect") && r.bool("perfect")?,
    })
}

/// Adds `expires_at` only when set, so items written before TTL existed round-trip unchanged.
fn with_expiry(mut item: Item, expires_at: Option<i64>) -> Item {
    if let Some(t) = expires_at {
        item.insert("expires_at".into(), Attr::n(t));
    }
    item
}

/// Adds `connection_id` only when known, so items written before it existed round-trip unchanged.
fn with_connection_id(mut m: Item, connection_id: &Option<String>) -> Attr {
    if let Some(id) = connection_id {
        m.insert("connection_id".into(), Attr::s(id));
    }
    Attr::M(m)
}

/// Adds `look` only when there is one, so items written before it existed round-trip unchanged.
fn insert_look(m: &mut Item, look: &Option<Look>) {
    if let Some(look) = look {
        let skins = look.skins.iter().map(Attr::s).collect();
        m.insert(
            "look".into(),
            Attr::M(
                [
                    ("skins".into(), Attr::L(skins)),
                    ("mat".into(), Attr::s(&look.mat)),
                ]
                .into(),
            ),
        );
    }
}

fn look_from(item: &Item) -> Result<Option<Look>> {
    let Some(a) = item.get("look") else {
        return Ok(None);
    };
    let r = Reader::new(as_map(a, "look")?, "look");
    match r.list("skins")? {
        [Attr::S(a), Attr::S(b)] => Ok(Some(Look {
            skins: [a.clone(), b.clone()],
            mat: r.s("mat")?,
        })),
        _ => Err(GameError::Invalid("look: expected two skins".into())),
    }
}

fn player_to_attr(p: &Player) -> Attr {
    let mut m: Item = [
        ("id".into(), Attr::s(&p.id)),
        ("account_id".into(), Attr::opt_s(&p.account_id)),
        ("nickname".into(), Attr::opt_s(&p.nickname)),
        ("win_counter".into(), Attr::n(p.win_counter)),
        ("finished".into(), Attr::Bool(p.finished)),
        ("outcome".into(), Attr::s(p.outcome.as_str())),
        (
            "rolls".into(),
            Attr::L(p.rolls.iter().map(roll_to_attr).collect()),
        ),
        (
            "connection_status".into(),
            Attr::s(p.connection_status.as_str()),
        ),
    ]
    .into();
    // Only once there is one, so items written before it existed round-trip unchanged
    if let Some(rest) = &p.rest {
        m.insert("rest".into(), Attr::s(rest));
    }
    if let Some(drink) = p.drink {
        m.insert("drink".into(), Attr::s(drink.as_str()));
    }
    if p.subbing_out {
        m.insert("subbing_out".into(), Attr::Bool(true));
    }
    insert_look(&mut m, &p.look);
    with_connection_id(m, &p.connection_id)
}

fn player_from_attr(a: &Attr) -> Result<Player> {
    let m = as_map(a, "player")?;
    let r = Reader::new(m, "player");
    Ok(Player {
        id: r.s("id")?,
        account_id: r.opt_s("account_id")?,
        nickname: r.opt_s("nickname")?,
        win_counter: r.n("win_counter")?,
        finished: r.bool("finished")?,
        outcome: RollResultNote::parse(&r.s("outcome")?)?,
        rolls: r
            .list("rolls")?
            .iter()
            .map(roll_from_attr)
            .collect::<Result<_>>()?,
        connection_status: ConnectionStatus::parse(&r.s("connection_status")?)?,
        connection_id: r.opt_s("connection_id")?,
        rest: r.opt_s("rest")?,
        look: look_from(m)?,
        drink: r
            .opt_s("drink")?
            .map(|s| RollResultNote::parse(&s))
            .transpose()?,
        subbing_out: m.contains_key("subbing_out") && r.bool("subbing_out")?,
    })
}

fn spectator_to_attr(s: &Spectator) -> Attr {
    let mut m: Item = [
        ("id".into(), Attr::s(&s.id)),
        ("account_id".into(), Attr::opt_s(&s.account_id)),
        ("nickname".into(), Attr::opt_s(&s.nickname)),
    ]
    .into();
    // Written only when set, so spectators look as they always have unless benched or coming back
    if let Some(reason) = s.benched {
        m.insert("benched".into(), Attr::s(reason.as_str()));
    }
    if s.returning {
        m.insert("returning".into(), Attr::Bool(true));
    }
    if s.kicked {
        m.insert("kicked".into(), Attr::Bool(true));
    }
    if s.screen {
        m.insert("screen".into(), Attr::Bool(true));
    }
    insert_look(&mut m, &s.look);
    with_connection_id(m, &s.connection_id)
}

fn spectator_from_attr(a: &Attr) -> Result<Spectator> {
    let m = as_map(a, "spectator")?;
    let r = Reader::new(m, "spectator");
    Ok(Spectator {
        id: r.s("id")?,
        account_id: r.opt_s("account_id")?,
        nickname: r.opt_s("nickname")?,
        connection_id: r.opt_s("connection_id")?,
        benched: r
            .opt_s("benched")?
            .map(|s| RollResultNote::parse(&s))
            .transpose()?,
        returning: m.contains_key("returning") && r.bool("returning")?,
        kicked: m.contains_key("kicked") && r.bool("kicked")?,
        screen: m.contains_key("screen") && r.bool("screen")?,
        look: look_from(m)?,
    })
}

impl GameState {
    pub fn to_item(&self) -> Item {
        let item: Item = [
            ("id".into(), Attr::s(&self.id)),
            ("mr_eleven".into(), Attr::s(&self.mr_eleven)),
            (
                "players".into(),
                Attr::L(self.players.iter().map(player_to_attr).collect()),
            ),
            (
                "spectators".into(),
                Attr::L(self.spectators.iter().map(spectator_to_attr).collect()),
            ),
            ("round_id".into(), Attr::n(self.round_id)),
            ("round_finished".into(), Attr::Bool(self.round_finished)),
            (
                "modified_action".into(),
                Attr::s(self.modified_action.as_str()),
            ),
            ("modified_by".into(), Attr::s(&self.modified_by)),
            (
                "modified_at".into(),
                Attr::s(format_time(&self.modified_at)),
            ),
            ("table".into(), Attr::s(&self.table)),
            ("version".into(), Attr::n(self.version)),
        ]
        .into();
        with_expiry(item, self.expires_at)
    }

    pub fn from_item(item: &Item) -> Result<Self> {
        let r = Reader::new(item, "game");
        Ok(Self {
            id: r.s("id")?,
            mr_eleven: r.opt_s("mr_eleven")?.unwrap_or_default(),
            players: r
                .list("players")?
                .iter()
                .map(player_from_attr)
                .collect::<Result<_>>()?,
            spectators: r
                .list_or_empty("spectators")?
                .iter()
                .map(spectator_from_attr)
                .collect::<Result<_>>()?,
            round_id: r.n_or("round_id", 0)?,
            round_finished: r.bool("round_finished")?,
            modified_action: GameAction::parse(&r.s("modified_action")?)?,
            modified_by: r.opt_s("modified_by")?.unwrap_or_default(),
            modified_at: parse_time(&r.s("modified_at")?)?,
            table: r.opt_s("table")?.unwrap_or_else(game_table),
            expires_at: r.opt_n("expires_at")?,
            version: r.n("version")?,
        })
    }
}

impl SessionItem {
    pub fn to_item(&self) -> Item {
        let mut item: Item = [
            ("id".into(), Attr::s(&self.id)),
            ("connection_id".into(), Attr::s(&self.connection_id)),
            (
                "modified_action".into(),
                Attr::s(self.modified_action.as_str()),
            ),
            (
                "modified_at".into(),
                Attr::s(format_time(&self.modified_at)),
            ),
            ("account_id".into(), Attr::opt_s(&self.account_id)),
            ("game_id".into(), Attr::opt_s(&self.game_id)),
            ("nickname".into(), Attr::opt_s(&self.nickname)),
            ("table".into(), Attr::s(&self.table)),
            ("version".into(), Attr::n(self.version)),
        ]
        .into();
        insert_look(&mut item, &self.look);
        with_expiry(item, self.expires_at)
    }

    pub fn from_item(item: &Item) -> Result<Self> {
        let r = Reader::new(item, "session");
        Ok(Self {
            id: r.s("id")?,
            connection_id: r.s("connection_id")?,
            modified_action: SessionAction::parse(&r.s("modified_action")?)?,
            modified_at: parse_time(&r.s("modified_at")?)?,
            account_id: r.opt_s("account_id")?,
            game_id: r.opt_s("game_id")?,
            nickname: r.opt_s("nickname")?,
            look: look_from(item)?,
            table: r.opt_s("table")?.unwrap_or_else(connection_table),
            expires_at: r.opt_n("expires_at")?,
            version: r.n("version")?,
        })
    }
}

impl WebsocketConnectionItem {
    pub fn new(connection_id: &str) -> Self {
        Self {
            connection_id: connection_id.to_string(),
            session_id: None,
            modified_at: Utc::now(),
            expires_at: None,
            version: 0,
        }
    }

    pub fn to_item(&self) -> Item {
        let item: Item = [
            ("connection_id".into(), Attr::s(&self.connection_id)),
            ("session_id".into(), Attr::opt_s(&self.session_id)),
            (
                "modified_at".into(),
                Attr::s(format_time(&self.modified_at)),
            ),
            ("version".into(), Attr::n(self.version)),
        ]
        .into();
        with_expiry(item, self.expires_at)
    }

    pub fn from_item(item: &Item) -> Result<Self> {
        let r = Reader::new(item, "websocket connection");
        Ok(Self {
            connection_id: r.s("connection_id")?,
            session_id: r.opt_s("session_id")?,
            modified_at: parse_time(&r.s("modified_at")?)?,
            expires_at: r.opt_n("expires_at")?,
            version: r.n("version")?,
        })
    }
}
