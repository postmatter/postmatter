//! Writes the benchmark inputs and the conformance script to `data/`.
//!
//! Deterministic: a fixed seed, no clock. Usage: `gen <out-dir>`.
#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use protocol::{Channel, Message, Presence, ReadState, Reaction, ServerEvent, User};
use serde_json::{Value, json};

const USERS: u64 = 200;
const CHANNELS: u64 = 50;
const HISTORY: usize = 50;
const SINGLES: usize = 2_000;
const BATCHES: usize = 60;
const BASE_MS: i64 = 1_790_000_000_000;

/// xorshift64*: enough for synthetic data.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len() as u64) as usize]
    }
}

/// Time-ordered 64-bit IDs: milliseconds in the high bits, a sequence in the
/// low 22. Every one is above 2^53, so a JSON number would lose precision.
struct Ids {
    ms: i64,
    seq: u64,
}
impl Ids {
    fn next(&mut self) -> (u64, i64) {
        self.ms += 1;
        self.seq = (self.seq + 1) & 0x3F_FFFF;
        (((self.ms as u64) << 22) | self.seq, self.ms)
    }
}

const WORDS: &[&str] = &[
    "the", "deploy", "is", "green", "again", "lunch", "at", "noon", "?", "I", "think", "we", "should",
    "ship", "it", "today", "review", "please", "thanks", "looks", "good", "to", "me", "merged", "the",
    "build", "broke", "on", "arm64", "fixed", "in", "a", "minute", "who", "has", "the", "keys", "for",
    "staging", "naïve", "café", "日本語", "😀", "👍🏽", "ok", "\"quoted\"", "back\\slash", "tab\there",
];

fn body(rng: &mut Rng) -> String {
    let n = 3 + rng.below(28) as usize;
    let mut s = String::new();
    for i in 0..n {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(rng.pick(WORDS));
    }
    match rng.below(40) {
        0 => s.push_str("\nsecond line"),
        1 => s.push('\u{1}'),
        2 => s.push_str(" e\u{301}"),
        _ => {}
    }
    s
}

fn user_id(n: u64) -> u64 {
    (1u64 << 60) | n
}
fn channel_id(n: u64) -> u64 {
    (1u64 << 59) | n
}

const CHANNEL_NAMES: &[&str] = &["general", "random", "dev", "ops", "café", "日本", "🎉-party", "ｆｕｌｌｗｉｄｔｈ"];

struct World {
    rng: Rng,
    ids: Ids,
    cursor: u64,
    me: u64,
    channels: Vec<Channel>,
}

impl World {
    fn new(seed: u64) -> Self {
        let mut rng = Rng(seed);
        let me = user_id(1);
        let channels = (0..CHANNELS)
            .map(|n| {
                let name = if (n as usize) < CHANNEL_NAMES.len() {
                    CHANNEL_NAMES[n as usize].to_owned()
                } else {
                    format!("team-{n:02}")
                };
                let mut members: Vec<u64> = (1..=USERS).filter(|_| rng.below(4) == 0).map(user_id).collect();
                if n % 7 != 6 && !members.contains(&me) {
                    members.push(me);
                }
                Channel { id: channel_id(n), name, topic: format!("Topic of channel {n}"), members, archived: false }
            })
            .collect();
        World { rng, ids: Ids { ms: BASE_MS, seq: 0 }, cursor: 1_000, me, channels }
    }

    fn users(&mut self) -> Vec<User> {
        (1..=USERS)
            .map(|n| User { id: user_id(n), name: format!("user{n}"), display_name: format!("User Number {n}") })
            .collect()
    }

    fn message(&mut self, channel: u64) -> Message {
        let (id, ms) = self.ids.next();
        let author = user_id(1 + self.rng.below(USERS));
        let mut reactions = Vec::new();
        if self.rng.below(5) == 0 {
            let users = (0..1 + self.rng.below(4)).map(|_| user_id(1 + self.rng.below(USERS))).collect::<Vec<_>>();
            let mut users2: Vec<u64> = Vec::new();
            for u in users {
                if !users2.contains(&u) {
                    users2.push(u);
                }
            }
            reactions.push(Reaction { emoji: self.rng.pick(&["👍", "🎉", "❤️", "😂"]).to_string(), users: users2 });
        }
        let body = body(&mut self.rng);
        Message {
            id,
            channel_id: channel,
            author_id: author,
            body,
            created_at: ms,
            edited_at: None,
            reactions,
            nonce: None,
        }
    }

    fn cursor(&mut self) -> u64 {
        self.cursor += 1;
        self.cursor
    }

    fn ready(&mut self) -> ServerEvent {
        let users = self.users();
        let read_states = self
            .channels
            .iter()
            .enumerate()
            .map(|(i, c)| ReadState { channel_id: c.id, last_read_id: if i % 3 == 0 { None } else { Some(0) } })
            .collect();
        ServerEvent::Ready { cursor: self.cursor, user_id: self.me, users, channels: self.channels.clone(), read_states }
    }

    fn history(&mut self, channel: u64, n: usize) -> ServerEvent {
        let messages = (0..n).map(|_| self.message(channel)).collect();
        ServerEvent::History { channel_id: channel, messages, has_more: true }
    }

    fn created(&mut self, channel: u64) -> ServerEvent {
        let message = self.message(channel);
        ServerEvent::MessageCreated { cursor: self.cursor(), message }
    }
}

fn frame(events: &[ServerEvent]) -> String {
    serde_json::to_string(events).unwrap()
}

fn write(dir: &Path, name: &str, data: &str) {
    fs::write(dir.join(name), data).unwrap();
    eprintln!("{name}: {} bytes", data.len());
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "data".into());
    let dir = Path::new(&out);
    fs::create_dir_all(dir).unwrap();

    // Benchmark inputs. The view channel is channel 0 ("general").
    let mut w = World::new(0x5eed_1234_abcd_0001);
    let mut sync = vec![w.ready()];
    for n in 0..CHANNELS {
        sync.push(w.history(channel_id(n), HISTORY));
    }
    write(dir, "sync.json", &frame(&sync));
    let view = channel_id(0);
    let singles: Vec<String> = (0..SINGLES).map(|_| frame(&[w.created(view)])).collect();
    write(dir, "singles.json", &serde_json::to_string(&singles).unwrap());
    let batches: Vec<String> =
        (0..BATCHES).map(|_| frame(&(0..100).map(|_| w.created(view)).collect::<Vec<_>>())).collect();
    write(dir, "batches.json", &serde_json::to_string(&batches).unwrap());
    write(dir, "meta.json", &json!({ "view_channel": view.to_string(), "messages_in_sync": CHANNELS as usize * HISTORY }).to_string());

    // Conformance script: every event type and user action, duplicates from
    // resumes, unknown IDs, and views after each step.
    write(dir, "conformance.jsonl", &conformance());
}

fn step(s: &mut String, v: Value) {
    writeln!(s, "{v}").unwrap();
}

fn conformance() -> String {
    let mut w = World::new(0xc0ff_ee00_0000_0002);
    let mut s = String::new();
    let mut now = BASE_MS + 10_000_000;
    let ready = w.ready();
    step(&mut s, json!({"op": "frame", "data": [ready]}));
    step(&mut s, json!({"op": "sidebar"}));
    let chans: Vec<u64> = w.channels.iter().map(|c| c.id).collect();
    for &c in chans.iter().take(10) {
        step(&mut s, json!({"op": "open", "channel": c.to_string()}));
        let h = w.history(c, 20);
        step(&mut s, json!({"op": "frame", "data": [h]}));
    }
    let mut recent: Vec<(u64, u64)> = Vec::new(); // (channel, message id)
    let mut old_frames: Vec<Value> = Vec::new();
    let mut nonce_n = 0;
    let mut nonces: Vec<(u64, String)> = Vec::new();
    for _ in 0..4_000 {
        now += 1 + w.rng.below(3_000) as i64;
        let c = chans[w.rng.below(12) as usize];
        let roll = w.rng.below(100);
        let ev: Option<ServerEvent> = match roll {
            0..=29 => {
                let ev = w.created(c);
                if let ServerEvent::MessageCreated { message, .. } = &ev {
                    recent.push((c, message.id));
                }
                Some(ev)
            }
            30..=34 if !recent.is_empty() => {
                let &(c, id) = w.rng.pick(&recent);
                let body = body(&mut w.rng);
                Some(ServerEvent::MessageEdited { cursor: w.cursor(), channel_id: c, id, body, edited_at: now })
            }
            35..=37 if !recent.is_empty() => {
                let i = w.rng.below(recent.len() as u64) as usize;
                let (c, id) = recent.swap_remove(i);
                Some(ServerEvent::MessageDeleted { cursor: w.cursor(), channel_id: c, id })
            }
            38..=45 if !recent.is_empty() => {
                let &(c, id) = w.rng.pick(&recent);
                let user_id = if w.rng.below(3) == 0 { w.me } else { user_id(1 + w.rng.below(USERS)) };
                let emoji = w.rng.pick(&["👍", "🎉", "❤️"]).to_string();
                Some(ServerEvent::ReactionAdded { cursor: w.cursor(), channel_id: c, message_id: id, user_id, emoji })
            }
            46..=49 if !recent.is_empty() => {
                let &(c, id) = w.rng.pick(&recent);
                let user_id = if w.rng.below(3) == 0 { w.me } else { user_id(1 + w.rng.below(USERS)) };
                let emoji = w.rng.pick(&["👍", "🎉", "❤️"]).to_string();
                Some(ServerEvent::ReactionRemoved { cursor: w.cursor(), channel_id: c, message_id: id, user_id, emoji })
            }
            50 => {
                let n = 100 + w.rng.below(1_000);
                let channel = Channel {
                    id: channel_id(n),
                    name: format!("new-{n}"),
                    topic: String::new(),
                    members: vec![w.me],
                    archived: false,
                };
                Some(ServerEvent::ChannelCreated { cursor: w.cursor(), channel })
            }
            51 => Some(ServerEvent::ChannelUpdated {
                cursor: w.cursor(),
                channel_id: c,
                name: w.rng.pick(CHANNEL_NAMES).to_string(),
                topic: body(&mut w.rng),
            }),
            52 => Some(ServerEvent::ChannelArchived { cursor: w.cursor(), channel_id: c }),
            53..=54 => {
                let user_id = if w.rng.below(4) == 0 { w.me } else { user_id(1 + w.rng.below(USERS)) };
                Some(ServerEvent::MemberJoined { cursor: w.cursor(), channel_id: c, user_id })
            }
            55..=56 => {
                let user_id = if w.rng.below(4) == 0 { w.me } else { user_id(1 + w.rng.below(USERS)) };
                Some(ServerEvent::MemberLeft { cursor: w.cursor(), channel_id: c, user_id })
            }
            57 => {
                let n = 1 + w.rng.below(USERS);
                Some(ServerEvent::UserUpdated {
                    cursor: w.cursor(),
                    user: User { id: user_id(n), name: format!("user{n}"), display_name: format!("Renamed ✨ {n}") },
                })
            }
            58..=59 if !recent.is_empty() => {
                let &(c, id) = w.rng.pick(&recent);
                Some(ServerEvent::ReadMarker { cursor: w.cursor(), channel_id: c, last_read_id: id })
            }
            60..=63 => Some(ServerEvent::PresenceChanged {
                user_id: user_id(1 + w.rng.below(USERS)),
                presence: *w.rng.pick(&[Presence::Online, Presence::Away, Presence::Offline]),
            }),
            64..=69 => Some(ServerEvent::Typing { channel_id: c, user_id: user_id(1 + w.rng.below(USERS)), at: now }),
            70..=74 => {
                nonce_n += 1;
                let nonce = format!("n-{nonce_n}");
                let body = body(&mut w.rng);
                step(&mut s, json!({"op": "send", "channel": c.to_string(), "body": body, "nonce": nonce, "now": now}));
                nonces.push((c, nonce));
                None
            }
            75..=77 if !nonces.is_empty() => {
                let i = w.rng.below(nonces.len() as u64) as usize;
                let (c, nonce) = nonces.swap_remove(i);
                let mut message = w.message(c);
                message.author_id = w.me;
                message.nonce = Some(nonce.clone());
                recent.push((c, message.id));
                if w.rng.below(2) == 0 {
                    Some(ServerEvent::SendAck { nonce, cursor: w.cursor(), message })
                } else {
                    Some(ServerEvent::MessageCreated { cursor: w.cursor(), message })
                }
            }
            78 if !nonces.is_empty() => {
                let (_, nonce) = w.rng.pick(&nonces).clone();
                step(&mut s, json!({"op": "frame", "data": [ServerEvent::SendFailed { nonce: nonce.clone(), reason: "rate limited".into() }]}));
                if w.rng.below(2) == 0 {
                    step(&mut s, json!({"op": "retry", "nonce": nonce}));
                }
                None
            }
            79..=81 => {
                step(&mut s, json!({"op": "mark_read", "channel": c.to_string()}));
                None
            }
            82 => {
                step(&mut s, json!({"op": "fetch_older", "channel": c.to_string()}));
                let h = w.history(c, 5);
                Some(h)
            }
            83 => {
                // A resume replays events the client already has.
                step(&mut s, json!({"op": "connected"}));
                if !old_frames.is_empty() {
                    let n = old_frames.len().min(5);
                    let replay: Vec<Value> = old_frames[old_frames.len() - n..].to_vec();
                    step(&mut s, json!({"op": "frame", "data": replay}));
                }
                None
            }
            84 => {
                // Events for a channel the client does not know.
                let ev = w.created(channel_id(9_999));
                Some(ev)
            }
            85 if w.rng.below(20) == 0 => {
                step(&mut s, json!({"op": "frame", "data": [ServerEvent::ResyncRequired {}]}));
                let ready = w.ready();
                step(&mut s, json!({"op": "frame", "data": [ready]}));
                None
            }
            _ => None,
        };
        if let Some(ev) = ev {
            let v = serde_json::to_value(&ev).unwrap();
            old_frames.push(v.clone());
            if old_frames.len() > 50 {
                old_frames.remove(0);
            }
            step(&mut s, json!({"op": "frame", "data": [v]}));
        }
        if w.rng.below(4) == 0 {
            step(&mut s, json!({"op": "view", "channel": c.to_string(), "limit": 30, "now": now}));
        }
        if w.rng.below(10) == 0 {
            step(&mut s, json!({"op": "sidebar"}));
        }
    }
    for &c in &chans {
        step(&mut s, json!({"op": "view", "channel": c.to_string(), "limit": 1000, "now": now}));
    }
    step(&mut s, json!({"op": "sidebar"}));
    s
}
