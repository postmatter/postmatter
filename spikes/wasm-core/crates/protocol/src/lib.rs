//! Wire types for the spike's protocol: what the server sends over the
//! WebSocket and what the client sends back. A stand-in for the planned
//! `crates/protocol`, sized to resemble the MVP (about 15 server event types).
//!
//! IDs are 64-bit and time-ordered. They travel as decimal strings because a
//! JSON number loses precision above 2^53 in JavaScript.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

pub type Id = u64;

/// Serialise a 64-bit ID as a decimal string.
pub mod id_str {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(v: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(v)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        let s = <std::borrow::Cow<'de, str>>::deserialize(d)?;
        s.parse().map_err(D::Error::custom)
    }

    pub mod opt {
        use serde::{Deserialize, Deserializer, Serializer, de::Error};

        pub fn serialize<S: Serializer>(v: &Option<u64>, s: S) -> Result<S::Ok, S::Error> {
            match v {
                Some(v) => s.collect_str(v),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
            let s = <Option<std::borrow::Cow<'de, str>>>::deserialize(d)?;
            s.map(|s| s.parse().map_err(D::Error::custom)).transpose()
        }
    }

    pub mod vec {
        use serde::{Deserialize, Deserializer, Serializer, de::Error, ser::SerializeSeq};

        pub fn serialize<S: Serializer>(v: &[u64], s: S) -> Result<S::Ok, S::Error> {
            let mut seq = s.serialize_seq(Some(v.len()))?;
            for id in v {
                seq.serialize_element(&id.to_string())?;
            }
            seq.end()
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u64>, D::Error> {
            let v = <Vec<std::borrow::Cow<'de, str>>>::deserialize(d)?;
            v.iter().map(|s| s.parse().map_err(D::Error::custom)).collect()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    #[serde(with = "id_str")]
    pub id: Id,
    pub name: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    #[serde(with = "id_str")]
    pub id: Id,
    pub name: String,
    pub topic: String,
    #[serde(with = "id_str::vec")]
    pub members: Vec<Id>,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reaction {
    pub emoji: String,
    #[serde(with = "id_str::vec")]
    pub users: Vec<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    #[serde(with = "id_str")]
    pub id: Id,
    #[serde(with = "id_str")]
    pub channel_id: Id,
    #[serde(with = "id_str")]
    pub author_id: Id,
    pub body: String,
    pub created_at: i64,
    #[serde(default)]
    pub edited_at: Option<i64>,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    #[serde(default)]
    pub nonce: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadState {
    #[serde(with = "id_str")]
    pub channel_id: Id,
    #[serde(with = "id_str::opt")]
    pub last_read_id: Option<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    Online,
    Away,
    Offline,
}

/// One event from the server. `cursor` orders durable events; events at or
/// below the client's cursor are duplicates from a resume and are dropped.
/// Ephemeral events (presence, typing) carry no cursor.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ServerEvent {
    Ready {
        cursor: u64,
        #[serde(with = "id_str")]
        user_id: Id,
        users: Vec<User>,
        channels: Vec<Channel>,
        read_states: Vec<ReadState>,
    },
    History {
        #[serde(with = "id_str")]
        channel_id: Id,
        messages: Vec<Message>,
        has_more: bool,
    },
    MessageCreated {
        cursor: u64,
        message: Message,
    },
    MessageEdited {
        cursor: u64,
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str")]
        id: Id,
        body: String,
        edited_at: i64,
    },
    MessageDeleted {
        cursor: u64,
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str")]
        id: Id,
    },
    ReactionAdded {
        cursor: u64,
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str")]
        message_id: Id,
        #[serde(with = "id_str")]
        user_id: Id,
        emoji: String,
    },
    ReactionRemoved {
        cursor: u64,
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str")]
        message_id: Id,
        #[serde(with = "id_str")]
        user_id: Id,
        emoji: String,
    },
    ChannelCreated {
        cursor: u64,
        channel: Channel,
    },
    ChannelUpdated {
        cursor: u64,
        #[serde(with = "id_str")]
        channel_id: Id,
        name: String,
        topic: String,
    },
    ChannelArchived {
        cursor: u64,
        #[serde(with = "id_str")]
        channel_id: Id,
    },
    MemberJoined {
        cursor: u64,
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str")]
        user_id: Id,
    },
    MemberLeft {
        cursor: u64,
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str")]
        user_id: Id,
    },
    UserUpdated {
        cursor: u64,
        user: User,
    },
    ReadMarker {
        cursor: u64,
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str")]
        last_read_id: Id,
    },
    PresenceChanged {
        #[serde(with = "id_str")]
        user_id: Id,
        presence: Presence,
    },
    Typing {
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str")]
        user_id: Id,
        at: i64,
    },
    SendAck {
        nonce: String,
        cursor: u64,
        message: Message,
    },
    SendFailed {
        nonce: String,
        reason: String,
    },
    ResyncRequired {},
}

/// One frame from the client to the server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ClientFrame {
    Send {
        #[serde(with = "id_str")]
        channel_id: Id,
        body: String,
        nonce: String,
    },
    Resume {
        cursor: u64,
    },
    MarkRead {
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str")]
        last_read_id: Id,
    },
}
