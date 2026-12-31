# Threat model

- **Status:** Draft 1, 2026-12-31. Nothing here is built yet: every defence is a
  plan, and several come from ADRs that are still proposed.
- **Use:** says who we defend against, how far, and which risks we accept. ADRs
  and pull requests are checked against it (PROCESS §3).
- Likelihood and impact are judgements, not measurements.

## 1. What we safeguard against

Two promises. Breaking either one is a security bug.

1. **Someone who is not signed in cannot get data out of the server over the
   network.**
2. **A signed-in user cannot read direct messages between other users.** This
   promise does not cover admins or whoever runs the server.

Everything else in this file is best effort: we build the defences listed, but
do not promise the result.

- Group messages and private channels use the same access checks as direct
  messages (S-2).
- S-8 still applies: the product gives admins no way to read conversations they
  are not in. It is a product rule, not a promise that a determined admin
  cannot.

## 2. What we are protecting

The planned installation is one server for a group of friends, up to 200 users,
probably on a rented VPS, run by one person in their spare time. It is a small
target: automated scanning, stolen accounts and operator mistakes are far more
likely than a skilled attacker who wants this server in particular.

| Asset | Why it matters | Where it is |
|---|---|---|
| Private messages and files | Harm to real people if they leak | Database, backups, client caches, exports |
| Accounts and sessions | Reading and writing as someone else | Database (session tokens as hashes), browser cookie, phone |
| Operator credentials | Email password, push keys, hosting, domain, forge | Server configuration, operator's own accounts |
| The software itself | A changed server or client can read everything | Forge, CI, release files, npm and Rust packages |
| Who talks to whom, and when | Sensitive even without content | Database, logs, push services, network |
| Message history and availability | Loss hurts more than an outage | Database, backups |

## 3. Trust boundaries

```text
browser / app ──TLS──► reverse proxy ──plain HTTP──► server ──► data directory ──► backups
                                                       │  ▲
                              email, Apple, Google ◄───┘  └── admin socket ◄── operator
```

| We trust | With what |
|---|---|
| The operator, and root on the server | Everything. Users must know this (S-8) |
| The hosting provider | Everything on a running server. No design without end-to-end encryption changes that |
| The reverse proxy | All traffic in plain text, and the client's address |
| Certificate authorities, DNS and the domain registrar | That our domain leads to our server |
| The user's browser, phone and passkey provider | That user's account and the messages they can see |
| Forge, CI and packages | The code, until release signing is decided |

**Not trusted:** anything sent by a client, members included; the email and push
services, beyond delivering; any other network peer.

## 4. Attackers

| Attacker | Can | Likelihood |
|---|---|---|
| A1. Outsider on the internet | Reach the public routes, scan, flood | Certain |
| A2. Someone with a user's mailbox, unlocked device or synced passkeys | Act as that user | Likely over time |
| A3. Malicious or curious member | Send any request with a valid session; run a modified client | Possible |
| A4. Someone with a copy of a disk, snapshot or backup | Read it offline | Possible; backups most, because they leave the server |
| A5. Supply-chain attacker | Publish a bad package, or take over a forge account | Possible; affects many projects at once |
| A6. Network observer | Record or change traffic | Possible on shared Wi-Fi |
| A7. Admin who oversteps | Use admin rights to read private conversations | Unlikely |

## 5. Threats and defences

A1 is promise 1 and TM-12 is promise 2; the rest is best effort.

Impact: **high** = private content of many users, or control of the server;
**medium** = one user or an outage; **low** = metadata or annoyance.

### A1. Outsider (promise 1)

| ID | Threat | Impact | Defence | What remains |
|---|---|---|---|---|
| TM-1 | A missing access check exposes data | High | Deny by default; a route without a rule does not compile; short public list (S-2, S-17) | A rule that is present but wrong: tests and review |
| TM-2 | Memory-safety or parser bug before sign-in | High | No `unsafe`, few C parts, size limits, fuzzing, sandbox (S-3, S-16, S-18, S-19) | Bugs in the proxy and in C dependencies |
| TM-3 | Server's plain HTTP port reachable from the internet | High | Listens on localhost by default; refuses unknown peers (S-1, ADR 0007) | Operator overrides |
| TM-4 | Guessing accounts or links | Medium | Passkeys only, 256-bit single-use links, uniform errors, rate limits (F-AUTH-2, S-4, S-11) | None known |
| TM-5 | Leaked or forwarded invite | Medium | Invites expire, 7 days proposed (ADR 0005) | Whoever opens it first joins and can read every public channel |
| TM-6 | Flood | Medium | Connection and rate limits (S-4) | A large flood takes the server down; the host must handle it |
| TM-7 | Domain or DNS account taken over | High | Passkeys do not help: the attacker controls the real origin | Operator must protect the registrar and DNS accounts |

### A2. Stolen mailbox, device or passkeys

| ID | Threat | Impact | Defence | What remains |
|---|---|---|---|---|
| TM-8 | Mailbox used for account recovery | Medium | Links only enrol; 24-hour hold; user and owners are told and can deny (ADR 0005) | Nobody notices for 24 hours |
| TM-9 | Stolen, unlocked phone or shared browser | Medium | Revocable sessions, expiry, fresh passkey check for sensitive changes, cache cleared on sign-out (S-9, ADR 0005, 0009) | Everything already on the device; the session until revoked |
| TM-10 | Stolen passkey-sync account | Medium | Users can see and revoke sessions (F-AUTH-3) | Immediate access |
| TM-11 | The stolen account is an owner's | High | Fresh passkey check; owners are told of recoveries (ADR 0005) | Can invite, remove and delete, but not read private conversations |

### A3. Member

| ID | Threat | Impact | Defence | What remains |
|---|---|---|---|---|
| TM-12 | **Promise 2:** reads a conversation they are not in, by API, search, events, files or push | High | Membership checked on every request and event; tested for every role (S-2, F-FILE-5, F-SRCH-1) | As TM-1 |
| TM-13 | Script in a message, name or file runs for others | High | Fixed markup tree, strict browser policy, files never run as pages (S-3, S-12) | Browser bugs |
| TM-14 | Message or image that crashes the server or every reader's client | Medium | Size, depth and time limits; client skips bad input (S-3, ADR 0009) | A skipped message is unreadable until a fix |
| TM-15 | Fills the disk or floods channels | Medium | Rate limits, file size limit (S-4, F-FILE-6) | No storage quota until the attachments ADR adds one per user |
| TM-16 | Infers hidden activity from IDs, counts or timing | Low | Counts and cursors use visible rows only (ADR 0001, 0002) | Rough estimates of total activity |
| TM-17 | Keeps or shares what they could read | Medium | None possible | Accepted |

### A4. Copied disk, snapshot or backup

| ID | Threat | Impact | Defence | What remains |
|---|---|---|---|---|
| TM-18 | Backup copied from where it is stored | High | Encrypted before it leaves the server, to a key kept elsewhere (S-7) | Copies made without the documented method |
| TM-19 | Disk or provider snapshot read offline | High | Owner-only files (S-15) do not help here | **All messages are readable**, plus operator credentials on the disk. The guide recommends an encrypted disk |
| TM-20 | Stolen copy used to sign in | High | Tokens and links stored only as hashes; passkeys stored as public keys (S-9, S-11) | None known |
| TM-21 | Backups deleted or encrypted by an attacker | High | The install guide asks for one copy the server cannot delete (S-7) | Operators who skip it |

### A5. Supply chain

| ID | Threat | Impact | Defence | What remains |
|---|---|---|---|---|
| TM-22 | Malicious Rust or npm package | High | Few dependencies, lock files, advisories, 14-day wait for Rust crates, install scripts off for npm (S-6, ADR 0004, 0008) | An attack hidden for longer; nobody reads all dependency code |
| TM-23 | Forge account or CI taken over | High | Pull requests with human approval, pinned actions, minimal CI rights (PROCESS §3, §5) | Releases are unsigned for now (ADR 0006) |

### A6. Network observer

| ID | Threat | Impact | Defence | What remains |
|---|---|---|---|---|
| TM-24 | Reads or changes traffic | High | TLS 1.3 at the proxy, `Secure` cookies (S-1, S-10) | First visit without `https`, unless the proxy sends HSTS |
| TM-25 | Records now, decrypts with a future quantum computer | Low | Hybrid key exchange where proxy and browser support it (S-13) | Other connections |
| TM-26 | Apple, Google or the email service reads content | Medium | Push content is encrypted; recovery links only enrol (S-5, ADR 0005, 0010) | They see who and when; the email service can act as TM-8 |

### A7. Admin

| ID | Threat | Impact | Defence | What remains |
|---|---|---|---|---|
| TM-27 | Reads private conversations through the product | High | No such function; admins cannot take over accounts by recovery link or email change (S-8, ADR 0005) | An operator with disk access can read everything |

## 6. Encryption at rest

ADR 0006 left this to the threat model. What encryption would and would not do:

| Case | Encrypted database | Encrypted disk | Encrypted backups |
|---|---|---|---|
| Backup stolen from storage | Helps, if backups stay encrypted and the key is elsewhere | No | **Yes** |
| Discarded or stolen disk, old snapshot | Only if the key is not on the same disk | Yes, if the key is not on the same disk | No |
| Server broken into while running | No: the server holds the key | No | No |
| Hosting provider, or snapshot including memory | No | No | No |

A server that must restart unattended needs its key within reach, which removes
most of the benefit for the database. It also costs more C code and longer
checkpoint stalls ([spike](spikes/encrypted-sqlite.md)). Backups are different:
they leave the server, are often forgotten, and only a restore needs the key.

**Decided by the owner on 2026-12-31:**

1. **Database: not encrypted by the server.** The install guide recommends an
   encrypted disk.
2. **Backups and exports that leave the server: encrypted**, to a key that is
   not kept on the server, with an existing widely deployed tool. The backup ADR
   chooses the tool.

The cost: an operator who loses the backup key loses the backups.

## 7. What matters most for the MVP

The MVP has public channels only, so TM-12 matters less until private channels
arrive, but the checks are built from the start.

1. Access checks on every route and event (TM-1)
2. Sign-in, invites and sessions (TM-4, TM-5, TM-9)
3. No script injection (TM-13)
4. Plain HTTP port not exposed (TM-3)
5. Backups before daily use, stored somewhere else (TM-18, TM-21)

## 8. Keeping it current

- A pull request that adds a route, input, stored data, dependency or outside
  service updates this file, or says why it need not (PROCESS §3).
- Changes to this file are called out for human approval.
- IDs are stable. A threat that no longer applies is struck through, not reused.
- Review the whole file before the first real deployment and before v1.
