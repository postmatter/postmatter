//! A sans-IO client core: it owns client state and turns inputs (server
//! frames, user actions) into outputs (frames to send, history to fetch, what
//! changed) and view models for the UI. It does no I/O, has no clock and no
//! async runtime, so the same code can run natively, in WebAssembly, or under
//! Swift and Kotlin.
//!
//! `ts/core.ts` implements the same behaviour in TypeScript; the conformance
//! check in `crates/tools` requires the two to produce identical output.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};

use protocol::{Channel, ClientFrame, Id, Message, Presence, Reaction, ServerEvent, User, id_str};
use serde::Serialize;

/// How long a typing notice stays visible, in milliseconds.
pub const TYPING_TTL_MS: i64 = 5_000;

#[derive(Debug, Default, Serialize)]
pub struct Output {
    pub effects: Vec<Effect>,
    #[serde(with = "id_str::vec")]
    pub changed: Vec<Id>,
    pub sidebar: bool,
    pub users: bool,
    pub resync: bool,
}

impl Output {
    fn touch(&mut self, channel: Id) {
        if !self.changed.contains(&channel) {
            self.changed.push(channel);
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Effect {
    Frame {
        frame: ClientFrame,
    },
    FetchHistory {
        #[serde(with = "id_str")]
        channel_id: Id,
        #[serde(with = "id_str::opt")]
        before: Option<Id>,
    },
}

#[derive(Debug, Serialize)]
pub struct ChannelView {
    #[serde(with = "id_str")]
    pub id: Id,
    pub name: String,
    pub topic: String,
    pub archived: bool,
    pub has_more: bool,
    pub unread: u32,
    pub messages: Vec<MessageView>,
    pub typing: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct MessageView {
    /// The message ID, or the send nonce while it is pending.
    pub key: String,
    pub author: String,
    pub body: String,
    pub created_at: i64,
    pub edited: bool,
    pub state: SendState,
    pub reactions: Vec<ReactionView>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SendState {
    Sent,
    Pending,
    Failed,
}

#[derive(Debug, Serialize)]
pub struct ReactionView {
    pub emoji: String,
    pub count: u32,
    pub mine: bool,
}

#[derive(Debug, Serialize)]
pub struct SidebarItem {
    #[serde(with = "id_str")]
    pub id: Id,
    pub name: String,
    pub unread: u32,
    pub archived: bool,
}

#[derive(Debug)]
struct Pending {
    nonce: String,
    body: String,
    created_at: i64,
    failed: bool,
}

#[derive(Debug)]
struct ChannelState {
    info: Channel,
    messages: BTreeMap<Id, Message>,
    pending: Vec<Pending>,
    last_read: Option<Id>,
    has_more: bool,
    loaded: bool,
    typing: Vec<(Id, i64)>,
}

impl ChannelState {
    fn new(info: Channel) -> Self {
        Self {
            info,
            messages: BTreeMap::new(),
            pending: Vec::new(),
            last_read: None,
            has_more: true,
            loaded: false,
            typing: Vec::new(),
        }
    }

    fn unread(&self, me: Id) -> u32 {
        let from = self.last_read.map_or(0, |id| id.saturating_add(1));
        self.messages.range(from..).filter(|(_, m)| m.author_id != me).count() as u32
    }
}

#[derive(Debug, Default)]
pub struct Core {
    me: Id,
    cursor: u64,
    users: HashMap<Id, User>,
    presence: HashMap<Id, Presence>,
    channels: HashMap<Id, ChannelState>,
}

impl Core {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    /// Apply one WebSocket frame: a JSON array of server events.
    pub fn apply_frame(&mut self, json: &str) -> Result<Output, serde_json::Error> {
        let events: Vec<ServerEvent> = serde_json::from_str(json)?;
        let mut out = Output::default();
        for ev in events {
            self.apply(ev, &mut out);
        }
        Ok(out)
    }

    /// Returns false (and the caller drops the event) if `cursor` is a
    /// duplicate already applied before a resume.
    fn advance(&mut self, cursor: u64) -> bool {
        if cursor <= self.cursor {
            return false;
        }
        self.cursor = cursor;
        true
    }

    pub fn apply(&mut self, ev: ServerEvent, out: &mut Output) {
        match ev {
            ServerEvent::Ready { cursor, user_id, users, channels, read_states } => {
                self.cursor = cursor;
                self.me = user_id;
                self.users = users.into_iter().map(|u| (u.id, u)).collect();
                let mut keep = std::mem::take(&mut self.channels);
                for c in channels {
                    let id = c.id;
                    let state = match keep.remove(&id) {
                        Some(mut s) => {
                            s.info = c;
                            s
                        }
                        None => ChannelState::new(c),
                    };
                    self.channels.insert(id, state);
                    out.touch(id);
                }
                for rs in read_states {
                    if let Some(c) = self.channels.get_mut(&rs.channel_id) {
                        c.last_read = rs.last_read_id;
                    }
                }
                out.sidebar = true;
                out.users = true;
            }
            ServerEvent::History { channel_id, messages, has_more } => {
                if let Some(c) = self.channels.get_mut(&channel_id) {
                    for m in messages {
                        c.messages.insert(m.id, m);
                    }
                    c.has_more = has_more;
                    c.loaded = true;
                    out.touch(channel_id);
                    out.sidebar = true;
                }
            }
            ServerEvent::MessageCreated { cursor, message } => {
                if self.advance(cursor) {
                    self.insert_message(message, out);
                }
            }
            ServerEvent::MessageEdited { cursor, channel_id, id, body, edited_at } => {
                if self.advance(cursor)
                    && let Some(c) = self.channels.get_mut(&channel_id)
                    && let Some(m) = c.messages.get_mut(&id)
                {
                    m.body = body;
                    m.edited_at = Some(edited_at);
                    out.touch(channel_id);
                }
            }
            ServerEvent::MessageDeleted { cursor, channel_id, id } => {
                if self.advance(cursor)
                    && let Some(c) = self.channels.get_mut(&channel_id)
                    && c.messages.remove(&id).is_some()
                {
                    out.touch(channel_id);
                    out.sidebar = true;
                }
            }
            ServerEvent::ReactionAdded { cursor, channel_id, message_id, user_id, emoji } => {
                if self.advance(cursor)
                    && let Some(c) = self.channels.get_mut(&channel_id)
                    && let Some(m) = c.messages.get_mut(&message_id)
                {
                    match m.reactions.iter_mut().find(|r| r.emoji == emoji) {
                        Some(r) => {
                            if !r.users.contains(&user_id) {
                                r.users.push(user_id);
                            }
                        }
                        None => m.reactions.push(Reaction { emoji, users: vec![user_id] }),
                    }
                    out.touch(channel_id);
                }
            }
            ServerEvent::ReactionRemoved { cursor, channel_id, message_id, user_id, emoji } => {
                if self.advance(cursor)
                    && let Some(c) = self.channels.get_mut(&channel_id)
                    && let Some(m) = c.messages.get_mut(&message_id)
                    && let Some(i) = m.reactions.iter().position(|r| r.emoji == emoji)
                {
                    m.reactions[i].users.retain(|u| *u != user_id);
                    if m.reactions[i].users.is_empty() {
                        m.reactions.remove(i);
                    }
                    out.touch(channel_id);
                }
            }
            ServerEvent::ChannelCreated { cursor, channel } => {
                if self.advance(cursor) && !self.channels.contains_key(&channel.id) {
                    let id = channel.id;
                    self.channels.insert(id, ChannelState::new(channel));
                    out.touch(id);
                    out.sidebar = true;
                }
            }
            ServerEvent::ChannelUpdated { cursor, channel_id, name, topic } => {
                if self.advance(cursor)
                    && let Some(c) = self.channels.get_mut(&channel_id)
                {
                    c.info.name = name;
                    c.info.topic = topic;
                    out.touch(channel_id);
                    out.sidebar = true;
                }
            }
            ServerEvent::ChannelArchived { cursor, channel_id } => {
                if self.advance(cursor)
                    && let Some(c) = self.channels.get_mut(&channel_id)
                {
                    c.info.archived = true;
                    out.touch(channel_id);
                    out.sidebar = true;
                }
            }
            ServerEvent::MemberJoined { cursor, channel_id, user_id } => {
                if self.advance(cursor)
                    && let Some(c) = self.channels.get_mut(&channel_id)
                    && !c.info.members.contains(&user_id)
                {
                    c.info.members.push(user_id);
                    out.touch(channel_id);
                    out.sidebar = true;
                }
            }
            ServerEvent::MemberLeft { cursor, channel_id, user_id } => {
                if self.advance(cursor)
                    && let Some(c) = self.channels.get_mut(&channel_id)
                {
                    let before = c.info.members.len();
                    c.info.members.retain(|u| *u != user_id);
                    if c.info.members.len() != before {
                        out.touch(channel_id);
                        out.sidebar = true;
                    }
                }
            }
            ServerEvent::UserUpdated { cursor, user } => {
                if self.advance(cursor) {
                    self.users.insert(user.id, user);
                    out.users = true;
                }
            }
            ServerEvent::ReadMarker { cursor, channel_id, last_read_id } => {
                if self.advance(cursor)
                    && let Some(c) = self.channels.get_mut(&channel_id)
                    && c.last_read.is_none_or(|r| r < last_read_id)
                {
                    c.last_read = Some(last_read_id);
                    out.touch(channel_id);
                    out.sidebar = true;
                }
            }
            ServerEvent::PresenceChanged { user_id, presence } => {
                self.presence.insert(user_id, presence);
                out.users = true;
            }
            ServerEvent::Typing { channel_id, user_id, at } => {
                if let Some(c) = self.channels.get_mut(&channel_id) {
                    match c.typing.iter_mut().find(|(u, _)| *u == user_id) {
                        Some(t) => t.1 = at,
                        None => c.typing.push((user_id, at)),
                    }
                    out.touch(channel_id);
                }
            }
            ServerEvent::SendAck { nonce, cursor, message } => {
                let channel_id = message.channel_id;
                if let Some(c) = self.channels.get_mut(&channel_id) {
                    c.pending.retain(|p| p.nonce != nonce);
                    out.touch(channel_id);
                }
                if self.advance(cursor) {
                    self.insert_message(message, out);
                }
            }
            ServerEvent::SendFailed { nonce, reason: _ } => {
                for (id, c) in self.channels.iter_mut() {
                    if let Some(p) = c.pending.iter_mut().find(|p| p.nonce == nonce) {
                        p.failed = true;
                        out.touch(*id);
                    }
                }
            }
            ServerEvent::ResyncRequired {} => {
                self.cursor = 0;
                for c in self.channels.values_mut() {
                    c.messages.clear();
                    c.loaded = false;
                    c.has_more = true;
                }
                out.resync = true;
                out.sidebar = true;
            }
        }
    }

    fn insert_message(&mut self, m: Message, out: &mut Output) {
        let me = self.me;
        let Some(c) = self.channels.get_mut(&m.channel_id) else {
            return;
        };
        if m.author_id == me
            && let Some(nonce) = &m.nonce
        {
            c.pending.retain(|p| &p.nonce != nonce);
        }
        out.touch(m.channel_id);
        out.sidebar = true;
        c.messages.insert(m.id, m);
    }

    /// The user sends a message: show it at once as pending (C-4) and emit
    /// the frame.
    pub fn send(&mut self, channel_id: Id, body: &str, nonce: &str, now: i64) -> Output {
        let mut out = Output::default();
        if let Some(c) = self.channels.get_mut(&channel_id) {
            c.pending.push(Pending {
                nonce: nonce.to_owned(),
                body: body.to_owned(),
                created_at: now,
                failed: false,
            });
            out.touch(channel_id);
            out.effects.push(Effect::Frame {
                frame: ClientFrame::Send { channel_id, body: body.to_owned(), nonce: nonce.to_owned() },
            });
        }
        out
    }

    pub fn retry(&mut self, nonce: &str) -> Output {
        let mut out = Output::default();
        for (id, c) in self.channels.iter_mut() {
            if let Some(p) = c.pending.iter_mut().find(|p| p.nonce == nonce && p.failed) {
                p.failed = false;
                out.touch(*id);
                out.effects.push(Effect::Frame {
                    frame: ClientFrame::Send { channel_id: *id, body: p.body.clone(), nonce: p.nonce.clone() },
                });
            }
        }
        out
    }

    /// The socket (re)connected: ask the server for everything after our
    /// cursor (C-5).
    pub fn connected(&mut self) -> Output {
        let mut out = Output::default();
        out.effects.push(Effect::Frame { frame: ClientFrame::Resume { cursor: self.cursor } });
        out
    }

    /// The user opened a channel: fetch history if none is loaded.
    pub fn open(&mut self, channel_id: Id) -> Output {
        let mut out = Output::default();
        if let Some(c) = self.channels.get(&channel_id)
            && !c.loaded
        {
            out.effects.push(Effect::FetchHistory { channel_id, before: None });
        }
        out
    }

    /// The user scrolled to the top: fetch the page before the oldest message.
    pub fn fetch_older(&mut self, channel_id: Id) -> Output {
        let mut out = Output::default();
        if let Some(c) = self.channels.get(&channel_id)
            && c.has_more
        {
            let before = c.messages.keys().next().copied();
            out.effects.push(Effect::FetchHistory { channel_id, before });
        }
        out
    }

    pub fn mark_read(&mut self, channel_id: Id) -> Output {
        let mut out = Output::default();
        if let Some(c) = self.channels.get_mut(&channel_id)
            && let Some(&last) = c.messages.keys().next_back()
            && c.last_read.is_none_or(|r| r < last)
        {
            c.last_read = Some(last);
            out.touch(channel_id);
            out.sidebar = true;
            out.effects.push(Effect::Frame { frame: ClientFrame::MarkRead { channel_id, last_read_id: last } });
        }
        out
    }

    fn author(&self, id: Id) -> String {
        self.users.get(&id).map_or_else(|| "unknown".to_owned(), |u| u.display_name.clone())
    }

    /// The newest `limit` sent messages of a channel, then any pending ones.
    pub fn view(&self, channel_id: Id, limit: usize, now: i64) -> Option<ChannelView> {
        let c = self.channels.get(&channel_id)?;
        let me = self.me;
        let mut messages = Vec::with_capacity(limit.min(c.messages.len()) + c.pending.len());
        let skip = c.messages.len().saturating_sub(limit);
        for m in c.messages.values().skip(skip) {
            messages.push(MessageView {
                key: m.id.to_string(),
                author: self.author(m.author_id),
                body: m.body.clone(),
                created_at: m.created_at,
                edited: m.edited_at.is_some(),
                state: SendState::Sent,
                reactions: m
                    .reactions
                    .iter()
                    .map(|r| ReactionView {
                        emoji: r.emoji.clone(),
                        count: r.users.len() as u32,
                        mine: r.users.contains(&me),
                    })
                    .collect(),
            });
        }
        for p in &c.pending {
            messages.push(MessageView {
                key: p.nonce.clone(),
                author: self.author(me),
                body: p.body.clone(),
                created_at: p.created_at,
                edited: false,
                state: if p.failed { SendState::Failed } else { SendState::Pending },
                reactions: Vec::new(),
            });
        }
        let typing = c
            .typing
            .iter()
            .filter(|(u, at)| *u != me && now - *at < TYPING_TTL_MS)
            .map(|(u, _)| self.author(*u))
            .collect();
        Some(ChannelView {
            id: channel_id,
            name: c.info.name.clone(),
            topic: c.info.topic.clone(),
            archived: c.info.archived,
            has_more: c.has_more,
            unread: c.unread(me),
            messages,
            typing,
        })
    }

    /// Channels the user is a member of, by name.
    pub fn sidebar(&self) -> Vec<SidebarItem> {
        let me = self.me;
        let mut items: Vec<SidebarItem> = self
            .channels
            .values()
            .filter(|c| c.info.members.contains(&me))
            .map(|c| SidebarItem {
                id: c.info.id,
                name: c.info.name.clone(),
                unread: c.unread(me),
                archived: c.info.archived,
            })
            .collect();
        items.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        items
    }
}
