# 0007. Exposed surface and process sandbox

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** S-1, S-2, S-4, S-8, S-16 … S-19, O-8, O-9, F-ADM-3, F-NOTIF-2
- **PROCESS §8 item:** 17
- **Supersedes / related:** ADRs 0003 (API), 0004 (`unsafe`), 0005 (auth), 0010 (push)

## Context

- TLS termination (Q17) is open, so this must hold with and without a proxy.
- Conflict: F-ADM-3 wants all administration in the CLI and web UI; S-17 limits
  server-level administration to a local socket.
- Conflict: Web Push (F-NOTIF-2) sends to a URL the browser supplies; S-17 bans it.
- Conflict: S-1 wants TLS for all traffic; a proxy (O-9) may forward plaintext.

## Options considered

| Option | For | Against |
|---|---|---|
| A. Sandbox in the shipped unit and container only | No code | Bare binary has no sandbox; no limit on outbound ports |
| B. A, plus the server applies Landlock to itself | Covers both gaps; safe Rust API | One more crate; weaker on old kernels |
| C. B, plus the server applies its own seccomp filter | Covers syscalls everywhere | Any musl, SQLite or tokio update can break our list; repeats A |

## Decision

Option B.

### Unauthenticated routes (complete list) and responses

| Route | Content |
|---|---|
| `GET /` and a fixed list of client page patterns | The same app shell for every path |
| `GET /assets/…`, manifest, icons, service worker | Files embedded at build time, never the file system |
| `/v1/auth/…` | Only the exact routes ADR 0005 lists |
| `GET /health` | `200 ok` or `503 unavailable`, nothing else; database check cached 5 s |

- A route without an access rule does not compile. CI pins the public ones.
- Order: rate limit, session, access rule, then body parsing.
- Without a session, any non-public `/v1/` path returns the same 401, existing
  or not. Other unknown paths return a fixed 404.
- With a session, "missing" and "not visible to you" are the same 404; 403 is
  only for things the user can see but may not do (ADR 0003). Errors never reveal causes or the server version.

### Listener and client address

- One TCP listener, default `127.0.0.1:8080`, with public origin
  `http://localhost:8080` for local evaluation. Redirects are left to the proxy.
- A plaintext listener closes connections from peers that are neither loopback
  nor in `trusted_proxies` (address ranges, no default). **With an `https` public
  origin and a plaintext listener the server refuses to start until it is set.**
  Otherwise all users would share the proxy's address, and one outsider could
  use up the sign-in limits for everyone.
- The image listens on `0.0.0.0`. The shipped compose file publishes only the
  proxy's port, gives the proxy a fixed address, trusts only that address, and
  puts nothing else on that network.
- `X-Forwarded-For` is read only from trusted peers, right to left, up to the
  first untrusted address: the client. Other forwarding headers are ignored.
- The public origin is configured. Any other `Host` gets 421, except `/health`.
- Address limits group IPv6 by /64, with ten times the limit per /48, in a table
  of at most 10,000 that drops the least recently used entry (proposed). IPv4
  addresses written as IPv6 are converted first.

### Local administration

- One Unix socket, `admin.sock` in the data directory, mode 0600. Metrics,
  backup, export, key rotation, first-owner invites and recovery links are
  available only there. Debug endpoints are compiled out of releases. Users,
  channels and emoji (F-ADM-1) are managed there and in the web UI.
- The server accepts only peers with its own user ID or 0, and logs each
  command. No command shows message content or creates a session; export and
  backup give only encrypted output (S-7, S-8).
- The CLI is the same binary (`docker exec postmatter /postmatter <command>`)
  and writes backups to a file or standard output, from an encrypted stream.
  `postmatter metrics` prints the Prometheus text format for a collector (O-8);
  `postmatter health` serves as the container's health check.

### Outbound connections

- None by default. When configured, only DNS, the SMTP relay, push services (ADR
  0010), S3, and the certificate authority if TLS is in-process.
- One module opens them all (lint) and follows no redirects. Web Push goes only
  to a compiled-in list of push hosts, never to a private address.

### Sandbox

- **systemd unit:** static non-root user, no capabilities, `NoNewPrivileges`,
  `ProtectSystem=strict`, only the data directory writable, `NoExecPaths=/`
  except the binary, `LimitCORE=0`, no start timeout (long migrations).
- **Syscalls in the unit:** `@system-service` minus `@privileged @resources @aio
  @keyring userfaultfd`, plus Landlock's. Others fail with `EPERM`, not a kill.
- **Container:** user 10001. The compose file sets a read-only root, no
  capabilities, no new privileges, and keeps the runtime's syscall filter.
- **Landlock:** applied after binding the port and before any thread starts,
  because older kernels restrict only the calling thread. Allows only the data
  directory, reading configured files and the resolver files, and TCP to
  configured ports; no exec.
- **Resolver files:** `/etc/resolv.conf` and `/etc/hosts` are followed to their
  real location at start, because Landlock checks that and systemd-resolved
  links into `/run`. A linked file allows its real directory, a plain one only
  itself, so changing it needs a restart. A configured resolver address
  replaces them. The rest of `/etc` stays unreadable.
- Without kernel support for Landlock the server starts and logs the gap.

## Consequences

- **Evidence:** a static probe (tokio, SQLite, `landlock` 0.4.8; arm64, Linux
  7.2) ran database, backup and DNS work under both syscall lists, the unit's as
  a Docker profile. It is not in the repository. The unit itself, x86-64 and
  systemd-resolved hosts are untested; S-18 tests must pass there first.
- **Storage ADR:** SQLite temporary files stay in memory; there is no `/tmp`. Large
  index builds in a migration must then fit in 1 GB of RAM (O-5).
- **Q17:** in-process TLS would need the right to bind port 443, a certificate
  challenge that works on one port, and an exception for a redirect listener.
- **Dependencies:** `landlock` (contains `unsafe`) also adds `enumflags2`.

## Security considerations

- **Compromised server process:** can read all data and send it to allowed ports.
- **Residual risks (acceptance proposed):** asset names identify the release; a
  proxy that forwards `X-Forwarded-For` unchanged lets clients fake addresses;
  UDP is restricted only where both kernel and crate support it; root and the server's user have full control.

## Verification

- S-2, S-4, S-17, S-19: every route without a session and with each role; one
  listening port; no outbound packet by default; forged `X-Forwarded-For`, `Host`.
- The server refuses to start without `trusted_proxies` as above; through each
  shipped proxy setup, one client's exhausted limit does not affect another.
- The admin socket refuses other users; the server starts without Landlock.
- DNS works in the shipped unit on a systemd-resolved host.
- S-18: conformance, backup and upgrade suites run in the shipped unit and
  container on both architectures; writes elsewhere, exec and other ports fail.

## Open questions

- Owner: may Web Push use the fixed host list despite S-17? Proposed: yes.
- Owner: is the F-ADM-3 split above right? Proposed: yes.
- Owner, with Q17: may a trusted proxy forward plaintext (S-1)? Proposed: only on
  the same host or a private container network.

## References

[Landlock](https://docs.kernel.org/userspace-api/landlock.html)
