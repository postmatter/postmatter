# Alternative, lightweight and open-protocol team-chat systems (prior art for a small Rust chat server)

Verification legend used throughout:
- **[F]** = I opened the cited page in this session and the claim is taken from it.
- **[S]** = the claim comes from a web-search result summary/snippet for the cited URL; I did not open the page itself. Treat as lower confidence.
- Anything I believe from background knowledge but did not confirm in this session is listed under **Gaps**, not under Cited Findings.

Research date: 2026-12-18.

---

## 1. Per-system stack, required services, footprint, deployment, backup/migration, upgrade pain

### Takeaway
The spread is enormous: Campfire (one container, SQLite, 512 MB) and Ergo (one Go executable, embedded DB) sit at one end; Zulip (Django + Tornado + PostgreSQL + RabbitMQ + Redis + memcached, 4-8 GB for 100+ users), Rocket.Chat (Node + MongoDB replica set, 4 GiB + 4 GiB minimum) and Stoat (about ten containers incl. MongoDB, Redis/KeyDB, RabbitMQ, MinIO) sit at the other. Every system that needs more than one stateful store has a visibly worse backup and upgrade story; the single-volume systems have the simplest ("copy the volume / the DB file").

### Cited Findings

**Zulip**
- App server runs Django (described as the dominant resource user), Tornado, RabbitMQ, Redis and memcached; the database is PostgreSQL (same host or remote). The installer manages nginx, PostgreSQL and Redis through apt. [F] — [Zulip requirements](https://zulip.readthedocs.io/en/latest/production/requirements.html)
- Hardware guidance: minimum 2 GB RAM (+2 GB swap if under 5 GB); "100+ users" = 2 CPU / 4 GB; "100+ daily active users" = 8 GB; 400+ DAU = 16 GB app + 16 GB database. Roughly 10 GB disk per 1M messages plus 1 GB per 1,000 users. Reference: 12K accounts (~300 DAU), 800K messages ran on 16 GB RAM / 4 cores / ~100 GB DB disk. [F] — [Zulip requirements](https://zulip.readthedocs.io/en/latest/production/requirements.html)
- Supported only on Ubuntu 22.04/24.04/26.04 and Debian 12/13 (or the Docker image); must be a dedicated host - installing on a shared server is unsupported. [F] — [Zulip requirements](https://zulip.readthedocs.io/en/latest/production/requirements.html)
- Backup: `manage.py backup` produces one archive with the PostgreSQL DB, `/etc/zulip` settings/secrets and local uploads. Restore requires the *same Zulip version* (identical `showmigrations`) and the *same PostgreSQL version*; same base OS recommended. Not included: logs, S3-stored uploads, SSL certs. Alternatives: wal-g continuous backups (DB only), streaming replication, and a logical JSON export that renumbers IDs, randomises passwords and resets API keys. [F] — [Zulip backups/export](https://zulip.readthedocs.io/en/latest/production/export-and-import.html)
- Upgrade hazard specific to the event system: Tornado must translate pre-upgrade events still sitting in queues, or it can crash during an upgrade. [F] — [Zulip events system](https://zulip.readthedocs.io/en/latest/subsystems/events-system.html)

**Matrix: Synapse**
- Synapse implements Simplified Sliding Sync natively from 1.114; the separate sliding-sync proxy (which duplicated storage and forced a full v2 initial sync on new logins) is deprecated. [F] — [Matrix 2.0 is here](https://matrix.org/blog/2024/10/29/matrix-2.0-is-here/)
- Joining large federated rooms is expensive because the full room state must be generated, validated and stored; older issues recorded ~1 GB RAM spikes in state-group resolution; Synapse docs offer a room-complexity limit (current_state_events / 500) for small machines; Synapse 1.36 notes say the join memory spike was fixed. [S] — [Synapse issue 8428](https://github.com/matrix-org/synapse/issues/8428), [Synapse 1.36.0 release](https://matrix.org/blog/2021/06/15/synapse-1-36-0-released/), [faster remote room joins](https://matrix.org/blog/2022/10/18/testing-faster-remote-room-joins/)
- Idle RAM figures from secondary comparison pages: Synapse ~300-500 MB idle per one table, 800 MB-1 GB per another; 2-8 GB at 1000+ users. Sources disagree by a factor of 2-3. [S] — [matrixdocs server comparison](https://matrixdocs.github.io/docs/servers/comparison), [selfhosting.sh Conduit vs Synapse](https://selfhosting.sh/compare/conduit-vs-synapse/)
- One operator's Synapse database had grown to ~45 GB before they moved to conduwuit. Single anecdote. [S] — [edu4rdshl blog](https://www.edu4rdshl.dev/posts/about-to-leave-matrix-oh-wait-there-s-conduwuit)

**Matrix: Rust homeservers (Conduit -> conduwuit -> Tuwunel / Continuwuity)**
- Tuwunel describes itself as the "Official successor to conduwuit", written in Rust, storing data in RocksDB, shipped as static binaries, deb/rpm, Docker images and distro packages. Config is one TOML file; `server_name` cannot be changed after first run. [F] — [Tuwunel repo](https://github.com/matrix-construct/tuwunel)
- Tuwunel states it is "primarily sponsored by the government of Switzerland" and "used by many companies"; it gives no benchmarks. [F] — [Tuwunel repo](https://github.com/matrix-construct/tuwunel)
- Migration: conduwuit databases migrate in place; *other Conduit forks are not supported*; Synapse migration is "planned" only (issue #2). [F] — [Tuwunel repo](https://github.com/matrix-construct/tuwunel)
- Continuwuity is a separate conduwuit fork that maintains its own forks of rust-rocksdb, RocksDB and jemallocator. [S] — [Continuwuity development docs](https://continuwuity.org/development/)
- Continuwuity issue: RocksDB `allow_fallocate` behaviour on BTRFS caused it to consume gigabytes of disk. [S] — [Continuwuity issue 1462](https://forgejo.ellis.link/continuwuation/continuwuity/issues/1462)
- Conduit-family idle RAM from secondary sources: 20-50 MB (matrixdocs table) to 70-200 MB (selfhosting.sh); 200-500 MB at 1000+ users. No independent benchmark found. [S] — [matrixdocs server comparison](https://matrixdocs.github.io/docs/servers/comparison), [selfhosting.sh Conduit vs Synapse](https://selfhosting.sh/compare/conduit-vs-synapse/)

**Stoat (formerly Revolt)**
- Self-hosted stack includes: MongoDB (primary store), KeyDB/Redis/Valkey, MinIO object storage, RabbitMQ and `pushd` (both added Nov 2024), Caddy, LiveKit (voice; needs 7881/tcp and 50000-50100/udp), plus the API backend, the events server, the Autumn file server, a metadata/image proxy and the web client. Minimum stated: 2 vCPU / 2 GB RAM. [F] — [stoatchat/self-hosted README](https://raw.githubusercontent.com/stoatchat/self-hosted/main/README.md)
- Upgrade notices in that README are a catalogue of manual steps: compose project renamed revolt -> stoat (Oct 5 2025, requires `docker compose -p revolt down`); secrets must be copied from `Revolt.toml` to `secrets.env` or "you may lose access to your files"; MinIO auto-migrates to a new "silo" layout (back up `data/minio` first); Autumn refactor (Sep 30 2024) needed a manual migration script; push config keys renamed `api.*` -> `pushd.*` and must be changed by hand; some versions need a Redis/KeyDB flush or a pinned MinIO tag. [F] — [stoatchat/self-hosted README](https://raw.githubusercontent.com/stoatchat/self-hosted/main/README.md)

**ONCE Campfire (37signals, open source)**
- "Campfire's Docker image contains everything needed for a fully-functional, single-machine deployment": web app, background jobs, caching, file serving and SSL in one image; no external dependencies except SMTP if email is wanted. [F] — [once-campfire README](https://raw.githubusercontent.com/basecamp/once-campfire/main/README.md)
- Stated footprint: "1 CPU core and 512MB of RAM are enough"; 1 core = up to 2,000 simultaneous people at ~320-540 MB; 2 cores = up to 4,000 at ~580-960 MB; 4 cores = up to 6,000 at ~1.1-1.7 GB. [F] — [once-campfire README](https://raw.githubusercontent.com/basecamp/once-campfire/main/README.md)
- The runtime image installs `libsqlite3-0`, `libvips`, `libjemalloc2`, `ffmpeg` and `redis`; exposes 80/443; ships `/hooks` for backup/restore hooks. [F] — [once-campfire Dockerfile](https://raw.githubusercontent.com/basecamp/once-campfire/main/Dockerfile)
- The Procfile runs exactly two processes: `web: bundle exec thrust bin/start-app` and `redis: redis-server config/redis.conf` - i.e. Redis is embedded inside the single container, not an external service. [F] — [once-campfire Procfile](https://raw.githubusercontent.com/basecamp/once-campfire/main/Procfile)
- All state lives in one mounted volume (SQLite DB + uploads at `/rails/storage`); upgrade = pull new image and recreate the container, migrations run on boot; a `prepare-backup` step produces a consistent SQLite snapshot. [S] — [Railway Campfire template](https://railway.com/deploy/campfire-chat), [docsearch copy of Campfire docs](https://docsearch.algolia.com/mcp/docs/repo/basecamp/once-campfire)
- A fork (base14/ember) swaps SQLite for Postgres and a different search backend. [S] — [base-14/ember](https://github.com/base-14/ember)

**Rocket.Chat**
- Requires Node.js 22.x/24.x and MongoDB 8.0+ (Rocket.Chat 9.x); a 3-member replica set is recommended. "Starter" sizing (no HA, up to 500 concurrent users): Rocket.Chat 2 vCPU / 4 GiB / 20 GiB, plus MongoDB 2 vCPU / 4 GiB / 10 GiB. Deployment via Docker Compose, Helm, or manual. Microservices mode only above 5,000 concurrent users. [F] — [Rocket.Chat system requirements](https://docs.rocket.chat/docs/system-requirements)
- Community plan is capped at 200 concurrent users and 10,000 push notifications/month through Rocket.Chat's gateway; the gateway requires registering the workspace with Rocket.Chat Cloud. [S] — [Rocket.Chat fair use](https://www.rocket.chat/contact-sales-fair-use), [Push Notifications FAQ](https://docs.rocket.chat/docs/push-notifications-faq), [Configure push](https://docs.rocket.chat/docs/push)

**IRCv3: Ergo**
- Go server; release archives contain the `ergo` executable plus `default.yaml`. No server-to-server linking: designed to scale up, not out. Claimed to "scale comfortably to 10,000 clients and 2,000 clients per channel". [F] — [Ergo MANUAL](https://raw.githubusercontent.com/ergochat/ergo/master/docs/MANUAL.md)
- State is an embedded database file (`ircd.db`); persistent history can use SQLite (embedded, in-process), MySQL or PostgreSQL; SQLite history benchmarks show "a write bottleneck of approximately 1K messages/events per second". [F] — [Ergo MANUAL](https://raw.githubusercontent.com/ergochat/ergo/master/docs/MANUAL.md)
- Upgrade: stop, back up the DB file, run `ergo upgradedb`, start; or enable `datastore.autoupgrade`, which backs up and upgrades the versioned DB on restart. Config is generally backward and forward compatible. [F] — [Ergo MANUAL](https://raw.githubusercontent.com/ergochat/ergo/master/docs/MANUAL.md)

**XMPP: Prosody**
- Prosody ships MAM (mod_mam, mod_muc_mam; XEP-0313) and carbons (XEP-0280, since 0.10). [S] — [Prosody modules](https://prosody.im/doc/modules), [mod_mam](https://prosody.im/doc/modules/mod_mam)
- Memory reports are anecdotal and contested: one bug reports 4 GB+ with mod_mam on the *in-memory* storage backend on a busy server (maintainers dispute the measurement); another reports mod_mam/mod_muc_mam lagging on internal (file) storage. [S] — [Prosody issue 1278](https://issues.prosody.im/1278), [Prosody issue 1545](https://issues.prosody.im/1545)

**Spacebar (Discord-compatible)**
- Spacebar is a Discord backend re-implementation aiming for compatibility with existing Discord bots/clients; AGPL-3.0; README admits remaining incompatibilities. Activity signal: last commit ~36 days before a listing verified Jun 12 2026. [S] — [SpacebarChat/Server](https://github.com/SpacebarChat/Server), [opensourcealternatives listing](https://www.opensourcealternatives.to/item/spacebarchat)

### Inferences
- Number of stateful stores is the best single predictor of operational pain. Campfire and Ergo (one file/volume) have one-line backup and upgrade procedures. Zulip (Postgres + settings + uploads) needs a dedicated tool with strict same-version restore constraints. Stoat (MongoDB + object store + KV + broker) has a long list of dated manual migration notices.
- For the target (100-200 users, "simple to migrate, back up and maintain"), the Campfire/Ergo shape - one process, one embedded SQL database, one uploads directory, auto-migrate on boot with an automatic pre-upgrade backup - is the proven template. Ergo's `autoupgrade` (versioned schema, back up then upgrade on restart) is worth copying directly.
- Ergo's measured ~1K writes/sec SQLite ceiling is orders of magnitude above what 200 users generate, so SQLite is not a throughput risk at this scale.
- Campfire embedding Redis inside its container shows the cost of a framework that needs an external pub/sub: a Rust server can do fan-out in-process and drop that component entirely.
- A server-name-is-immutable constraint (Tuwunel) and "other forks cannot migrate" are warnings: design the data format so the instance URL can change and so a documented export/import exists from day one.

### Gaps
- No authoritative, measured RAM figure for Conduit/conduwuit/Tuwunel/Continuwuity at ~100-200 users; only secondary comparison tables that disagree with each other.
- No measured memory figure for Ergo; the manual gives none.
- Prosody/ejabberd per-user memory for a small deployment: nothing reliable found. ejabberd was not researched beyond name; Snikket's server packaging was not verified.
- Rocket.Chat upgrade pain (MongoDB major-version coupling) is widely reported in my background knowledge but I did not source it in this session.
- Campfire's license, its exact backup command and its job runner were not confirmed from the repo itself (README fetch did not show a license line; backup details are from secondary copies).
- I did not confirm the current maintenance status of original Conduit versus its forks, nor why conduwuit ended.

---

## 2. API and sync protocol design

### Takeaway
Three designs are worth studying closely. Zulip's "register a queue, get initial state + a cursor, then pull events with acks" is the most carefully reasoned and is transport-independent. Stoat's "REST for commands and history, one WebSocket that sends a `Ready` snapshot then typed events" is the simplest to implement. Matrix sliding sync shows where a sync API ends up once room lists get large, and how long it takes to get there (accepted into the spec only in July 2026).

### Cited Findings

**Zulip event queue**
- `POST /register` creates a per-client event queue and returns `queue_id` + `last_event_id`, optionally with the full initial state in the same response. The client then loops on `GET /events`, which blocks until an event is available. [F] — [Zulip events system](https://zulip.readthedocs.io/en/latest/subsystems/events-system.html)
- Acked delivery: event IDs are a per-queue counter; the server deletes events only once the client's next poll presents a `last_event_id` at or beyond them, so a dropped HTTP response loses nothing. [F] — [Zulip events system](https://zulip.readthedocs.io/en/latest/subsystems/events-system.html)
- Queues live in Tornado's memory (saved to disk and reloaded across restarts); they are garbage-collected after 10 minutes of client inactivity by default; a client with a dead queue gets an error and must re-register and refetch state. Heartbeats go out about every 45 s to survive NATs that kill idle connections at 60 s. [F] — [Zulip events system](https://zulip.readthedocs.io/en/latest/subsystems/events-system.html)
- Race-free initial state: (1) create the queue, (2) fetch state non-atomically (can take 100 ms+), (3) fetch events that arrived since queue creation, (4) apply them to the fetched state (`apply_events`). Tested by `verify_action`, which compares state-plus-applied-events against a fresh fetch and fails on any diff. Zulip notes `apply_events` is hard to get right because the races rarely show up in manual testing. [F] — [Zulip events system](https://zulip.readthedocs.io/en/latest/subsystems/events-system.html)
- Events are typed schema models (Pydantic); breaking event-format changes are gated behind `client_capabilities` flags so old clients keep the old shape. [F] — [Zulip events system](https://zulip.readthedocs.io/en/latest/subsystems/events-system.html)
- Stated hazards: the caller chooses the recipient list for each event - too broad leaks data, too narrow causes sync bugs; the queue server handles at least one request per message per client. [F] — [Zulip events system](https://zulip.readthedocs.io/en/latest/subsystems/events-system.html)
- Zulip chose long-polling because it "works everywhere", unlike WebSockets. [F] — [Zulip events system](https://zulip.readthedocs.io/en/latest/subsystems/events-system.html)
- Local echo: the client sends `queue_id` + `local_id` with `POST /messages`; the resulting `message` event carries `local_message_id` so the sending client reconciles its optimistic copy instead of duplicating it. [F] — [Zulip sending messages](https://zulip.readthedocs.io/en/latest/subsystems/sending-messages.html)

**Matrix /sync and sliding sync**
- MSC4186 (Simplified Sliding Sync) was accepted by the Spec Core Team in early July 2026; the extension MSCs were still in review at that point. [S] — [This Week in Matrix 2026-07-03](https://matrix.org/blog/2026/07/03/this-week-in-matrix-2026-07-03/)
- Simplified Sliding Sync removes server-determined room-list ordering; clients sort and paginate incrementally, so responsiveness holds regardless of room-list size. Claimed effect: no multi-minute logins, no long catch-up after weeks offline. The post gives no numbers. [F] — [Matrix 2.0 is here](https://matrix.org/blog/2024/10/29/matrix-2.0-is-here/)
- Element X requires a sliding-sync homeserver, and Element's docs list Matrix Authentication Service (MAS, OIDC) as a prerequisite for Element X support. [S] — [moving to native sliding sync](https://matrix.org/blog/2024/11/14/moving-to-native-sliding-sync/), [Element X status on EMS](https://docs.element.io/latest/element-cloud-documentation/element-x-status-on-ems-cloud/)
- Next-gen auth replaces Matrix's own login APIs with OpenID Connect via MAS, a separate service (to be embedded in Synapse "in the future"). [F] — [Matrix 2.0 is here](https://matrix.org/blog/2024/10/29/matrix-2.0-is-here/)
- Why Matrix is heavy: room state must be resolved across a federated event graph; joining a room means fetching, validating and storing its full state. [S] — [faster remote room joins](https://matrix.org/blog/2022/10/18/testing-faster-remote-room-joins/), [Synapse issue 8428](https://github.com/matrix-org/synapse/issues/8428)

**Stoat events protocol ("Bonfire")**
- WebSocket with `format` query parameter (`json` default, or `msgpack`), a `version` parameter (currently 1) and optional `token`; clients should ping every 10-30 s. [S] — [Stoat: establishing a connection](https://developers.stoat.chat/developers/events/establishing)
- Client -> server events are only: `Authenticate`, `BeginTyping`, `EndTyping`, `Ping`, `Subscribe` (presence subscription for a server: expires after 15 minutes, max 5 held, send only while focused). Everything else (sending, editing, history) is REST. [F] — [Stoat events protocol](https://developers.stoat.chat/developers/events/protocol)
- `Ready` carries a full snapshot: `users`, `servers`, `channels`, `members`, `emojis`, `user_settings`, `channel_unreads`, `notification_settings` and more. [F] — [Stoat events protocol](https://developers.stoat.chat/developers/events/protocol)
- Server -> client events are flat typed messages: `Message`, `MessageUpdate`, `MessageAppend`, `MessageDelete`, `MessageReact`, `MessageUnreact`, `MessageRemoveReaction`, `ChannelCreate/Update/Delete`, `ChannelGroupJoin/Leave`, `ChannelStartTyping/StopTyping`, `ChannelAck`, server/member/role events, `UserUpdate`, `UserRelationship`, `EmojiCreate/Update/Delete`, plus `Bulk` (batched events), `Pong`, `Error`, `Logout`. [F] — [Stoat events protocol](https://developers.stoat.chat/developers/events/protocol)
- The protocol page says the project should adopt AsyncAPI to document the protocol properly - i.e. it is currently hand-documented. [S] — [Stoat events protocol](https://developers.stoat.chat/developers/events/protocol)

**IRCv3 CHATHISTORY**
- Still a work-in-progress draft (`draft/chathistory`), which "may have major incompatible changes without warning". Requires `batch`, `server-time` and `message-tags` for full support. [F] — [IRCv3 chathistory](https://ircv3.net/specs/extensions/chathistory)
- Subcommands `BEFORE`, `AFTER`, `LATEST`, `AROUND`, `BETWEEN` (anchored on `timestamp=` or `msgid=`), plus `TARGETS` (list conversations with activity in a time window, ordered by latest message). Replies arrive as a `chathistory` batch; an empty batch means nothing to send; the server advertises a max page size via `CHATHISTORY=<n>`. [F] — [IRCv3 chathistory](https://ircv3.net/specs/extensions/chathistory)
- Implementations listed: servers/bouncers Ergo, UnrealIRCd, soju, briskd, Matrix2051; clients Halloy, gamja, Goguma, senpai, Kiwi IRC and others. [F] — [IRCv3 chathistory](https://ircv3.net/specs/extensions/chathistory)
- Ergo layers account-based multiclient on top: several connections share a nick via SASL; "always-on" keeps the user present with no connections; per-device IDs (`alice@phone`) let the server replay only what that device missed. [F] — [Ergo MANUAL](https://raw.githubusercontent.com/ergochat/ergo/master/docs/MANUAL.md)

**XMPP**
- XEP-0357 defines how a server hands push payloads to an app server but explicitly does not define *when* to push or what to include; Prosody notes that Siskin and Snikket iOS need extra extensions not defined in any standard XEP. [S] — [XEP-0357](https://xmpp.org/extensions/xep-0357.html), [Prosody mod_cloud_notify](https://prosody.im/doc/modules/mod_cloud_notify)

### Inferences
- Recommended shape for the new server: Stoat's split (REST for all commands and history; one WebSocket carrying typed server -> client events) plus Zulip's correctness machinery (a monotonically increasing per-connection or per-user event cursor, explicit resume from `last_event_id`, a hard "your cursor is too old, resnapshot" error path, and a snapshot that is made race-free by opening the event stream *before* reading state).
- Zulip's `verify_action` test pattern (snapshot + applied events must equal fresh snapshot) is directly portable to a Rust test suite and is the highest-value test idea found in this research: it mechanically catches the class of bug Zulip says manual testing misses.
- Zulip's `local_id` echo-reconciliation is equivalent to a client-generated idempotency key/nonce; make it a required field on message send so retries on flaky mobile networks cannot duplicate messages.
- At 100-200 users a full `Ready`-style snapshot (all channels, members, unread state) is small; the sliding-sync problem (huge room lists) does not arise. Do not build windowed room-list sync for v1, but do keep message history out of the snapshot and paginate it with CHATHISTORY-style anchored queries (`before`/`after`/`around` an ID, with a server-enforced limit) - that vocabulary is well-proven.
- Zulip's "caller chooses the recipient list" hazard argues for a single central authorization/fan-out function in the server, with tests asserting that no event reaches a non-member.
- Stoat's `Bulk` event and msgpack option are cheap optimisations to defer; JSON first.
- Version/capability negotiation should exist from v1 (Zulip `client_capabilities`, Stoat `version=`), because mobile apps in the field cannot be force-upgraded.

### Gaps
- I did not open the Matrix C-S spec `/sync` section or MSC4186 text; details of sliding-sync request/response shape are not documented here.
- No before/after performance numbers for sliding sync were found in the primary post.
- Campfire's real-time path (ActionCable/Turbo Streams over the embedded Redis) is inferred from the Procfile and Dockerfile; I did not read its channel code.
- Stoat REST API details (history pagination, ack endpoint) were not fetched.
- XMPP MAM (XEP-0313) and carbons (XEP-0280) protocol mechanics were not read in this session.
- Rocket.Chat's DDP/realtime API was not researched.

---

## 3. Threading models compared and user reception

### Takeaway
Zulip's mandatory topics are the most praised and the most polarising model: teams that adopt the discipline love it, teams that do not find it confusing. Matrix bolted threads onto a linear-timeline protocol and paid for it in read-receipt and unread-count complexity. The evidence favours deciding the threading model *before* designing unread tracking, because the two are inseparable.

### Cited Findings
- Favourable HN views of Zulip: topics force a short title and give each conversation a subchannel-like view; Slack threads are hard to enforce and hard to parse. [S] — [HN 17622707](https://news.ycombinator.com/item?id=17622707)
- Unfavourable views: an HN commenter reported their "entire team hates" topics and that important posts got missed; some teams dump everything into one topic. [S] — [HN 22833982](https://news.ycombinator.com/item?id=22833982)
- A LessWrong write-up of a team trial found notifications unreliable, the mobile app janky and threads confusing, concluding Zulip works well only if every member is on board with the model. [S] — [LessWrong post](https://lesswrong.com/posts/R8fADFuJeYo7QxTtH)
- Changelog publicly moved its community from Slack to Zulip. [S] — [changelog.com post](https://changelog.com/posts/our-slack-is-dead-long-live-zulip)
- Matrix threads (MSC3440, `m.thread` relations) shipped in spec v1.4. [S] — [Matrix v1.4 release](https://matrix.org/blog/2022/09/29/matrix-v-1-4-release/)
- MSC3773: because the unread count ignored threads, a client could not split unread counts per thread "without iterating over every missing message"; the existing receipt infrastructure "assumes that a room's timeline is linear, which is no longer true". [S] — [MSC3773](https://git.sudo.is/matrix/matrix-doc/src/branch/main/proposals/3773-notifications-for-threads.md)
- MSC3771 (threaded read receipts) deliberately accepts false-positive unreads to avoid missed notifications. [S] — [MSC3771](https://git.sudo.is/matrix/matrix-doc/src/branch/erikj/sss/proposals/3771-read-receipts-for-threads.md)
- MSC4102 notes some clients, e.g. Element X, do not handle threads and ignore receipts with a non-main `thread_id`. [S] — [MSC4102](https://git.sudo.is/matrix/matrix-doc/src/branch/kegan/fix-threaded-read-receipts/proposals/4102-unthreaded-read-receipts.md)
- Campfire's feature list (rooms, DMs, attachments, search, @mentions, custom emoji) contains no threads. [F] — [once-campfire README](https://raw.githubusercontent.com/basecamp/once-campfire/main/README.md)
- Stoat's event list has no thread events; messages, reactions and channels only. [F] — [Stoat events protocol](https://developers.stoat.chat/developers/events/protocol)

### Inferences
- The user's v1 list says "threads", and the product reference is Mattermost/Slack, so the expected model is Slack-style reply threads hanging off a root message, not Zulip topics. The Matrix experience says: model the thread as a first-class read-state scope from day one (per-user read marker per channel *and* per followed thread), rather than retrofitting.
- Keep threads one level deep (root + flat replies). None of the surveyed systems does nested threads, and every one that added threading late had unread bugs.
- Zulip's lesson that is transferable without adopting topics: a conversation needs a stable, addressable identity so it can be muted, followed, linked and marked read as a unit.
- The user-reception evidence is thin and anecdotal (a handful of HN comments and one blog post); it supports "polarising" but not any quantitative claim.

### Gaps
- No systematic user research comparing threading models was found; all reception evidence is anecdotal and several years old.
- I did not verify the HN/LessWrong quotes by opening the threads.
- Mattermost's Collapsed Reply Threads and Slack's model were out of my assigned scope and are not covered.
- Rocket.Chat threads/discussions were not researched.

---

## 4. Unread tracking, search, file storage, and push notifications

### Takeaway
Push is the hard constraint for a self-hosted server with native iOS/Android apps: every surveyed project solves it with a *vendor-operated relay* because the APNs/FCM credentials are bound to the published app, and each relay comes with a limit or a fee (Zulip: paid above 10 users; Rocket.Chat: 10,000 pushes/month on Community). Search and unread tracking, by contrast, are solved problems at this scale with the primary database alone.

### Cited Findings

**Push notifications**
- Zulip states the reason plainly: Apple's and Google's models do not let a self-hosted server send directly, because a store-published app has a server-specific secret compiled in and cannot accept pushes from many untrusted servers; hence a central bouncer that relays to APNs/FCM. [F] — [Zulip mobile push](https://zulip.readthedocs.io/en/latest/production/mobile-push-notifications.html)
- Zulip's bouncer is free only up to 10 users; larger organisations need a paid plan or a Community-plan exemption. Default rate limit 1000 requests/minute. [F] — [Zulip mobile push](https://zulip.readthedocs.io/en/latest/production/mobile-push-notifications.html)
- Zulip Server 12.0+ end-to-end encrypts push payloads: per-device symmetric key shared between server and app (libsodium `crypto_secretbox_easy`; registration via `crypto_box_seal`), rotated about every 30 days. The bouncer sees only an opaque device token, a `push_key_id`, the ciphertext and priority. Timing and size remain visible. [F] — [Zulip mobile push](https://zulip.readthedocs.io/en/latest/production/mobile-push-notifications.html)
- Matrix: the homeserver never talks to APNs/FCM. It POSTs to `/_matrix/push/v1/notify` on a push gateway that the spec's diagram places with the *app developer*. Payload has event fields, `counts.unread`, a `devices` array (`app_id`, `pushkey`) and `prio` high/low. With `format: event_id_only` only `event_id`, `room_id`, counts and devices are sent. The gateway returns `rejected` pushkeys, which the homeserver must delete; retries use exponential backoff and are deduplicated by `event_id`. [F] — [Matrix Push Gateway API](https://spec.matrix.org/latest/push-gateway-api/)
- Mattermost: using your own push proxy (MPNS) requires custom-built, self-signed iOS/Android apps with your own APNs `.p8` key and Firebase service account; the proxy needs ~1 GB RAM. [F] — [Mattermost push service](https://docs.mattermost.com/developers/contribute/more-info/mobile/push-notifications/service), [Host your own push proxy](https://docs.mattermost.com/deployment-guide/mobile/host-your-own-push-proxy-service.html)
- Mattermost ID-only push (Enterprise): the notification carries only a message ID and the app fetches content from the server on receipt, so APNs/FCM never see content; slightly slower. [F] — [Host your own push proxy](https://docs.mattermost.com/deployment-guide/mobile/host-your-own-push-proxy-service.html)
- Stoat: iOS and Android notifications on a self-hosted instance require the admin's own Apple and Google developer accounts; and "most official clients do not support self-hosted instances" - the web client as a PWA is the suggested mobile path. [F] — [stoatchat/self-hosted README](https://raw.githubusercontent.com/stoatchat/self-hosted/main/README.md)
- Campfire uses Web Push only (it has no native apps in the README's feature list). [F] — [once-campfire README](https://raw.githubusercontent.com/basecamp/once-campfire/main/README.md)
- Ergo: experimental `draft/webpush`, off by default. The server POSTs to a user-chosen endpoint (internal addresses blocked), content encrypted per RFC 8291; leaks arrival metadata to the push provider; requires always-on and a supporting client. [F] — [Ergo MANUAL](https://raw.githubusercontent.com/ergochat/ergo/master/docs/MANUAL.md)
- UnifiedPush does not work on iOS; iOS background limits make instant push impossible without a central server. Self-hosted ntfy gets iOS delivery by forwarding a `poll_request` through ntfy.sh's APNs relay, after which the app fetches the body from the self-hosted server (support added in ntfy 1.24.0). [S] — [etke.cc ntfy guide](https://etke.cc/help/extras/ntfy/), [ntfy releases](https://github.com/binwiederhier/ntfy/releases?page=3)
- Snikket's iOS app registers an Apple device token with a Snikket-operated push service, which also stores the originating server domain. [S] — [Snikket app privacy](https://snikket.org/app/privacy)

**Unread tracking**
- Zulip stores one `UserMessage(message_id, user_id, flags)` row per recipient per message; `flags` is 32 bits including read and starred. Cost: N row writes per message to N recipients; before mitigation this added "about 1 second per 2000 users subscribed". Mitigation is "soft deactivation": users idle for a few weeks get no rows until they return, when rows are backfilled (possibly "100,000s" at once). [F] — [Zulip sending messages](https://zulip.readthedocs.io/en/latest/subsystems/sending-messages.html)
- Stoat sends `channel_unreads` in `Ready` and a `ChannelAck` event when a channel is acknowledged up to a message ID - i.e. a per-(user, channel) high-water mark, not per-message flags. [F] — [Stoat events protocol](https://developers.stoat.chat/developers/events/protocol)
- Matrix's per-room single receipt broke down once threads existed (see section 3). [S] — [MSC3773](https://git.sudo.is/matrix/matrix-doc/src/branch/main/proposals/3773-notifications-for-threads.md)

**Search**
- Zulip uses PostgreSQL built-in full-text search with a custom English stop-word list; it supports one language at a time. Indexing is asynchronous, done after delivery by a separate `process_fts_updates` process. PGroonga is an optional, still "experimental" backend for all languages incl. Japanese/Chinese; enabling it runs a migration during which users cannot send messages. [F] — [Zulip full-text search](https://zulip.readthedocs.io/en/latest/subsystems/full-text-search.html)
- Campfire search uses SQLite FTS5 with no external search service, kept current via Active Record callbacks. [S] — [openapps.pro Campfire listing](https://openapps.pro/apps/campfire), [docsearch copy of Campfire docs](https://docsearch.algolia.com/mcp/docs/repo/basecamp/once-campfire)

**Files and images**
- Campfire: uploads on the same local volume as the SQLite DB; image has libvips and ffmpeg for previews. [F] — [once-campfire Dockerfile](https://raw.githubusercontent.com/basecamp/once-campfire/main/Dockerfile); [S] — [Railway Campfire template](https://railway.com/deploy/campfire-chat)
- Zulip: local uploads directory (included in backups) or S3 (not included in backups). [F] — [Zulip backups/export](https://zulip.readthedocs.io/en/latest/production/export-and-import.html)
- Stoat: dedicated file server (Autumn) on MinIO/S3, plus a separate metadata/image proxy service. [F] — [stoatchat/self-hosted README](https://raw.githubusercontent.com/stoatchat/self-hosted/main/README.md)

### Inferences
- **Push is a product decision, not just a technical one.** For native iOS/Android apps distributed through the stores, someone must hold APNs/FCM credentials for that app bundle. Options, in order of fit for a single 100-200 user deployment:
  1. The project owner publishes the apps and embeds APNs/FCM sending in the Rust server (or a tiny sidecar) using their own Apple/Google developer accounts. Simplest when there is exactly one deployment; this is Mattermost's "build your own apps" path without the proxy.
  2. If the server is ever meant to be self-hosted by *others* using store apps, a relay is unavoidable. Design the server -> relay hop now, modelled on Matrix's gateway API (device list, rejected-token feedback, dedupe by event ID) with Zulip-style E2EE payloads or Mattermost-style ID-only payloads so the relay is content-blind.
  3. Web Push (VAPID) for the web client/PWA needs no vendor account and is what Campfire and Ergo use; on Android, UnifiedPush/ntfy is an optional de-Googled path; on iOS there is no relay-free option.
- Design the push payload as "wake-up + IDs, fetch content from the server" from v1: it serves privacy, keeps payloads under platform size limits, and makes the same code work through any relay.
- **Unreads:** at 200 users a per-(user, channel) and per-(user, thread) last-read marker plus a mention counter is sufficient and far cheaper than Zulip's per-recipient-per-message rows. Zulip's model buys arbitrary per-message state (starred, mentioned, mark-unread-from-here) at a write-amplification cost that needed "soft deactivation" to tame; that machinery is unnecessary at this size, but note that "mark as unread from here" then becomes "move the marker back".
- **Search:** SQLite FTS5 (Campfire) or PostgreSQL FTS (Zulip) inside the primary database is the right v1 choice; no surveyed small system runs a separate search engine. Zulip's single-language limitation is the known weakness - decide the tokenizer early if non-English/CJK content matters. Zulip indexes asynchronously; with FTS5 in the same transaction at 200 users, synchronous indexing is simpler and likely fine (verify with a benchmark).
- **Files:** store on local disk beside the database by default so one directory is the whole backup; make S3 optional. Note Zulip's backup tool silently excludes S3 uploads - a trap to avoid or loudly document.

### Gaps
- Mattermost's hosted relays (TPNS/HPNS), their limits and plan requirements were not found on the two pages fetched; not verified in this session.
- Matrix Sygnal (the reference push gateway) was not researched directly.
- Whether a self-hosted Snikket/Prosody can use Snikket's push service for the store iOS app, and under what terms, was not confirmed.
- The reported Rocket.Chat Starter-plan push-limit bug is a single forum report, unverified: [forum thread](https://forums.rocket.chat/t/starter-version-push-notification-limit-error/21929).
- Matrix server-side search limits (e.g. no search in encrypted rooms, backend differences across homeservers) were not sourced in this session.
- How Zulip computes and ships `unread_msgs` in `/register` was not on the page fetched.
- An unverified secondary report claims an iOS 26.2+ regression in ntfy notification sound; not checked against the ntfy issue tracker.

---

## 5. Known complaints: resource use, complexity, sync slowness, mobile client quality

### Takeaway
Complaints cluster by architecture: federated/DAG systems draw resource and sync-speed complaints; multi-service stacks draw upgrade and operations complaints; and nearly every self-hosted project draws mobile complaints, usually rooted in push delivery or in official apps that do not support self-hosted servers at all.

### Cited Findings
- Matrix/Synapse: joining large rooms slow and memory-hungry; guidance for small servers is to lower cache factors, cap memory, run state compression and avoid large public rooms. [S] — [selfhosting.sh Synapse memory](https://selfhosting.sh/troubleshooting/matrix-synapse-memory/), [Synapse on single-board computers](https://git.sudo.is/matrix/synapse/src/branch/develop/docs/other/running_synapse_on_single_board_computers.md)
- Matrix sync v2: the project's own description of the pre-sliding-sync experience is waiting "minutes to login" and long syncs after time offline. [F] — [Matrix 2.0 is here](https://matrix.org/blog/2024/10/29/matrix-2.0-is-here/)
- Matrix moving parts: the best mobile client (Element X) needs sliding sync and, per Element docs, MAS - a second service beside the homeserver. [S] — [Element X status on EMS](https://docs.element.io/latest/element-cloud-documentation/element-x-status-on-ems-cloud/), [matrix-docker-ansible-deploy issue 3108](https://github.com/spantaleev/matrix-docker-ansible-deploy/issues/3108)
- Matrix threads and unread counts: acknowledged flakiness and deliberate false-positive unreads. [S] — [MSC3773](https://git.sudo.is/matrix/matrix-doc/src/branch/main/proposals/3773-notifications-for-threads.md), [MSC3771](https://git.sudo.is/matrix/matrix-doc/src/branch/erikj/sss/proposals/3771-read-receipts-for-threads.md)
- Zulip: a trial team reported unreliable notifications, a "janky" mobile app and a confusing thread model. [S] — [LessWrong post](https://lesswrong.com/posts/R8fADFuJeYo7QxTtH)
- Zulip: mobile push for more than 10 users on a self-hosted server costs money or needs an exemption. [F] — [Zulip mobile push](https://zulip.readthedocs.io/en/latest/production/mobile-push-notifications.html)
- Stoat: most official clients do not support self-hosted instances; frequent manual migration steps. [F] — [stoatchat/self-hosted README](https://raw.githubusercontent.com/stoatchat/self-hosted/main/README.md)
- Rocket.Chat: 8 GiB combined minimum RAM for the smallest tier; push quota of 10,000/month and 200 concurrent users on Community. [F] — [Rocket.Chat system requirements](https://docs.rocket.chat/docs/system-requirements); [S] — [Rocket.Chat fair use](https://www.rocket.chat/contact-sales-fair-use)
- Rocket.Chat forum history shows repeated community friction over the push gateway registration requirement and limits. [S] — [forum: registration requirement](https://forums.rocket.chat/t/update-on-registration-requirement-to-utilize-push-gateway/7733), [forum: final update](https://forums.rocket.chat/t/final-update-on-registration-requirement-to-utilize-push-gateway/8951)
- XMPP: push triggers are unspecified by XEP-0357, and iOS clients need non-standard server extensions. [S] — [XEP-0357](https://xmpp.org/extensions/xep-0357.html), [Prosody mod_cloud_notify](https://prosody.im/doc/modules/mod_cloud_notify)
- IRCv3: chathistory is still a draft that may change incompatibly; Ergo's push is experimental and off by default. [F] — [IRCv3 chathistory](https://ircv3.net/specs/extensions/chathistory), [Ergo MANUAL](https://raw.githubusercontent.com/ergochat/ergo/master/docs/MANUAL.md)
- Rust Matrix homeserver ecosystem is fragmented into forks with one-way or unsupported migrations between them. [F] — [Tuwunel repo](https://github.com/matrix-construct/tuwunel)

### Inferences
- The recurring mobile complaint ("notifications unreliable") is a push-architecture problem more than an app-quality problem. Budget push delivery, and automated end-to-end tests of it, as a first-class v1 workstream.
- "Minutes to log in" is what an unbounded initial sync produces. Even at 200 users, enforce a performance budget on the initial snapshot (e.g. measured p95 time and payload size in CI) so it cannot regress silently.
- Fork fragmentation among Rust Matrix servers indicates that the Matrix server surface is large enough that small teams struggle to keep up - a signal against adopting it for a "small tight server".

### Gaps
- No quantified sync-latency benchmarks for any system were found.
- Mobile app quality evidence is anecdotal; I did not survey app-store ratings or issue trackers.
- No complaints specific to Campfire or Ergo in production were found (which may reflect small user bases rather than absence of problems).

---

## 6. What small-footprint servers prove about minimum viable resource use

### Takeaway
A complete team chat (rooms, DMs, attachments with previews, search, mentions, web push) demonstrably runs in ~320-540 MB on one core in *Ruby on Rails* with SQLite. A Rust server with in-process pub/sub should come in well under that; a target of tens of MB idle is plausible but not directly proven by any source found.

### Cited Findings
- Campfire (Rails + SQLite + embedded Redis): 1 core, ~320 MB idle to ~540 MB active, "up to 2,000" simultaneous people; "1 CPU core and 512MB of RAM are enough". [F] — [once-campfire README](https://raw.githubusercontent.com/basecamp/once-campfire/main/README.md)
- Campfire's README includes a benchmark table comparing the Rails implementation with ports in other stacks (Django, Laravel, Express, Elixir, Go, Rust, C); the Rails room page served 4,101 requests/sec on four cores with 16 concurrent clients. [F] — [once-campfire README](https://raw.githubusercontent.com/basecamp/once-campfire/main/README.md)
- Ergo (Go, embedded DB): designed for 10,000 clients / 2,000 per channel on one instance; SQLite history write ceiling ~1K events/sec. [F] — [Ergo MANUAL](https://raw.githubusercontent.com/ergochat/ergo/master/docs/MANUAL.md)
- Conduit-family Rust Matrix servers: 20-200 MB idle per secondary sources, against 300 MB-1 GB for Synapse. [S] — [matrixdocs server comparison](https://matrixdocs.github.io/docs/servers/comparison), [selfhosting.sh Conduit vs Synapse](https://selfhosting.sh/compare/conduit-vs-synapse/)
- Counter-examples at the same user scale: Zulip 4-8 GB for 100+ users; Rocket.Chat 4 GiB + 4 GiB; Stoat 2 GB minimum. [F] — [Zulip requirements](https://zulip.readthedocs.io/en/latest/production/requirements.html), [Rocket.Chat system requirements](https://docs.rocket.chat/docs/system-requirements), [stoatchat/self-hosted README](https://raw.githubusercontent.com/stoatchat/self-hosted/main/README.md)

### Inferences
- A defensible v1 resource budget for 200 users: one process, under ~100-150 MB RSS steady state, on 1 vCPU / 512 MB-1 GB including OS headroom. Campfire's Rails figure is an upper bound to beat, not a target.
- Image processing (thumbnails; Campfire pulls in libvips and ffmpeg) will be the peak-memory event, not chat fan-out. Bound it (size limits, a small worker pool, streaming decode) and include it in memory tests.
- The numbers above are vendor-stated or secondary; the new project should publish its own measured figures from a reproducible load test, which would itself be a differentiator given how little hard data exists.

### Gaps
- No independent load-test report for Campfire, Ergo or the Rust Matrix servers was found; all figures are self-reported or from comparison blogs.
- The methodology behind Campfire's "simultaneous people" figures was not examined.
- I could not see the Rust-port numbers in Campfire's benchmark table, only that the table exists.

---

## 7. Build vs reuse: would implementing an existing protocol yield usable clients, and at what cost?

### Takeaway
No existing open protocol delivers good web + iOS + Android clients *with* the full v1 feature set (threads, reactions, search, images, reliable mobile push) at a server complexity compatible with "small and tight". Matrix has the best clients but the heaviest server contract; IRCv3 and XMPP have light servers but draft-status or non-standard pieces exactly where v1 needs them (history, push, threads). Verdict: build a purpose-designed API, borrow designs liberally, and keep reuse as an optional bridge/gateway later. (Mattermost API compatibility was not evaluated here - see Gaps.)

### Cited Findings

**Matrix C-S API subset**
- The modern clients (Element X) require Simplified Sliding Sync and, per Element docs, OIDC auth through MAS. [S] — [moving to native sliding sync](https://matrix.org/blog/2024/11/14/moving-to-native-sliding-sync/), [Element X status on EMS](https://docs.element.io/latest/element-cloud-documentation/element-x-status-on-ems-cloud/)
- Sliding sync core was accepted only in July 2026 with extension MSCs still in review - the client contract is still moving. [S] — [This Week in Matrix 2026-07-03](https://matrix.org/blog/2026/07/03/this-week-in-matrix-2026-07-03/)
- Push for store apps goes through a gateway run by the *app developer*, so a third-party client's notifications depend on that vendor's gateway. [F] — [Matrix Push Gateway API](https://spec.matrix.org/latest/push-gateway-api/)
- Element X does not handle threads (per MSC4102 text). [S] — [MSC4102](https://git.sudo.is/matrix/matrix-doc/src/branch/kegan/fix-threaded-read-receipts/proposals/4102-unthreaded-read-receipts.md)
- Even dedicated Rust homeserver teams describe coverage as "all but the most niche uses" and have splintered into several forks. [F] — [Tuwunel repo](https://github.com/matrix-construct/tuwunel)

**IRCv3**
- History (`draft/chathistory`) is an unstable draft; capable clients exist (Halloy, gamja, Goguma, senpai, Kiwi IRC) and servers (Ergo, soju, UnrealIRCd). [F] — [IRCv3 chathistory](https://ircv3.net/specs/extensions/chathistory)
- Push is experimental web push requiring always-on accounts and a supporting client. [F] — [Ergo MANUAL](https://raw.githubusercontent.com/ergochat/ergo/master/docs/MANUAL.md)
- A Goguma issue reports some messages not appearing on history refresh. [S] — [goguma issue 350](https://codeberg.org/emersion/goguma/issues/350)

**XMPP**
- Server building blocks exist and are marked complete in Prosody (MAM XEP-0313, carbons XEP-0280), but push behaviour is under-specified and iOS clients rely on non-standard extensions. [S] — [xmpp.org Prosody page](https://xmpp.org/software/prosody-im), [Prosody mod_cloud_notify](https://prosody.im/doc/modules/mod_cloud_notify), [XEP-0357](https://xmpp.org/extensions/xep-0357.html)
- Snikket's iOS app is focused on working with Snikket servers and uses a Snikket-operated push service. [S] — [Snikket iOS release](https://snikket.org/blog/snikket-ios-public-release/), [Snikket app privacy](https://snikket.org/app/privacy)

**Discord-compatible (Spacebar)**
- Spacebar re-implements Discord's backend for compatibility with existing clients and bots, and acknowledges remaining incompatibilities. [S] — [SpacebarChat/Server](https://github.com/SpacebarChat/Server)

**Own-protocol projects and their client situation**
- Stoat, with its own protocol and an organisation behind it, still says most official clients do not support self-hosted instances. [F] — [stoatchat/self-hosted README](https://raw.githubusercontent.com/stoatchat/self-hosted/main/README.md)
- Campfire ships no native apps; mobile is the web app with Web Push. [F] — [once-campfire README](https://raw.githubusercontent.com/basecamp/once-campfire/main/README.md)

### Inferences
- **Matrix subset: reject for v1.** To get Element X working you must implement sliding sync, the event/room-state model, the media API, push rules plus the gateway protocol, and OIDC auth; you then inherit clients that lack threads and whose push depends on a third party's gateway. The cost is most of a homeserver, the benefit is clients that do not match the v1 feature list. Skipping federation removes state resolution but not the client-facing surface.
- **IRCv3: reject as the primary protocol; consider as a later optional gateway.** The server side is small, but threads, reactions, images, search and unread sync have no stable standard, and no mainstream-quality iOS client with reliable push was identified. An IRC gateway onto the native model would be a cheap power-user feature later.
- **XMPP: reject.** Comparable gaps to IRC for a Slack-like product (threads, reactions UX, workspace-style channels), with the added burden of XML stream handling and a fragmented XEP matrix; push on iOS is non-standard.
- **Discord API clone: reject.** Compatibility with a proprietary, moving API and proprietary clients is a permanent chase and a legal/ToS grey area.
- **What to reuse instead (designs, not protocols):** Zulip's register/cursor/ack semantics and `apply_events` test pattern; Stoat's REST + typed-WebSocket split and `Ready` snapshot; CHATHISTORY's anchored pagination vocabulary; Matrix's gateway feedback loop (rejected tokens, dedupe) and Zulip's encrypted or Mattermost's ID-only payloads for push; Campfire's single-volume packaging; Ergo's versioned-DB auto-upgrade-with-backup.
- **Hidden cost of building:** three clients must be written and maintained, and push infrastructure must be owned. The Campfire/Stoat evidence suggests a strong web client that is a good PWA is the pragmatic first mobile deliverable, with native iOS/Android following; since v1 explicitly requires iOS and Android, a shared client core (one API/sync library reused across platforms) is worth evaluating in the client-architecture research.

### Gaps
- **Mattermost API compatibility** (reusing Mattermost's official web/mobile clients against a new server) was named in the question but is not evaluated here: I gathered no evidence on the size of the API surface the Mattermost clients require, licensing of the clients, or push-proxy implications beyond the two push pages cited in section 4. This is likely the most consequential reuse option and should be covered by whichever researcher owns Mattermost.
- Maturity and quality of XMPP mobile clients (Conversations, Monal, Siskin) and of IRC mobile clients (Goguma) in 2026: my search returned nothing usable; no claim made.
- Third-party Matrix mobile clients other than Element X (e.g. FluffyChat, SchildiChat) were not assessed.
- I did not find any project that successfully ships "Matrix C-S subset without federation" as a small team-chat product; absence of evidence only.
- Other newer small self-hosted chat projects (Rust/Go single-binary servers beyond those named) were not found in the searches run; the survey of "notable newer projects" is incomplete.
