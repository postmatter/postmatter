# 0004. `unsafe` and non-Rust exception policy

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** S-16, S-6, O-1, S-3, S-14, C-10, T-7
- **PROCESS §8 item:** 16
- **Supersedes / related:** ADR 0006 (crypto provider), 0009 (WebAssembly client core)

## Context

- A stand-in for the server has 199 runtime crates. About 100 use `unsafe`, and SQLite is the only C library that cargo builds without a TLS provider ([dependency audit](../spikes/dependency-audit.md), provisional).
- That audit missed code that comes with the Rust toolchain. A linker map of the same stand-in also shows C and assembly from musl, LLVM libunwind and compiler-builtins (checked for this ADR, arm64).
- `forbid(unsafe_code)` does not see `unsafe` that another crate's macro generates ([WebAssembly spike](../spikes/wasm-core.md)). Checked for this ADR: a first-party `macro_rules!` with `unsafe` in its body also passes when a second crate uses it. Ordinary macros do it too: `tokio::select!`, `tokio::join!`, `std::pin::pin!`, `thread_local!`.
- **Conflict inside S-16:** the "amount of `unsafe`" may only grow by ADR, but counts move with every patch release of tokio or hashbrown. Read literally, routine updates need ADRs.
- **Conflict with PROCESS:** §5.2 lists cargo-vet as in use, while `STATUS.md` has it as an open decision. S-6 does not ask for it.

## Options considered

| Choice | Option | For | Against |
|---|---|---|---|
| What needs an ADR | A. Any rise in the count | S-16 to the letter | Blocks routine and security updates |
| | B. A new name: native component, crate with `unsafe`, or crate with inline assembly | Stable; catches real growth | Growth inside a listed crate is only reviewed |
| Measuring `unsafe` | A. cargo-geiger 0.14 | Known tool | Could not parse one crate; needs a full debug build |
| | B. rustc's own lint, `--force-warn unsafe_code` | Exact for our target and features; nothing to install | Misses macro output, as above |
| Supply chain | A. cargo-deny plus a waiting period for new versions | Cheap; covers the dependency checks of S-6 | Nobody reads the dependency code |
| | B. The same plus cargo-vet, trusting publishers | Flags crates from unknown publishers | 144 of 284 crates have no audit and no suggested publisher to trust (calculated from the spike's output), so they start as blanket exemptions |

## Decision

New names need an ADR (first B), rustc's lint measures `unsafe` (second B), and cargo-deny plus a waiting period is the supply-chain gate (last A). The policy covers everything we ship: server, WebAssembly module and mobile libraries. Static linking applies to the server only (O-1); mobile libraries use the system's C library. Tools that we do not ship, such as fuzzers (T-10), get the advisory, licence and source checks but not the footprint checks.

### The register

`footprint.toml` in the repository root is the live list; the table below is its first content. Each entry has a name, kind, version, source checksum, reason, upstream security page, and the ADR that allows it. For native components it also lists the compile options, so switching on a feature is a change to an exception.

The walking skeleton's pull request commits the first full list, including the roughly 100 crates with `unsafe`. Each entry names the ADR that brought it in, such as 0003 for axum, 0005 for webauthn-rs and 0007 for `landlock`. The owner approves that list as a whole.

| Component | Why no pure-Rust option | State |
|---|---|---|
| SQLite, as SQLite3 Multiple Ciphers (C) | Turso, the Rust rewrite, is pre-1.0 | Accepted **if** the storage ADR chooses it |
| musl, its start-up files, LLVM libunwind, compiler-builtins (C, assembly) | O-1 needs a static libc; they come prebuilt with the pinned Rust toolchain | Accepted, under the toolchain conditions below |
| One TLS crypto provider (C and/or assembly) | None passes the rules of ADR 0006 | One slot, accepted for the provider ADR 0006 names (it proposes aws-lc-rs). Needed even behind a proxy, for outbound email and push |
| Memory allocator | musl's own is enough at 1–2 CPUs ([allocator spike](../spikes/musl-allocator.md)) | **No exception.** Reopen if the reference machine has more CPUs or a profile shows allocation |
| Crates with inline assembly in Rust | Found in 9 crates of the stand-in, such as `sha2`, `getrandom` and `zeroize` | Listed by name from the walking skeleton |
| Binding crates (generated `unsafe`) | Browsers, Swift and Kotlin call through a foreign interface | wasm-bindgen **if** ADR 0009 chooses it; UniFFI or other by the client UI ADR |

Conditions for every native component that we build:

- Built from source pinned by checksum, linked statically, unused features compiled out (for SQLite: extension loading and unused ciphers).
- Called only through a safe Rust wrapper crate.
- Untrusted bytes reach it only after size limits. It never decodes images (S-3).
- A daily CI job compares the pinned version with upstream. We ship a security fix within 7 days (proposed) of a fixed release of the component we use. cargo-deny is not enough here: its RustSec database lists flaws in bundled C only when someone files them against the crate, and cannot see musl or a library linked from outside cargo.

Conditions for the toolchain components, which we do not build:

- Pinned by the Rust version in `rust-toolchain.toml` and the checksum of its `rust-std` package. The C compiler and musl headers used for the other components are pinned too, by image digest.
- The daily job checks musl's and LLVM's security pages. A fix arrives with a Rust release and ships within 7 days of it.
- If a serious flaw is reachable and no Rust release fixes it, we build musl from pinned source and link that. This matters because musl's DNS code can parse network data. The walking skeleton tries this path once, so that it is known to work.

### Adding an exception

- A new name needs an ADR that says why no pure-Rust option works, what it adds, how it is updated and what would remove it. One ADR may cover all crates a feature brings.
- The entry and the ADR are in the same pull request. Its title names the exception. A human approves.
- Removing an entry needs no ADR. CI fails on entries that nothing uses.

### What CI measures

One recipe, `just footprint`, runs on every pull request, for each release target:

| Check | How | Fails when |
|---|---|---|
| Native code | Linker map of a build without link-time optimisation; every linked object that rustc did not generate from Rust | Its crate or archive is not in the register |
| C compilers in build scripts | cargo-deny: ban `cc`, `cmake` and similar except under registered crates; `allow-build-scripts` list; no prebuilt executables | An unlisted crate has a build script or uses them |
| Inline assembly | Search dependency sources for `asm!`, `global_asm!`, `naked_asm!` | A new crate name |
| `unsafe` in dependencies | `cargo check` in an empty target directory with `RUSTFLAGS="--force-warn unsafe_code"`, JSON output | A new crate name |
| Age of new versions | Publish time from crates.io for every version that is new in `Cargo.lock` | Younger than 14 days and not in the committed override list with a reason |
| Totals: runtime crates, `unsafe` sites, native bytes | Same runs | They differ from the committed baseline. Updating it in the same pull request is enough; the change is shown to the reviewer |

### First-party code and macros

- Every target of every first-party crate (tests, examples and build scripts included) starts with `#![forbid(unsafe_code)]`. CI takes the list from `cargo metadata`.
- The keyword `unsafe` may not appear in first-party source, macro bodies included. A token scan checks this, because the compiler does not.
- `unsafe` from a dependency's macro counts as that dependency's footprint. CI expands each first-party crate (`-Zunpretty=expanded`, with `RUSTC_BOOTSTRAP=1` on the pinned compiler) and compares the number of `unsafe` keywords with the baseline. The output does not name the macro, so a pull request that raises it must.

### Binding-only crates

- One per foreign interface. It converts arguments, calls `client-core` and converts the result. No state, I/O or decisions.
- It may depend only on `client-core`, `protocol`, serde and the binding generator; CI checks this.
- It keeps the `forbid` line. That compiles with wasm-bindgen 0.2.130 and UniFFI 0.33.0 (tried), so S-16's permission to drop it is not used.

### Supply-chain gate

- `cargo deny check` is required, starting from the spike's [`deny.toml`](../../spikes/dependency-audit/deny.toml): advisories, unmaintained and yanked crates, licences, crates.io only. It also runs daily on `main`. An ignored advisory needs a reason and an end date.
- New crate versions wait 14 days (proposed). The CI check above enforces this. Cargo's own setting, `registry.global-min-publish-age` in the committed `.cargo/config.toml`, only helps when versions are chosen: older cargo versions ignore it, and it accepts whatever is already in the lock file. A security fix may skip the wait through the override list.
- All builds use `--locked`. cargo-vet is not adopted. Look at it again before v1, or if people outside the friend group run the server.

## Consequences

- **Performance:** the lint pass took 51 s for the stand-in from an empty cache (laptop container, one target, provisional). The whole recipe, for all targets, is not measured and counts against T-7. Results for dependencies may be cached by lock file, toolchain and features.
- **Operations:** each native component is something we must watch and update ourselves. Multiple Ciphers already trailed SQLite in the spike (3.54.1 against 3.55.0).
- **Dependencies:** cargo-deny as a CI tool; nothing in the shipped binary. The other checks need a small script.
- **Toolchain updates** can change expansion counts and musl. They get their own pull request.
- **Not covered:** npm packages (ADR 0008 has its own checks); reproducible builds and signing (ADR 0006).
- **S-14:** audits of cryptography libraries are judged in ADR 0006, not here.
- **Reversibility:** high. These are CI rules; cargo-vet can be added later.

## Security considerations

- **External attacker:** a memory-safety bug in C or `unsafe` code is the main way past Rust's guarantees. A short list, input limits and fast updates reduce it; sandboxing (S-18) limits the damage.
- **Malicious crate release:** the waiting period gives others time to find it. The build-script list limits what new crates can run on CI. Procedural macros also run at build time and are not limited.
- **Surface, authorisation, stored data:** unchanged.
- **Residual risks (acceptance proposed):** nobody reviews all dependency code; more `unsafe` inside a listed crate is only seen as a number; an attack that stays hidden longer than 14 days gets through; assembly made by a dependency's macro is missed, and so is `unsafe` that one dependency gets from another's macro.

## Verification

- S-16: CI self-tests add, one at a time, a crate that compiles C, one with new `unsafe`, one with `asm!`, a first-party macro containing `unsafe`, a target without the `forbid` line, and a crate version published yesterday. Each must fail.
- S-6: a crate with a known advisory, a forbidden licence or a git source must fail.
- O-1: the release binary has no dynamic section and runs in an empty root filesystem.
- The linker map, build-script and lint checks were tried on the stand-in: the map listed exactly the components above, plus aws-lc when enabled. x86-64, the WebAssembly and mobile linkers, and Multiple Ciphers linked from outside cargo are still to be tried on the walking skeleton.

## Open questions

- Accept option B's reading of S-16: new names need an ADR, changed counts need only review? Proposed: yes. Accepting this ADR then requires matching edits to S-16 and to PROCESS §3 and §5. (owner)
- cargo-deny plus a 14-day wait, without cargo-vet? Proposed: yes, and remove cargo-vet from PROCESS §5.2. (owner)

## References

- [Encrypted SQLite spike](../spikes/encrypted-sqlite.md), [rustc lint levels](https://doc.rust-lang.org/rustc/lints/levels.html), [cargo-deny bans](https://embarkstudios.github.io/cargo-deny/checks/bans/cfg.html), [Cargo publish age](https://doc.rust-lang.org/cargo/reference/config.html#registryglobal-min-publish-age), [cargo-vet trusted publishers](https://mozilla.github.io/cargo-vet/trusting-publishers.html)
