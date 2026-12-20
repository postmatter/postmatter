// The same sans-IO client core as crates/core, in TypeScript. Behaviour must
// match the Rust core exactly: the conformance check replays one script
// through both and compares the output byte for byte.
//
// IDs are 64-bit decimal strings. They are compared by length, then
// lexically, which orders decimal numbers without leading zeros.

export const TYPING_TTL_MS = 5000;

type Id = string;

export interface User { id: Id; name: string; display_name: string }
export interface Channel { id: Id; name: string; topic: string; members: Id[]; archived: boolean }
export interface Reaction { emoji: string; users: Id[] }
export interface Message {
  id: Id; channel_id: Id; author_id: Id; body: string; created_at: number;
  edited_at?: number | null; reactions?: Reaction[]; nonce?: string | null;
}

type ClientFrame =
  | { t: "send"; channel_id: Id; body: string; nonce: string }
  | { t: "resume"; cursor: number }
  | { t: "mark_read"; channel_id: Id; last_read_id: Id };

export type Effect =
  | { t: "frame"; frame: ClientFrame }
  | { t: "fetch_history"; channel_id: Id; before: Id | null };

export interface Output { effects: Effect[]; changed: Id[]; sidebar: boolean; users: boolean; resync: boolean }

export interface ReactionView { emoji: string; count: number; mine: boolean }
export interface MessageView {
  key: string; author: string; body: string; created_at: number; edited: boolean;
  state: "sent" | "pending" | "failed"; reactions: ReactionView[];
}
export interface ChannelView {
  id: Id; name: string; topic: string; archived: boolean; has_more: boolean;
  unread: number; messages: MessageView[]; typing: string[];
}
export interface SidebarItem { id: Id; name: string; unread: number; archived: boolean }

function cmpId(a: Id, b: Id): number {
  if (a.length !== b.length) return a.length - b.length;
  return a < b ? -1 : a > b ? 1 : 0;
}

function out(): Output {
  return { effects: [], changed: [], sidebar: false, users: false, resync: false };
}

// Compare strings by Unicode code point, as Rust compares UTF-8 bytes. The
// default JavaScript comparison is by UTF-16 code unit, which orders
// characters above U+FFFF before U+E000..U+FFFF; the conformance check caught
// that on the first run.
function cmpStr(a: string, b: string): number {
  const n = Math.min(a.length, b.length);
  for (let i = 0; i < n; i++) {
    let x = a.charCodeAt(i), y = b.charCodeAt(i);
    if (x !== y) {
      if (x >= 0xd800) x += x < 0xe000 ? 0x2000 : -0x800;
      if (y >= 0xd800) y += y < 0xe000 ? 0x2000 : -0x800;
      return x - y;
    }
  }
  return a.length - b.length;
}

function touch(o: Output, c: Id) {
  if (!o.changed.includes(c)) o.changed.push(c);
}

interface Pending { nonce: string; body: string; created_at: number; failed: boolean }

/// Messages kept sorted by ID, with an index for lookup.
class Messages {
  list: Message[] = [];
  byId = new Map<Id, Message>();

  private lowerBound(id: Id): number {
    let lo = 0, hi = this.list.length;
    while (lo < hi) {
      const mid = (lo + hi) >>> 1;
      if (cmpId(this.list[mid].id, id) < 0) lo = mid + 1; else hi = mid;
    }
    return lo;
  }

  insert(m: Message) {
    const n = this.list.length;
    if (n === 0 || cmpId(this.list[n - 1].id, m.id) < 0) {
      this.list.push(m);
    } else {
      const i = this.lowerBound(m.id);
      if (i < n && this.list[i].id === m.id) this.list[i] = m;
      else this.list.splice(i, 0, m);
    }
    this.byId.set(m.id, m);
  }

  remove(id: Id): boolean {
    if (!this.byId.delete(id)) return false;
    this.list.splice(this.lowerBound(id), 1);
    return true;
  }

  clear() {
    this.list = [];
    this.byId.clear();
  }

  /// Index of the first message with an ID greater than `id`.
  after(id: Id): number {
    const i = this.lowerBound(id);
    return i < this.list.length && this.list[i].id === id ? i + 1 : i;
  }
}

class ChannelState {
  messages = new Messages();
  pending: Pending[] = [];
  last_read: Id | null = null;
  has_more = true;
  loaded = false;
  typing: [Id, number][] = [];
  constructor(public info: Channel) {}

  unread(me: Id): number {
    const l = this.messages.list;
    let n = 0;
    for (let i = this.last_read === null ? 0 : this.messages.after(this.last_read); i < l.length; i++) {
      if (l[i].author_id !== me) n++;
    }
    return n;
  }
}

export class Core {
  private me: Id = "0";
  private cursor_ = 0;
  private users = new Map<Id, User>();
  private presence = new Map<Id, string>();
  private channels = new Map<Id, ChannelState>();

  cursor(): number { return this.cursor_; }

  /// Apply one WebSocket frame: a JSON array of server events.
  applyFrame(json: string): Output {
    const events = JSON.parse(json);
    const o = out();
    for (const ev of events) this.apply(ev, o);
    return o;
  }

  private advance(cursor: number): boolean {
    if (cursor <= this.cursor_) return false;
    this.cursor_ = cursor;
    return true;
  }

  // Events are not validated: the shape is trusted, as the Rust core would
  // have rejected anything that does not match the protocol types.
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  apply(ev: any, o: Output) {
    let c: ChannelState | undefined;
    let m: Message | undefined;
    switch (ev.t) {
      case "ready": {
        this.cursor_ = ev.cursor;
        this.me = ev.user_id;
        this.users = new Map(ev.users.map((u: User) => [u.id, u]));
        const keep = this.channels;
        this.channels = new Map();
        for (const ch of ev.channels as Channel[]) {
          const s = keep.get(ch.id);
          if (s) { s.info = ch; keep.delete(ch.id); }
          this.channels.set(ch.id, s ?? new ChannelState(ch));
          touch(o, ch.id);
        }
        for (const rs of ev.read_states) {
          const s = this.channels.get(rs.channel_id);
          if (s) s.last_read = rs.last_read_id;
        }
        o.sidebar = true;
        o.users = true;
        break;
      }
      case "history":
        if ((c = this.channels.get(ev.channel_id))) {
          for (const msg of ev.messages) c.messages.insert(msg);
          c.has_more = ev.has_more;
          c.loaded = true;
          touch(o, ev.channel_id);
          o.sidebar = true;
        }
        break;
      case "message_created":
        if (this.advance(ev.cursor)) this.insertMessage(ev.message, o);
        break;
      case "message_edited":
        if (this.advance(ev.cursor) && (c = this.channels.get(ev.channel_id)) && (m = c.messages.byId.get(ev.id))) {
          m.body = ev.body;
          m.edited_at = ev.edited_at;
          touch(o, ev.channel_id);
        }
        break;
      case "message_deleted":
        if (this.advance(ev.cursor) && (c = this.channels.get(ev.channel_id)) && c.messages.remove(ev.id)) {
          touch(o, ev.channel_id);
          o.sidebar = true;
        }
        break;
      case "reaction_added":
        if (this.advance(ev.cursor) && (c = this.channels.get(ev.channel_id)) && (m = c.messages.byId.get(ev.message_id))) {
          const rs = (m.reactions ??= []);
          const r = rs.find((r) => r.emoji === ev.emoji);
          if (r) { if (!r.users.includes(ev.user_id)) r.users.push(ev.user_id); }
          else rs.push({ emoji: ev.emoji, users: [ev.user_id] });
          touch(o, ev.channel_id);
        }
        break;
      case "reaction_removed":
        if (this.advance(ev.cursor) && (c = this.channels.get(ev.channel_id)) && (m = c.messages.byId.get(ev.message_id))) {
          const rs = (m.reactions ??= []);
          const i = rs.findIndex((r) => r.emoji === ev.emoji);
          if (i >= 0) {
            rs[i].users = rs[i].users.filter((u) => u !== ev.user_id);
            if (rs[i].users.length === 0) rs.splice(i, 1);
            touch(o, ev.channel_id);
          }
        }
        break;
      case "channel_created":
        if (this.advance(ev.cursor) && !this.channels.has(ev.channel.id)) {
          this.channels.set(ev.channel.id, new ChannelState(ev.channel));
          touch(o, ev.channel.id);
          o.sidebar = true;
        }
        break;
      case "channel_updated":
        if (this.advance(ev.cursor) && (c = this.channels.get(ev.channel_id))) {
          c.info.name = ev.name;
          c.info.topic = ev.topic;
          touch(o, ev.channel_id);
          o.sidebar = true;
        }
        break;
      case "channel_archived":
        if (this.advance(ev.cursor) && (c = this.channels.get(ev.channel_id))) {
          c.info.archived = true;
          touch(o, ev.channel_id);
          o.sidebar = true;
        }
        break;
      case "member_joined":
        if (this.advance(ev.cursor) && (c = this.channels.get(ev.channel_id)) && !c.info.members.includes(ev.user_id)) {
          c.info.members.push(ev.user_id);
          touch(o, ev.channel_id);
          o.sidebar = true;
        }
        break;
      case "member_left":
        if (this.advance(ev.cursor) && (c = this.channels.get(ev.channel_id))) {
          const before = c.info.members.length;
          c.info.members = c.info.members.filter((u) => u !== ev.user_id);
          if (c.info.members.length !== before) {
            touch(o, ev.channel_id);
            o.sidebar = true;
          }
        }
        break;
      case "user_updated":
        if (this.advance(ev.cursor)) {
          this.users.set(ev.user.id, ev.user);
          o.users = true;
        }
        break;
      case "read_marker":
        if (this.advance(ev.cursor) && (c = this.channels.get(ev.channel_id))
          && (c.last_read === null || cmpId(c.last_read, ev.last_read_id) < 0)) {
          c.last_read = ev.last_read_id;
          touch(o, ev.channel_id);
          o.sidebar = true;
        }
        break;
      case "presence_changed":
        this.presence.set(ev.user_id, ev.presence);
        o.users = true;
        break;
      case "typing":
        if ((c = this.channels.get(ev.channel_id))) {
          const t = c.typing.find(([u]) => u === ev.user_id);
          if (t) t[1] = ev.at; else c.typing.push([ev.user_id, ev.at]);
          touch(o, ev.channel_id);
        }
        break;
      case "send_ack":
        if ((c = this.channels.get(ev.message.channel_id))) {
          c.pending = c.pending.filter((p) => p.nonce !== ev.nonce);
          touch(o, ev.message.channel_id);
        }
        if (this.advance(ev.cursor)) this.insertMessage(ev.message, o);
        break;
      case "send_failed":
        for (const [id, ch] of this.channels) {
          const p = ch.pending.find((p) => p.nonce === ev.nonce);
          if (p) { p.failed = true; touch(o, id); }
        }
        break;
      case "resync_required":
        this.cursor_ = 0;
        for (const ch of this.channels.values()) {
          ch.messages.clear();
          ch.loaded = false;
          ch.has_more = true;
        }
        o.resync = true;
        o.sidebar = true;
        break;
      default:
        throw new Error("unknown event " + ev.t);
    }
  }

  private insertMessage(m: Message, o: Output) {
    const c = this.channels.get(m.channel_id);
    if (!c) return;
    if (m.author_id === this.me && m.nonce != null) {
      c.pending = c.pending.filter((p) => p.nonce !== m.nonce);
    }
    touch(o, m.channel_id);
    o.sidebar = true;
    c.messages.insert(m);
  }

  send(channel_id: Id, body: string, nonce: string, now: number): Output {
    const o = out();
    const c = this.channels.get(channel_id);
    if (c) {
      c.pending.push({ nonce, body, created_at: now, failed: false });
      touch(o, channel_id);
      o.effects.push({ t: "frame", frame: { t: "send", channel_id, body, nonce } });
    }
    return o;
  }

  retry(nonce: string): Output {
    const o = out();
    for (const [id, c] of this.channels) {
      const p = c.pending.find((p) => p.nonce === nonce && p.failed);
      if (p) {
        p.failed = false;
        touch(o, id);
        o.effects.push({ t: "frame", frame: { t: "send", channel_id: id, body: p.body, nonce: p.nonce } });
      }
    }
    return o;
  }

  connected(): Output {
    const o = out();
    o.effects.push({ t: "frame", frame: { t: "resume", cursor: this.cursor_ } });
    return o;
  }

  open(channel_id: Id): Output {
    const o = out();
    const c = this.channels.get(channel_id);
    if (c && !c.loaded) o.effects.push({ t: "fetch_history", channel_id, before: null });
    return o;
  }

  fetchOlder(channel_id: Id): Output {
    const o = out();
    const c = this.channels.get(channel_id);
    if (c && c.has_more) {
      const first = c.messages.list[0];
      o.effects.push({ t: "fetch_history", channel_id, before: first ? first.id : null });
    }
    return o;
  }

  markRead(channel_id: Id): Output {
    const o = out();
    const c = this.channels.get(channel_id);
    const l = c?.messages.list;
    if (c && l && l.length > 0) {
      const last = l[l.length - 1].id;
      if (c.last_read === null || cmpId(c.last_read, last) < 0) {
        c.last_read = last;
        touch(o, channel_id);
        o.sidebar = true;
        o.effects.push({ t: "frame", frame: { t: "mark_read", channel_id, last_read_id: last } });
      }
    }
    return o;
  }

  private author(id: Id): string {
    const u = this.users.get(id);
    return u ? u.display_name : "unknown";
  }

  view(channel_id: Id, limit: number, now: number): ChannelView | null {
    const c = this.channels.get(channel_id);
    if (!c) return null;
    const me = this.me;
    const l = c.messages.list;
    const messages: MessageView[] = [];
    for (let i = Math.max(0, l.length - limit); i < l.length; i++) {
      const m = l[i];
      messages.push({
        key: m.id,
        author: this.author(m.author_id),
        body: m.body,
        created_at: m.created_at,
        edited: m.edited_at != null,
        state: "sent",
        reactions: (m.reactions ?? []).map((r) => ({ emoji: r.emoji, count: r.users.length, mine: r.users.includes(me) })),
      });
    }
    for (const p of c.pending) {
      messages.push({
        key: p.nonce,
        author: this.author(me),
        body: p.body,
        created_at: p.created_at,
        edited: false,
        state: p.failed ? "failed" : "pending",
        reactions: [],
      });
    }
    const typing = c.typing.filter(([u, at]) => u !== me && now - at < TYPING_TTL_MS).map(([u]) => this.author(u));
    return {
      id: channel_id,
      name: c.info.name,
      topic: c.info.topic,
      archived: c.info.archived,
      has_more: c.has_more,
      unread: c.unread(me),
      messages,
      typing,
    };
  }

  sidebar(): SidebarItem[] {
    const me = this.me;
    const items: SidebarItem[] = [];
    for (const c of this.channels.values()) {
      if (c.info.members.includes(me)) {
        items.push({ id: c.info.id, name: c.info.name, unread: c.unread(me), archived: c.info.archived });
      }
    }
    items.sort((a, b) => cmpStr(a.name, b.name) || cmpId(a.id, b.id));
    return items;
  }
}
