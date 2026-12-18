# Big-three team chat API and data-model prior art (Mattermost, Slack, Discord)

Research date: 2026-12-18. Lens: a single-server Rust chat server for 100-200 users with web, iOS and Android clients.

Source-quality notes that apply throughout:

- Discord's developer docs moved to `docs.discord.com/developers/...` (301 from `discord.com/developers/docs/...`). Mattermost's `developers.mattermost.com/api-documentation` now 301s to `docs.mattermost.com/api`.
- Mattermost facts come mostly from the OpenAPI source fragments and Go model files on the `master` branch of `mattermost/mattermost`, read on the research date.
- Discord read-state facts come from Userdoccers, a community-maintained reference for the undocumented user API. Treat these as unofficial.
- Items under "Gaps" marked "recollection, unverified" are things I believe from background knowledge but did not confirm against a source in this session. The report writer should not present them as sourced facts.
- Pages I could not read (returned empty): Mattermost's Elasticsearch setup and scaling-for-enterprise pages. Several Mattermost facts about Collapsed Reply Threads and hardware sizing come from a search-result summary of the linked pages, not a full read; these are flagged inline.

## REST/HTTP API shape: resources, versioning, auth, pagination, rate limits, errors, idempotency

### Takeaway
The three platforms span the design space: Discord is resource-oriented REST with path versioning and snowflake-anchored pagination, Mattermost is REST under `/api/v4` with a mix of page/offset and post-ID anchors, and Slack is RPC-over-HTTP with an `ok` envelope and opaque cursors. For a message timeline, Discord's `before`/`after`/`around` + `limit` over sortable IDs, plus a client nonce for send idempotency, is the smallest design that covers every client need.

### Cited Findings

**Discord**
- Base URL is `https://discord.com/api` with the version in the path (`/api/v10`). Versions 10 and 9 are available; 8, 7 and 6 are deprecated; 5, 4 and 3 are discontinued and return 400. — [Discord API Reference](https://docs.discord.com/developers/reference)
- Auth is a single `Authorization: TOKEN_TYPE TOKEN` header: `Bot <token>`, `Bearer <oauth access token>`, and `Basic` only for OAuth2 token endpoints. — [Discord API Reference](https://docs.discord.com/developers/reference)
- `GET /channels/{channel.id}/messages` takes `around`, `before`, `after` (snowflakes, mutually exclusive) and `limit` 1-100, default 50. It returns messages newest to oldest. — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- `POST /channels/{channel.id}/messages` accepts `nonce` (integer or string, up to 25 characters) which is echoed in the MESSAGE_CREATE event. With `enforce_nonce: true`, a duplicate nonce from the same author within the past few minutes returns the existing message instead of creating a new one. — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- Content limit is 2000 characters; max request size 25 MiB; up to 10 embeds. — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- Edit is `PATCH /channels/{id}/messages/{id}`; delete returns 204; bulk delete takes 2-100 IDs and fails if any message is older than 2 weeks. Editing content rebuilds the mention fields. From v10, `attachments` on edit must list all retained and new attachments. — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- Validation errors (since v8) use code `50035` "Invalid Form Body" with a nested `errors` object mirroring the request shape; each leaf has `_errors` entries with `code` and `message`. — [Discord API Reference](https://docs.discord.com/developers/reference)
- Rate-limit headers: `X-RateLimit-Limit`, `-Remaining`, `-Reset` (epoch seconds), `-Reset-After` (seconds, may be decimal), `-Bucket`, and on 429 only `-Global` and `-Scope` (`user`, `global`, `shared`). The 429 body has `message`, `retry_after` (float seconds), `global`, optional `code`. — [Discord Rate Limits](https://docs.discord.com/developers/topics/rate-limits)
- Global limit is 50 requests/second for bots; unauthenticated requests are limited by IP. Per-route buckets are keyed with top-level resources (channel, guild, webhook) counted separately. Discord discourages hard-coding limits; clients should read headers. — [Discord Rate Limits](https://docs.discord.com/developers/topics/rate-limits)
- 10,000 invalid requests (401, 403, 429) per 10 minutes per IP triggers a temporary Cloudflare ban. — [Discord Rate Limits](https://docs.discord.com/developers/topics/rate-limits)

**Mattermost**
- API v4 is described as "Stable, semver-tracked": 549 endpoints across 38 resource groups, generated from 56 OpenAPI YAML fragments in `mattermost/mattermost/api/v4/source/`. Verb conventions: GET read, POST create/action, PUT replace, PATCH update fields, DELETE remove. — [Mattermost API landing page](https://docs.mattermost.com/api)
- Login is `POST /api/v4/users/login` with `login_id`, `password`, optional MFA `token`; the session token comes back in a `Token` response header. It is then sent as `Authorization: Bearer <token>` or as the `MMAUTHTOKEN` cookie. Personal access tokens use the same Bearer header and do not expire until revoked. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- Error body fields: `id`, `message`, `request_id`, `status_code`, `is_oauth`, alongside a real HTTP status code. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- Rate-limit headers `X-Ratelimit-Limit`, `X-Ratelimit-Remaining`, `X-Ratelimit-Reset`; exceeding returns 429 with body `limit exceeded`. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- Pagination convention is `page`/`per_page`: max 200 (larger values "silently truncated"), default 60. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- `GET /channels/{channel_id}/posts` mixes three pagination modes: `page`/`per_page` (default 0/60), `before`/`after` post IDs, and `since` (Unix ms; returns posts *modified* after that time and cannot be combined with the others). — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- `GET /users/{user_id}/channels/{channel_id}/posts/unread` returns posts around the user's last-read point, with `limit_before` (default 60, max 200) and `limit_after` (default 60, min 1, max 200). — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- Create post is `POST /api/v4/posts` with `channel_id`, `message`, `root_id`, `file_ids` (up to 5), `props`, `metadata`; query flag `set_online`. — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- The `Post` model has a `PendingPostId` field, but the OpenAPI spec for create post does not document it. — [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go); [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- Mattermost has both `PUT /posts/{post_id}` (omitted fields "will be treated as blank") and `PUT /posts/{post_id}/patch` (partial update). Delete is a soft delete. — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)

**Slack**
- Web API is HTTP RPC: `https://slack.com/api/METHOD_FAMILY.method`. Arguments go in a GET query string, a form-encoded POST body, or (for many write methods) a JSON body. — [Slack Web API](https://docs.slack.dev/apis/web-api/)
- Auth is `Authorization: Bearer <token>`; with JSON bodies the token must be in the header. Tokens can never be query parameters. — [Slack Web API](https://docs.slack.dev/apis/web-api/)
- Every response is a JSON object with boolean `ok`; on failure `error` holds a short machine-readable code; partial problems are reported as `ok: true` with `warning`. — [Slack Web API](https://docs.slack.dev/apis/web-api/)
- Slack is tightening HTTP semantics: from 17 February 2027, GET and HEAD requests carrying a body return HTTP 400. — [Slack Web API](https://docs.slack.dev/apis/web-api/)
- Cursor pagination: `cursor` + `limit`, response `response_metadata.next_cursor`; cursors are opaque, expire, and an empty `next_cursor` marks the end. Recommended limit 100-200, max 1000. A page may contain fewer items than `limit` while more pages exist. — [Slack pagination](https://docs.slack.dev/apis/web-api/pagination)
- Slack carries three pagination generations at once: cursor (current), "timeline" `oldest`/`latest`/`inclusive` (deprecated methods), and "classic" `page`/`count` (still used by `files.list` and the `search.*` methods). — [Slack pagination](https://docs.slack.dev/apis/web-api/pagination)
- Rate limits are tiered per method, per workspace, per app: Tier 1 about 1/min, Tier 2 about 20/min, Tier 3 about 50/min, Tier 4 about 100/min, plus "special" methods. Exceeding returns HTTP 429 with `Retry-After` seconds. Posting is about 1 message per second per channel with bursts allowed. — [Slack rate limits](https://docs.slack.dev/apis/web-api/rate-limits)
- Non-Marketplace (unlisted commercial) apps get Tier 1 limits and at most 15 messages per request from `conversations.history` and `conversations.replies`; internal apps are unaffected. — [Slack rate limits](https://docs.slack.dev/apis/web-api/rate-limits)
- `chat.postMessage` returns `{ok, channel, ts, message}`. Text over the recommended 4,000 characters may be split into multiple messages (`split_message_timestamps`); over 40,000 characters it is truncated with a `message_truncated` warning. — [Slack chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage)
- `chat.postMessage` documents no idempotency key argument. `client_msg_id` appears only in two error descriptions (`duplicate_message_not_found`, `duplicate_channel_not_found`). — [Slack chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage)

### Inferences
- Copy: path versioning (`/api/v1`), one Bearer header for every token type, real HTTP status codes with a small JSON error body carrying a stable machine code and a request id (Mattermost's shape), and Discord's nested per-field validation errors only if forms get complex.
- Copy: one pagination scheme for message history, anchored on message ID with `before`/`after`/`around` + `limit`. Mattermost supporting page/offset, ID anchors and `since` on one endpoint, and Slack carrying three generations, both show the cost of not picking one early.
- Copy: a "posts around my unread marker" endpoint (Mattermost's `posts/unread`). It is the exact query every client makes when opening a channel and saves a round trip on mobile.
- Copy: Discord's `nonce` + `enforce_nonce` as a first-class, server-enforced idempotency key, required on every send. Mobile clients retry on flaky networks, and the echoed nonce lets a client reconcile its optimistic local message with the server event.
- Avoid: Slack's `ok: false` inside HTTP 200. It defeats standard HTTP tooling, proxies and metrics; Slack's own 2027 tightening of GET semantics suggests the loose style ages badly.
- Avoid: two edit endpoints with different omitted-field semantics (Mattermost PUT vs patch). Ship PATCH only.
- Not needed at 100-200 users: per-route rate-limit buckets, global limits, Cloudflare-style ban tiers. A simple per-token and per-IP token bucket with `Retry-After` is enough, mainly to protect login and upload endpoints.

### Gaps
- Mattermost `PostList` response shape (`order`, `posts`, `next_post_id`, `prev_post_id`) was not present in the fetched spec fragment, so it is unconfirmed here.
- How Mattermost uses `pending_post_id` for deduplication (server-side cache window, behaviour on retry) was not confirmed; only the field's existence is sourced.
- Slack's first-party client idempotency behaviour with `client_msg_id` is not publicly documented in the pages read.
- Slack session/cookie auth for first-party clients and OAuth scope design were not researched in depth.
- Recollection, unverified: Slack's May 2025 change notice set `conversations.history`/`replies` to 1 request/minute for new non-Marketplace apps. The rate-limits page confirms the Tier 1 and 15-message caps but did not state the date.

## Realtime: gateways, event envelopes, and resync after reconnect

### Takeaway
Discord's Gateway is the only one of the three with a documented, robust resume protocol: every dispatch carries a sequence number, and a reconnecting client sends its session ID and last sequence to get missed events replayed. Mattermost has an envelope with `seq` but its public docs describe no replay, and Slack moved third parties off its client-style RTM socket entirely onto server-to-server event delivery.

### Cited Findings

**Discord Gateway**
- Envelope is `{op, d, s, t}`: opcode, data, sequence number (dispatch only), event name (dispatch only). — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- Opcodes: 0 Dispatch, 1 Heartbeat, 2 Identify, 6 Resume, 7 Reconnect, 9 Invalid Session, 10 Hello, 11 Heartbeat ACK. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- Connection URL carries version, encoding and optional transport compression: `wss://gateway.discord.gg/?v=10&encoding=json`, with `encoding` `json` or `etf` and `compress` `zlib-stream` or `zstd-stream`. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- Server sends Hello with `heartbeat_interval`. The client's first heartbeat is sent after `heartbeat_interval * jitter` (jitter in 0..1), then every interval. Heartbeat data is the last received sequence number. A missing ACK before the next beat means a zombied connection: close with a non-1000/1001 code and resume. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- Identify carries `token`, `intents`, `properties` (`os`, `browser`, `device`), optional presence and shard. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- READY contains guilds, `session_id` and `resume_gateway_url`. For bots, guilds start as unavailable and are filled in by subsequent GUILD_CREATE events. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- Resume sends `token`, `session_id`, `seq`. Missed events are replayed in order, ending with a RESUMED event. Invalid Session with `d: false` means the client must do a fresh Identify. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- Closing with 1000/1001 invalidates the session; any other close or a TCP drop keeps the session resumable "for a few minutes". — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- Client-to-server limits: payload max 4096 bytes (close code 4002), 120 sends per 60 seconds per connection. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- Intents are a bitfield selecting event groups (for example GUILD_MESSAGES 1<<9, GUILD_MESSAGE_TYPING 1<<11, DIRECT_MESSAGES 1<<12). GUILD_MEMBERS, GUILD_PRESENCES and MESSAGE_CONTENT are privileged. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)
- Sharding routes by `(guild_id >> 22) % num_shards`, with at most 2500 guilds per shard. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)

**Mattermost WebSocket**
- Connect with a standard WebSocket handshake to `/api/v4/websocket`. Authenticate with the cookie or `Authorization` header during the handshake, or afterwards with `{"seq": 1, "action": "authentication_challenge", "data": {"token": "..."}}`; success returns `{"status": "OK", "seq_reply": 1}` and then a `hello` event. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- Event envelope: `{"event": "...", "data": {...}, "broadcast": {"omit_users": null, "user_id": "", "channel_id": "", "team_id": ""}, "seq": 0}`. The `broadcast` object describes delivery scope. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- Documented events (49): added_to_team, authentication_challenge, channel_converted, channel_created, channel_deleted, channel_member_updated, channel_updated, channel_viewed, config_changed, delete_team, direct_added, emoji_added, ephemeral_message, group_added, hello, leave_team, license_changed, memberrole_updated, new_user, plugin_disabled, plugin_enabled, plugin_statuses_changed, post_deleted, post_edited, post_unread, posted, preference_changed, preferences_changed, preferences_deleted, reaction_added, reaction_removed, response, role_updated, shared_channel_remote_updated, status_change, typing, update_team, user_added, user_removed, user_role_updated, user_updated, dialog_opened, thread_updated, thread_follow_changed, thread_read_changed, property_field_created, property_field_updated, property_field_deleted, property_values_updated. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- The socket is also a small RPC channel. Client actions: `user_typing`, `get_statuses`, `get_statuses_by_ids`. Requests carry a client-incremented `seq`; replies carry `seq_reply` with `status` `OK` or `FAIL` and an `error` object. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- The REST history endpoint's `since` parameter returns posts *modified* after a timestamp, which is the documented building block for catching up a channel after a gap. — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)

**Slack**
- Slack's Events API offers two delivery options: a public HTTP request URL or Socket Mode. Each event is a JSON envelope with `type` (`event_callback`), `team_id`, `api_app_id`, inner `event`, `event_id`, `event_time`. — [Slack Events API](https://docs.slack.dev/apis/events-api/)
- HTTP delivery requires a 2xx within three seconds; failures are retried up to 3 times (immediately, 1 minute, 5 minutes) with `x-slack-retry-num` and `x-slack-retry-reason` headers. Delivery is capped at 30,000 events per workspace per app per 60 minutes. — [Slack Events API](https://docs.slack.dev/apis/events-api/)
- The RTM (WebSocket) API is legacy: apps with granular permissions cannot use it, and classic apps "may no longer be created and are soon to be deprecated". Slack recommends Socket Mode. — [Slack legacy RTM API](https://docs.slack.dev/legacy/legacy-rtm-api)
- RTM design details: `rtm.connect` returns a single-use WebSocket URL valid for 30 seconds; the first event is `hello`. Every event is a JSON object with a `type`. Client sends carry a per-connection positive integer `id`, and replies carry `reply_to` and `ok`. After a network reconnect, the initial events may include the reply to the last sent message so the client can confirm receipt. — [Slack legacy RTM API](https://docs.slack.dev/legacy/legacy-rtm-api)
- RTM limits: messages over 16 KB disconnect the client; about 1 message per second; typing indicators at most once every three seconds. — [Slack legacy RTM API](https://docs.slack.dev/legacy/legacy-rtm-api)
- `rtm.start` returned extensive user/workspace/channel state and was "harder to use" with large workspaces; Slack recommended `rtm.connect` plus Web API calls for state. — [Slack legacy RTM API](https://docs.slack.dev/legacy/legacy-rtm-api)
- Slack engineering described the `rtm.start` failure mode: a full snapshot of users, channels, members, latest messages and DMs, causing slow connects, high client memory, expensive restarts and reconnection storms. Lazy loading through the Flannel edge cache shrank the bootstrap payload 7x on a 1.5K-user team and 44x on a 32K-user team. — [Slack Engineering: Flannel](https://slack.engineering/flannel-an-application-level-edge-cache-to-make-slack-scale/)
- Slack's first-party message path: client sends via the Webapp HTTP API, not the socket; the message then fans out through Channel Servers to Gateway Servers to client websockets. Transient events such as typing go client to websocket directly and are not persisted. — [Slack Engineering: Real-time Messaging](https://slack.engineering/real-time-messaging/)

### Inferences
- Copy Discord's resume shape, simplified: a per-user (or global) monotonically increasing event sequence, a `hello` carrying heartbeat interval, heartbeats that echo the last sequence, and `resume(session, last_seq)` backed by a bounded in-memory ring buffer. If the gap exceeds the buffer, send an explicit "invalid session, do a full resync" signal. On a single Rust process this is a few hundred lines and is directly testable.
- All three converge on "writes over HTTP, events over the socket". Slack sends messages via HTTP even in its own clients; Mattermost's socket RPC is limited to typing and status. This keeps auth, validation, rate limiting and idempotency in one code path. Only ephemeral signals (typing, presence queries) belong on the socket.
- At 100-200 users, a full-state READY/bootstrap payload (all channels, members, users, unread markers) is fine and simpler than lazy loading; Slack's own number for where it hurt was thousands of users. Design the payload so user and member lists can be made lazy later (separate keys, no assumptions that every user is preloaded).
- Not needed: intents, sharding, ETF encoding, regional gateways, `resume_gateway_url`. Worth considering cheaply: per-message-deflate or zstd transport compression for mobile.
- Mattermost's `broadcast` scope object leaking into the client envelope is internal routing detail; clients do not need it. Keep the envelope to type, sequence and payload.
- Mobile clients (iOS/Android) will not hold a socket in the background, so the resync path (resume or REST catch-up by "changes since") is the common case, not the exception. It should be designed and load-tested first, not bolted on.

### Gaps
- Mattermost's reconnect and missed-event behaviour is not described in the public API docs, and a targeted search found nothing Mattermost-specific. Recollection, unverified: newer Mattermost servers support "reliable WebSockets" where the client reconnects with `connection_id` and `sequence_number` query parameters and the server replays from a per-connection buffer, falling back to a full REST refetch otherwise. This needs confirmation against the server source (`server/channels/app/platform/web_conn.go`) before it is cited.
- Discord's user-client READY payload (read states, private channels, user settings, lazy guild/member loading via opcode 14) is not officially documented; only the bot-facing READY was confirmed. Lazy member loading was not researched.
- The duration of Discord's resumable window is given only as "a few minutes".
- Slack Socket Mode envelope details (`envelope_id` acknowledgement) were not fetched.

## IDs and ordering

### Takeaway
Discord's 64-bit time-sortable snowflake is the strongest of the three designs: one integer is the identity, the sort key, the pagination cursor and the unread marker. Slack's per-channel `ts` string and Mattermost's random 26-character ID plus separate `create_at` each split those roles and pay for it.

### Cited Findings
- Discord snowflakes are 64-bit, returned as strings in the HTTP API. Layout: 42 bits of milliseconds since the Discord epoch 1420070400000 (bits 63-22), 5 bits worker ID, 5 bits process ID, 12 bits per-process increment. A timestamp converts to a snowflake with `(timestamp_ms - EPOCH) << 22`, so any time can be used as a pagination anchor. — [Discord API Reference](https://docs.discord.com/developers/reference)
- Discord: "All IDs are Snowflakes, so they sort chronologically", which is what lets the message store partition by (channel ID, time bucket). — [Discord: How Discord Stores Trillions of Messages](https://discord.com/blog/how-discord-stores-trillions-of-messages)
- Slack's `ts` is the message ID, unique only within a channel/conversation. It looks like an epoch timestamp with fractional digits "but it is an identifier". It is used to fetch, reply to, and modify a message. — [Slack: Retrieving messages](https://docs.slack.dev/messaging/retrieving-messages)
- Fetching one Slack message by ID is done through the history endpoint: `conversations.history` with `latest=<ts>`, `inclusive=true`, `limit=1`. — [Slack: Retrieving messages](https://docs.slack.dev/messaging/retrieving-messages)
- Mattermost posts have a separate `Id` and `CreateAt`, plus `UpdateAt`, `EditAt`, `DeleteAt`, and `OriginalId`. — [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go)
- Mattermost history pagination accepts post IDs as `before`/`after` anchors, and separately a `since` millisecond timestamp. — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- Unofficial Discord docs confirm the practical payoff: because snowflakes increase monotonically, "unread" is simply any entity whose ID is greater than the last acknowledged ID. — [Userdoccers: Read State (unofficial)](https://discord-userdoccers.pages.dev/topics/read-state)

### Inferences
- Copy: a time-ordered 64-bit integer message ID. On a single server the worker/process bits are unnecessary; a strictly monotonic generator (millisecond timestamp plus counter, never going backwards) gives a total order across the whole server, which is stronger than Discord's guarantee. It fits a native integer primary key in SQLite or Postgres and clusters inserts at the end of the B-tree.
- Serialize IDs as strings in JSON (Discord does) because JavaScript numbers lose precision above 2^53.
- Avoid Slack's `ts`: per-channel uniqueness means every reference needs a (channel, ts) pair, it is a string that looks like a float (a long-standing source of client bugs when parsed numerically), and there is no clean "get message by ID".
- Avoid Mattermost's split: random IDs do not sort, so the server must resolve an anchor post to its `create_at` before paginating, and ordering by a millisecond timestamp needs a tiebreaker. Random 26-character text keys are also larger and index less well than a 64-bit integer.
- ULID/UUIDv7 are the 128-bit equivalents; for a single server the 64-bit integer is smaller and faster. This is a design judgment, not a sourced comparison.

### Gaps
- Recollection, unverified: Mattermost IDs are 26-character base32-encoded UUIDs, and messages created in the same millisecond can order ambiguously. Not confirmed in a fetched source.
- No primary source was found on Slack's internal reasons for choosing `ts` or regret about it.

## Threads model

### Takeaway
There are three models: Slack and Mattermost store replies in the parent channel with a pointer to the root message (flat, one level), while Discord makes each thread a separate channel with its own membership, archiving and permissions. The root-pointer model is far simpler; Discord's own documentation of caveats and Mattermost's costly retrofit of per-thread read state are the two cautionary tales.

### Cited Findings

**Slack**
- A message with `thread_ts` belongs to a thread; `thread_ts == ts` marks the parent; a different `thread_ts` marks a reply. A parent keeps its `thread_ts` even after all replies are deleted. — [Slack: Retrieving messages](https://docs.slack.dev/messaging/retrieving-messages)
- `conversations.replies` returns the parent first, then replies, with cursor pagination. Parents carry `reply_count`, `latest_reply`, `reply_users`, `reply_users_count`, and per-user `subscribed`, `last_read`, `unread_count`. The parent's embedded `replies` array is deprecated. — [Slack: Retrieving messages](https://docs.slack.dev/messaging/retrieving-messages)
- Replies are posted with `thread_ts` set to the parent's `ts` ("not a reply's"), and `reply_broadcast` also sends the reply to the channel. — [Slack chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage)

**Mattermost**
- Posts carry `RootId` plus denormalized thread fields on the root: `ReplyCount`, `LastReplyAt`, `Participants`, `IsFollowing`. — [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go)
- `GET /posts/{post_id}/thread` paginates with `perPage`, `fromPost`, `fromCreateAt`, `direction` (`up`/`down`), and has `collapsedThreads` / `collapsedThreadsExtended` flags. The channel history endpoint also takes `collapsedThreads`, `collapsedThreadsExtended` and `skipFetchThreads`. — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- Collapsed Reply Threads (CRT) duplicated counters across the model: channels track `TotalMsgCount` and `TotalMsgCountRoot`, `LastPostAt` and `LastRootPostAt`; channel members track `MsgCount` and `MsgCountRoot`, `MentionCount` and `MentionCountRoot`. — [Mattermost channel.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel.go); [Mattermost channel_member.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel_member.go)
- CRT added three WebSocket events: `thread_updated`, `thread_follow_changed`, `thread_read_changed`. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- (Search-result summary, pages not read in full.) CRT added a `Threads` table and a `ThreadMemberships` table for per-user follow and read state. Mattermost states CRT raises load on application and database servers, recommended upgrading to v7.0+ for the performance work, and its v5.35 upgrade note warned the schema migration could be noticeably slow with a database CPU spike. A later migration deleting orphaned `ThreadMemberships` rows runs as a single unbatched delete joining threads and channel members. — [Mattermost support: enabling CRT (Beta)](https://support.mattermost.com/hc/en-us/articles/4413183568276); [Mattermost admin guide to CRT](https://support.mattermost.com/hc/en-us/articles/6880701948564); [v5.35 upgrade note](https://forum.mattermost.com/t/important-upgrade-note-for-v5-35-release/11666); [Important upgrade notes](https://docs.mattermost.com/administration-guide/upgrade/important-upgrade-notes)

**Discord**
- Threads are "temporary sub-channels" reusing the channel object, with `parent_id`, `owner_id`, `message_count`, `member_count` (approximate, stops at 50) and `thread_metadata` (`archived`, `archive_timestamp`, `auto_archive_duration`, `locked`). — [Discord Threads](https://docs.discord.com/developers/topics/threads)
- A public thread's ID equals its starter message ID; if that message is deleted, the thread is orphaned. Inside the thread, the first message is a contentless `THREAD_STARTER_MESSAGE` that only references the source message. — [Discord Threads](https://docs.discord.com/developers/topics/threads)
- Threads have their own membership objects, auto-archive after inactivity, and guilds have a cap on active threads. Archived threads are not synced over the gateway. — [Discord Threads](https://docs.discord.com/developers/topics/threads)
- Threads need their own permission bits: "The SEND_MESSAGES permission has no effect in threads"; `SEND_MESSAGES_IN_THREADS` is required. — [Discord Threads](https://docs.discord.com/developers/topics/threads)
- Documented sync caveats: losing channel access sends no Thread Delete event; gaining access requires a dedicated Thread List Sync event; forum thread counters do not trigger channel updates and must be maintained client-side from message events; there are four separate enumeration routes for active/archived/public/private threads. — [Discord Threads](https://docs.discord.com/developers/topics/threads)
- Discord separately has inline replies: message type 19 with `message_reference`, and `referenced_message` semantics where an absent field means "not fetched" and `null` means "deleted". — [Discord Message resource](https://docs.discord.com/developers/resources/message)

### Inferences
- Simplest model that satisfies v1: a nullable `root_id` on the message row (one level deep, replies live in the parent channel's table), plus denormalized `reply_count`, `last_reply_at` and a small participants list on the root. This is the Slack/Mattermost shape and needs one extra index, `(root_id, id)`.
- The expensive part is not storing threads; it is per-user thread read state and follow state. Mattermost retrofitted that (CRT) onto a model where replies counted as channel messages, and ended up with doubled counters (`*Root` variants), two rendering modes selected by query flags, and heavy migrations. The lesson is to decide on day one whether thread replies count toward channel unread. Choosing "replies do not bump channel unread; followed threads have their own unread marker" from the start avoids ever needing both counter sets.
- If the snowflake rule "unread = id greater than last-read id" is used, a thread membership row is just `(user_id, root_id, last_read_id, following)`, with no counters to keep consistent.
- Avoid Discord's threads-as-channels for this scope: it brings archiving, separate membership sync, extra permission bits and several sync edge cases that Discord itself documents. Its benefits (independent permissions, forum channels) are not in the v1 feature list.
- Slack's `reply_broadcast` ("also send to channel") is a small feature with outsized model impact (one message visible in two timelines). It is safe to defer.

### Gaps
- No primary-source user or developer complaints about each thread model were collected (Hacker News and GitHub issue research was not done within the budget). Claims about what users "complain about" would need separate sourcing.
- Exact schema of Mattermost's `Threads` and `ThreadMemberships` tables was not read from source.
- Slack's internal handling of thread unread state is not public beyond the `subscribed`/`last_read`/`unread_count` fields.

## Unread/read state, mentions, and notification preferences

### Takeaway
Two models exist: Mattermost keeps counters on the membership row (messages seen vs. channel total, mention count) alongside a `last_viewed_at` timestamp, while Discord keeps a per-channel "last acked message ID" plus a mention count and derives unread by ID comparison. The ID-marker model has less state to keep consistent and falls out naturally from sortable IDs.

### Cited Findings
- Mattermost `ChannelMember` fields: `LastViewedAt`, `MsgCount`, `MentionCount`, `MentionCountRoot`, `UrgentMentionCount`, `MsgCountRoot`, `NotifyProps`, `LastUpdateAt`, plus role fields. — [Mattermost channel_member.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel_member.go)
- Mattermost channels carry `TotalMsgCount`, `TotalMsgCountRoot`, `LastPostAt`, `LastRootPostAt`. — [Mattermost channel.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel.go)
- Mattermost per-channel notification properties and allowed values: desktop and push `default|all|mention|none`; mark-unread `all|mention`; email `default|true|false`; `ignore_channel_mentions` `default|off|on`; `channel_auto_follow_threads` `off|on`. — [Mattermost channel_member.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel_member.go)
- Mattermost supports "mark unread from this post": `POST /users/{user_id}/posts/{post_id}/set_unread`. Related WebSocket events are `channel_viewed` and `post_unread`. — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml); [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- (Unofficial.) Discord read state object: `id` (channel), `last_message_id` (last acked), `mention_count`, `last_pin_timestamp`, `flags`, `last_viewed`. A channel is unread when the channel's `last_message_id` is greater than the read state's. — [Userdoccers: Read State (unofficial)](https://discord-userdoccers.pages.dev/topics/read-state)
- (Unofficial.) Discord ack endpoints: `POST /channels/{channel.id}/messages/{message.id}/ack` (with `manual` and `mention_count` for mark-as-unread) and `POST /read-states/ack-bulk` taking an array of `{channel_id, message_id}`. Acks fire a MESSAGE_ACK gateway event so the user's other devices update. The older ack `token` is now ignored by the service. — [Userdoccers: Read State (unofficial)](https://discord-userdoccers.pages.dev/topics/read-state)
- Discord channel objects expose `last_message_id`, and message objects carry resolved `mentions`, `mention_roles`, `mention_everyone`; mentions are recomputed on edit. — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- Slack thread parents expose per-user `last_read` and `unread_count`. — [Slack: Retrieving messages](https://docs.slack.dev/messaging/retrieving-messages)

### Inferences
- Copy Discord's shape: per (user, channel) store `last_read_id` and `mention_count`; store `last_message_id` on the channel. "Has unread" is one integer comparison, computable in the bootstrap payload for all channels with no counting query. The exact unread number, if the UI wants it, is a bounded count over an index.
- Mattermost's counter-difference model (`total_msg_count - msg_count`) needs every post and delete to maintain counters correctly, and doubled when threads changed what counts. Avoid.
- Mentions should be parsed server-side at write time into a structured list on the message, and the mention counter incremented in the same transaction. Recompute on edit, as Discord does.
- Multi-device sync needs an explicit read-state event (Discord MESSAGE_ACK, Mattermost `channel_viewed`), and mark-as-unread should be designed in from the start because it is the one operation that moves the marker backwards.
- A bulk-ack endpoint is cheap and is what "mark all as read" and mobile catch-up need.
- Mattermost's notify-props vocabulary (`all | mention | none` per channel, with a user-level default) is a reasonable minimal preference model for v1.

### Gaps
- Slack `conversations.mark` and Slack notification preferences were not fetched. Recollection, unverified: `conversations.mark` takes `channel` and `ts` and sets the read cursor.
- Discord read states inside the user-client READY payload are not officially documented and were not confirmed.
- Push notification design (APNs/FCM relay, Mattermost's push proxy) was not researched; it matters for iOS/Android and belongs to another research thread.

## DMs and group DMs

### Takeaway
All three model DMs and group DMs as channels with a special type, so messages, history, read state, reactions and search work unchanged. This is uniformly regarded as the right call and should be copied.

### Cited Findings
- Mattermost channel types: `O` open, `P` private, `D` direct, `G` group (a newer `S` type also exists in the source). — [Mattermost channel.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel.go)
- Mattermost guarantees one DM channel per pair by naming it deterministically: the two user IDs sorted and joined with `__`. Group channel names are the SHA-1 hex of the sorted, concatenated member IDs (validated against `^[a-f0-9]{40}$`). — [Mattermost channel.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel.go)
- Mattermost group messages are limited to 3-8 users (`ChannelGroupMinUsers` = 3, `ChannelGroupMaxUsers` = 8). — [Mattermost channel.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel.go)
- Mattermost has a "group message converted to channel" system post type (`system_gm_to_channel`), and WebSocket events `direct_added` and `group_added`. — [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go); [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- Slack unified its per-type method families (`channels.*`, `groups.*`, `im.*`, `mpim.*`, now deprecated) into `conversations.*`. — [Slack pagination](https://docs.slack.dev/apis/web-api/pagination)
- Discord routes all DM events without a `guild_id`, and DM search needed special handling: DMs are indexed twice, once per recipient, to allow cross-DM search. — [Discord Gateway](https://docs.discord.com/developers/events/gateway); [Discord: How Discord Indexes Trillions of Messages](https://discord.com/blog/how-discord-indexes-trillions-of-messages)

### Inferences
- Copy: a single `channels` table with a `type` column and a uniqueness constraint derived from the sorted member set for DM and group-DM types (Mattermost's deterministic name trick), so "open DM with user X" is an idempotent get-or-create.
- Slack's history is the warning: separate API families per conversation type had to be collapsed into one later. Start with one.
- Because Mattermost keys a group DM by its member-set hash, membership is immutable; adding a person means a new conversation or converting to a private channel. That is a simple, defensible v1 rule.
- With a single search index and per-user permission filtering in the query, Discord's double-indexing of DMs is unnecessary at this scale.

### Gaps
- Discord channel type enum values for DM (1) and GROUP_DM (3) and Slack `is_im`/`is_mpim` flags are recollection, unverified in this session.

## Reactions, custom emoji, attachments and uploads, formatting, edits and deletes

### Takeaway
Reactions are a small set-membership resource keyed by (message, user, emoji) with idempotent PUT/DELETE in Discord's design. For uploads, Mattermost and Slack both use upload-first-then-reference, and Discord returns image dimensions and a thumbhash placeholder with every attachment, which is worth copying for fast, jank-free timelines on mobile.

### Cited Findings

**Reactions**
- Discord: `PUT /channels/{c}/messages/{m}/reactions/{emoji}/@me` to add, `DELETE` on the same path to remove own, `GET .../reactions/{emoji}` to list users (paginated with `after`, limit 1-100, default 25). Custom emoji are addressed as `name:id`. — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- Discord message objects embed aggregated reactions: per emoji `count`, `me`, and `emoji`, not the full user list. — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- Mattermost posts carry a `HasReactions` flag and a `Metadata` field; reaction changes are pushed as `reaction_added` / `reaction_removed`; custom emoji creation as `emoji_added`. — [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go); [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)

**Uploads and attachments**
- Mattermost: files are uploaded first and referenced by ID; a post carries `file_ids`, up to 5 per post. — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- Slack's current flow is three steps: `files.getUploadURLExternal` (filename and byte length, returns `upload_url` and `file_id`), POST the bytes to that URL, then `files.completeUploadExternal` with optional `channel_id` and `initial_comment` to share. Uploads are malware-scanned before becoming available. — [Slack: Working with files](https://docs.slack.dev/messaging/working-with-files)
- Slack file downloads (`url_private`) require the Bearer token on the GET request. — [Slack: Working with files](https://docs.slack.dev/messaging/working-with-files)
- Discord sends message and files in one `multipart/form-data` request: files as `files[n]`, JSON as `payload_json`, with an `attachments` array tying metadata to files. Default limit is 20 MiB per file. — [Discord API Reference](https://docs.discord.com/developers/reference)
- Discord attachment object: `id`, `filename`, `size`, `url`, `proxy_url`, optional `content_type`, `width`, `height`, `placeholder` (thumbhash) and `placeholder_version`, `description` (alt text, max 1024). — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- Discord attachment CDN URLs are signed with expiring `ex`, `is`, `hm` parameters. CDN images are resized on demand via `?size=` with any power of two from 16 to 4096, and served as JPEG, PNG, WebP, AVIF or GIF; WebP/AVIF are recommended for emoji. — [Discord API Reference](https://docs.discord.com/developers/reference)

**Formatting**
- Mattermost message bodies are Markdown. Maximum sizes grew over time: 4000 runes (v1), 65535 bytes (v2), 1,048,576 bytes on fresh installations (v3). — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml); [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go)
- Slack has several parallel content representations on one message: `text` with `mrkdwn` (on by default), Block Kit `blocks`, legacy `attachments`, and a newer `markdown_text` argument (up to 12,000 characters, not combinable with `text` or `blocks`). The returned `message` "may differ from what you sent". — [Slack chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage)
- Mattermost still carries a `slack_attachment` post type for Slack-compatible rich attachments, and a free-form `Props` bag on posts. — [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go)

**Edits and deletes**
- Mattermost posts track `EditAt` and `DeleteAt` separately from `UpdateAt`; delete is soft; events `post_edited` and `post_deleted`. — [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go); [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- Discord messages carry `edited_timestamp` (null if never edited); delete returns 204. — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- System events are modelled as typed messages in the timeline on both Mattermost (`system_join_channel`, `system_header_change`, and about 25 more) and Discord (numeric message types). — [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go); [Discord Message resource](https://docs.discord.com/developers/resources/message)

### Inferences
- Copy Discord's reaction endpoints verbatim in shape: PUT and DELETE are naturally idempotent, so retries are safe without nonces. Embed aggregated `{emoji, count, me}` in the message payload and fetch the user list on demand.
- For uploads at this scale, upload-then-reference (Mattermost) is the best fit: `POST /files` returns an ID plus metadata, and the message references IDs. It decouples slow mobile uploads from message send, permits progress and retry per file, and keeps message create a small JSON request. Slack's three-step presigned flow exists for object-storage offload and is unnecessary with local disk storage, though the same shape maps onto S3-compatible storage later.
- Copy from Discord's attachment object: store `width`, `height`, `content_type` and a blur placeholder (thumbhash/blurhash) at upload time so clients can lay out the timeline before images load. Generate a small fixed set of thumbnails at upload time; on-demand arbitrary resizing needs a cache and is extra moving parts.
- File downloads must be authorized. Slack requires the Bearer header (awkward for `<img>` tags on web); Discord uses expiring signed URLs. For a small self-hosted server, cookie auth on the same origin for web plus Bearer for mobile, or short-lived signed URLs, both work; signed URLs are friendlier to image caching libraries on mobile.
- Avoid Slack's multiple content representations. Pick one: CommonMark-style Markdown source text stored as sent, rendered by clients. Slack's own addition of `markdown_text` years after `mrkdwn` is evidence that the custom dialect was a liability.
- Avoid an untyped `props` bag as an extension point in v1; it becomes de facto API.
- Soft delete with a tombstone event is needed anyway so that reconnecting clients learn about deletions ("changes since" must include deletes).

### Gaps
- Mattermost file upload endpoint details (multipart vs resumable upload sessions, thumbnail/preview generation, image proxy) were not fetched. Recollection, unverified: `POST /api/v4/files` multipart, with server-generated thumbnail and preview images and an optional image proxy.
- Slack's `files.upload` retirement date and thumbnail field names (`thumb_64`, `thumb_360`, etc.) were not on the page read. Recollection, unverified: `files.upload` was sunset in 2025.
- Custom emoji API details (Mattermost `/emoji`, Discord guild emoji limits) and link unfurling/embeds were not researched.
- Mattermost's reaction endpoint shapes were not fetched.

## Search APIs and backends

### Takeaway
Both Mattermost and Discord expose simple search APIs with a few modifiers, backed at scale by Elasticsearch; Discord's published history is a catalogue of the operational cost of running that at scale. None of that machinery is warranted for 100-200 users, where the database's built-in full-text search is sufficient.

### Cited Findings
- Mattermost search: `POST /api/v4/posts/search` (all teams) and `POST /api/v4/teams/{team_id}/posts/search`, with body `terms`, `is_or_search`, `time_zone_offset`, `include_deleted_channels`, `page`, `per_page`. Modifiers inside `terms` include `from:username` and `in:channelname`. `page` and `per_page` only work with Elasticsearch. — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- Slack's `search.messages`, `search.files` and `search.all` still use classic `page`/`count` pagination. — [Slack pagination](https://docs.slack.dev/apis/web-api/pagination)
- Discord's 2017 search design: Elasticsearch on two clusters, messages sharded into indices by guild or DM, lazy indexing ("not all users search"), fed by a Redis-backed queue and bulk-indexing workers. — [Discord: How Discord Indexes Trillions of Messages](https://discord.com/blog/how-discord-indexes-trillions-of-messages)
- Problems Discord hit: the Redis queue dropped messages when it backed up; bulk batches spanning many nodes failed wholesale when one node failed; clusters grew past 200 nodes; rolling upgrades were unsafe, so the log4shell fix required a full search outage; and indices hit Lucene's roughly 2 billion document cap. — [Discord: How Discord Indexes Trillions of Messages](https://discord.com/blog/how-discord-indexes-trillions-of-messages)
- Discord's redesign: Elasticsearch on Kubernetes in "cells" of smaller clusters, Google Cloud Pub/Sub replacing Redis for guaranteed delivery, a Rust message router batching by destination index, and DM messages indexed per user (stored twice) to enable cross-DM search. Results: median query latency from 500 ms to under 100 ms, p99 from 1 s to under 500 ms, across 40 clusters. — [Discord: How Discord Indexes Trillions of Messages](https://discord.com/blog/how-discord-indexes-trillions-of-messages)

### Inferences
- The API to copy is small: one endpoint taking a query string with a handful of modifiers (`from:`, `in:`, date bounds, has-attachment), returning message objects with enough channel context to render and jump to. Use the same cursor pagination as history rather than Mattermost's backend-dependent `page`.
- At 100-200 users the corpus is on the order of low millions of messages over years. SQLite FTS5 or PostgreSQL `tsvector` with a GIN index handles that on a single node, indexed synchronously in the write transaction. That removes Discord's whole class of queue/consistency problems: no lag, no dropped documents, and the index is covered by the same backup.
- The durable lessons from Discord: search indexing must not be able to silently drop writes, and permission filtering belongs in the query. Lazy indexing, sharding, cells and queues are scale artifacts to skip.
- Search needs an "around" history fetch (Discord's `around` parameter) so a client can jump from a result into context.
- Known weak spots of built-in FTS to test early: CJK tokenization, stemming across languages, prefix/typo matching, and emoji or code-snippet search. These should be explicit test cases in the performance suite.

### Gaps
- Mattermost's documentation on when Elasticsearch/OpenSearch is recommended over database search, the limits of its PostgreSQL search, and the status of Bleve could not be read (the page returned empty). Recollection, unverified: Mattermost recommends Elasticsearch/OpenSearch (Enterprise feature) for deployments beyond roughly a few million posts, and Bleve has been deprecated.
- Slack's search backend architecture was not researched.
- Discord's public bot API for message search (added relatively recently) was not verified.

## Typing indicators and presence

### Takeaway
All three treat typing as an ephemeral, unpersisted, client-throttled event, and presence as the first thing that needs to become subscription-based as a workspace grows. At 100-200 users, broadcasting both to everyone is acceptable.

### Cited Findings
- Mattermost: the client sends `user_typing` over the WebSocket with `channel_id` and `parent_id` (thread root); the server broadcasts a `typing` event. Presence is `status_change` events plus `get_statuses` / `get_statuses_by_ids` socket requests. — [Mattermost API introduction.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/introduction.yaml)
- Mattermost couples activity to presence on write: create post has a `set_online` flag. — [Mattermost posts.yaml](https://raw.githubusercontent.com/mattermost/mattermost/master/api/v4/source/posts.yaml)
- Slack RTM: typing indicators at most once every three seconds; since January 2018 `presence_change` events are only sent for users the client has subscribed to with `presence_sub`. — [Slack legacy RTM API](https://docs.slack.dev/legacy/legacy-rtm-api)
- Slack's architecture has dedicated Presence Servers; clients receive presence updates only for users visible on screen. Transient events like typing travel over the websocket and are not persisted. — [Slack Engineering: Real-time Messaging](https://slack.engineering/real-time-messaging/)
- Moving presence to pub/sub cut presence events received by Slack clients by a factor of 5. — [Slack Engineering: Flannel](https://slack.engineering/flannel-an-application-level-edge-cache-to-make-slack-scale/)
- Discord gates typing events behind separate intents (GUILD_MESSAGE_TYPING, DIRECT_MESSAGE_TYPING) and presence behind a privileged intent (GUILD_PRESENCES), reflecting their volume. Initial presence is set in Identify. — [Discord Gateway](https://docs.discord.com/developers/events/gateway)

### Inferences
- Typing: client sends at most one "typing in channel X (thread Y)" every few seconds over the socket; server fans out to channel members' live connections; clients expire the indicator on a timer or on message arrival. No storage and no sequence number (typing should not occupy the resume buffer).
- Presence: derive online/away from socket connection state and heartbeats in memory. With 200 users, sending every presence change to everyone is at most a trickle, so subscriptions are unnecessary; but keep presence in its own event type, outside the durable sequence, so it can be made subscription-based without protocol changes.
- Presence fan-out was Slack's first scaling problem and Discord's privileged intent. It is the feature to keep cheapest and least coupled.

### Gaps
- Discord's typing endpoint (`POST /channels/{id}/typing`) and the roughly 10-second client expiry are recollection, unverified.
- Custom status / do-not-disturb modelling was not researched.

## Engineering write-ups on scaling and storage: lessons at small scale

### Takeaway
The published architectures are dominated by problems a 200-user server will never have (hot partitions, cross-region fan-out, cluster operations). The transferable lessons are about data shape and access paths: time-ordered IDs, channel-keyed message access, bounded startup payloads, and stateless-HTTP-plus-socket fan-out.

### Cited Findings
- Discord's message store went MongoDB to Cassandra to ScyllaDB: 12 Cassandra nodes in 2017, 177 nodes holding trillions of messages by early 2022, then 72 ScyllaDB nodes. Partition key is (channel ID, time bucket). — [Discord: How Discord Stores Trillions of Messages](https://discord.com/blog/how-discord-stores-trillions-of-messages)
- Discord's pain was operational: hot partitions from large servers, compaction backlogs, JVM GC pauses, manual node maintenance. After migration, historical fetch p99 fell from 40-125 ms to 15 ms and insert p99 from 5-70 ms to a steady 5 ms. — [Discord: How Discord Stores Trillions of Messages](https://discord.com/blog/how-discord-stores-trillions-of-messages)
- Discord put Rust "data services" between the API monolith and the database, with request coalescing: the first request for a row spawns a task and concurrent requests for the same row subscribe to it. Built on Tokio. — [Discord: How Discord Stores Trillions of Messages](https://discord.com/blog/how-discord-stores-trillions-of-messages)
- Discord's Rust migrator checkpointed progress in local SQLite and moved up to 3.2 million messages per second, finishing in about 9 days versus an estimated 3 months with Spark. Validation was done by shadow-reading a percentage of traffic from both databases and comparing. — [Discord: How Discord Stores Trillions of Messages](https://discord.com/blog/how-discord-stores-trillions-of-messages)
- Slack's realtime tier is stateful in-memory servers: Channel Servers (consistent-hashed, about 16 million channels per host at peak), Gateway Servers holding websocket subscriptions, Presence Servers; worldwide message delivery in about 500 ms. — [Slack Engineering: Real-time Messaging](https://slack.engineering/real-time-messaging/)
- Slack's startup-payload problem and lazy-loading fix (7x and 44x smaller bootstrap on 1.5K and 32K-user teams); reconnection storms after outages were a named failure mode. — [Slack Engineering: Flannel](https://slack.engineering/flannel-an-application-level-edge-cache-to-make-slack-scale/)
- (Search-result summary, page not read in full.) Mattermost's official sizing lists 1 vCPU and 2 GB RAM for 1-1,000 users on a single server, and 2 vCPUs and 4 GB RAM for 1,000-2,000, with the caveat that usage varies significantly with user behaviour. Mattermost also publishes per-size guides ("Scale Mattermost up to 100 users", "up to 200 users"). — [Mattermost software and hardware requirements](https://docs.mattermost.com/deployment-guide/software-hardware-requirements); [Scale Mattermost up to 200 users](https://docs.mattermost.com/administration-guide/scale/scale-to-200-users.html)

### Inferences
- Everything in the target workload fits in one process and one embedded or single-node database. Mattermost (Go + Postgres) officially serves up to 1,000 users on 1 vCPU / 2 GB; a Rust server should treat that as the ceiling to beat by a wide margin, and it gives a concrete baseline for performance tests (same hardware, same simulated user count).
- Lessons that still apply at small scale:
  - Make (channel_id, message_id) the primary access path for messages. In a relational store that is the clustered or covering index; every history, unread and thread query should be an index range scan. Discord's partition key is the same idea.
  - Keep the bootstrap payload proportional to what the user can see, and measure its size and build time in CI. Slack's failure was unbounded startup state.
  - Fan-out is an in-memory map of channel to connected sessions. Slack's Channel Server/Gateway Server split is this map distributed across machines; one process needs only the map.
  - Reconnection storms are real at any size: a server restart reconnects all clients at once. Jittered reconnect backoff (Discord jitters even the first heartbeat) and a cheap resume path matter.
  - Discord's shadow-read validation and checkpointed migrator are good patterns for the "simple to migrate, backup" requirement: migrations should be resumable and verifiable.
- Complexity explicitly not needed at 100-200 users: Cassandra/Scylla and time-bucketed partitions, request coalescing, consistent hashing, sharded gateways, regional edge caches, separate presence servers, Elasticsearch clusters, message queues between write path and index, per-route rate-limit buckets, intents.

### Gaps
- Mattermost's load-test tooling and published performance methodology were not fetched. Recollection, unverified: Mattermost maintains `mattermost-load-test-ng`, which simulates users via the REST and WebSocket APIs and is a candidate harness model.
- Whether current Mattermost supports only PostgreSQL (MySQL support ended) was not confirmed by an official source in this session; one non-official vendor page claimed MySQL deprecation from v11.
- Discord's Elixir gateway/guild process write-ups and Slack's Vitess/datastore posts were not read.

## Known API design regrets and criticisms

### Takeaway
The strongest evidence of regret is in the vendors' own deprecations and documented caveats, not in forum threads: Slack retired its client-style realtime API and its per-type method families and layered multiple formatting and pagination systems; Mattermost paid heavily to retrofit thread read state; Discord's threads-as-channels came with a long list of documented sync edge cases. Community criticism was not independently sourced in this session.

### Cited Findings
- Slack deprecated RTM in favour of Events API / Socket Mode; new granular-permission apps cannot use RTM at all. — [Slack legacy RTM API](https://docs.slack.dev/legacy/legacy-rtm-api)
- Slack's `rtm.start` full-state bootstrap is documented by Slack as problematic for large workspaces. — [Slack legacy RTM API](https://docs.slack.dev/legacy/legacy-rtm-api); [Slack Engineering: Flannel](https://slack.engineering/flannel-an-application-level-edge-cache-to-make-slack-scale/)
- Slack deprecated `channels.*`, `groups.*`, `im.*`, `mpim.*` list/history methods in favour of unified conversations methods, and still runs three pagination styles. — [Slack pagination](https://docs.slack.dev/apis/web-api/pagination)
- Slack has accumulated `text`/`mrkdwn`, `blocks`, legacy `attachments` and `markdown_text` as overlapping content formats. — [Slack chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage)
- Slack restricts history access for non-Marketplace apps (Tier 1, 15 messages per request), a policy limit that makes third-party clients and archival tools impractical. — [Slack rate limits](https://docs.slack.dev/apis/web-api/rate-limits)
- Slack is only now enforcing basic HTTP semantics (no bodies on GET, from February 2027). — [Slack Web API](https://docs.slack.dev/apis/web-api/)
- Mattermost: CRT required new tables, doubled counters, new events and query-flag-selected response modes, with vendor-acknowledged load increases and slow migrations (search-summary sourced; see Threads section). — [Mattermost support: enabling CRT (Beta)](https://support.mattermost.com/hc/en-us/articles/4413183568276); [Mattermost channel_member.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel_member.go)
- Mattermost's post size limit has been migrated twice (V1 4000 runes, V2 65535 bytes, V3 1 MiB), and the model retains deprecated post types and fields (`system_join_leave`, `system_add_remove`, `PolicyIsActive`). — [Mattermost post.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/post.go); [Mattermost channel.go](https://raw.githubusercontent.com/mattermost/mattermost/master/server/public/model/channel.go)
- Mattermost's API surface has grown to 549 endpoints. — [Mattermost API landing page](https://docs.mattermost.com/api)
- Discord documents its own thread caveats (no delete event on access loss, Thread List Sync, client-maintained counters, `member_count` capped at 50) and emoji routes that "don't follow" normal rate-limit conventions. — [Discord Threads](https://docs.discord.com/developers/topics/threads); [Discord Rate Limits](https://docs.discord.com/developers/topics/rate-limits)
- Discord's `referenced_message` uses three states (absent, null, present) to mean not-fetched, deleted, and available, a subtle contract clients must get right. — [Discord Message resource](https://docs.discord.com/developers/resources/message)
- Discord's user-client features (read states, ack) are not in the official API docs and are documented only by reverse-engineering communities. — [Userdoccers: Read State (unofficial)](https://discord-userdoccers.pages.dev/topics/read-state)

### Inferences
- A pattern across all three: the public API was designed for bots and integrations, and the first-party client API is separate or undocumented (Discord), deprecated (Slack RTM) or the same but sprawling (Mattermost). A new small server has the opposite priority: the client API for web/iOS/Android is the product. Design one documented API that the first-party clients use, and let bots use the same one.
- Copy list (short): path-versioned REST; Bearer tokens; real HTTP status codes plus stable error codes; time-sortable 64-bit IDs; `before`/`after`/`around` pagination; mandatory client nonce on send; socket envelope with type + sequence + payload; resume by last sequence with full-resync fallback; DMs as channel types; `root_id` threads with thread read state designed in from day one; last-read-ID unread model; idempotent PUT/DELETE reactions; upload-then-reference files with dimensions and blur placeholder; database-native FTS.
- Avoid list (short): `ok:false` in HTTP 200; per-channel timestamp IDs; multiple pagination styles; multiple message content formats; untyped props bags; threads as channels; counter-difference unread tracking; full-put edit endpoints; exposing internal routing in the event envelope; anything requiring a second datastore.
- Keep the endpoint count small and treat it as a budget. Mattermost's 549 is what unconstrained growth looks like.

### Gaps
- No Hacker News threads, GitHub issues or developer blog posts were fetched, so there is no direct sourcing for community sentiment (for example on Slack's `ts`, `mrkdwn`, or Discord threads). This is the largest gap against the assignment and would need a dedicated pass.
- No sourced statements from Mattermost, Slack or Discord engineers explicitly calling a design a "mistake" were found; the regrets listed are inferred from deprecations and documented caveats.
