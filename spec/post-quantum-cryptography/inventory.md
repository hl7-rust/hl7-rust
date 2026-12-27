[hl7-rust](../../README.md) → spec → [Post-quantum cryptography](index.md) → Inventory

# Cryptographic inventory

[`index.md`](index.md) applied to this repository. Measured 2026-12-04. No
cryptographer or security officer has reviewed it, and it is not a claim that
anything here is safe against a quantum computer (rule 12).

## Summary

The crates contain no cryptography. They open no socket, terminate no TLS,
sign nothing, verify nothing, and store no key; the
[threat model](../threat-model/index.md) puts all of that with the caller. So
there is no algorithm to change in any crate, and no library to upgrade. What
applies is to keep that true, to say what a deployer must do, and to record
the project's own connections and signatures.

The repository has no PostgreSQL or other database.

## Cryptographic dependencies

`bin/check-crypto` reads every `Cargo.lock` and the site's `pnpm-lock.yaml`,
and fails when a package it recognizes as cryptographic is missing from this
table, or when `ring` appears. It recognizes names from a fixed list, so a
library that is not on the list passes unseen: reviewing a new dependency is
still a person's job.

| Package | Where | Use | At risk |
|---|---|---|---|
| `chacha20` | `Cargo.lock`: development, through `proptest` and `rand`; runtime in `hl7-fake` (and so `hl7-cli`), through `rand` | Random test inputs, and `hl7-fake`'s seeded generator of synthetic messages. Used as a repeatable random-number generator, not a cipher; protects nothing | No |
| `getrandom` | `Cargo.lock` and the fuzz workspaces: development and build; linked at runtime into `hl7-fake` (and so `hl7-cli`) through `rand` and `fake` | Operating system randomness for tests and build tools. `hl7-fake` seeds its generator explicitly and never calls it; a random seed for `hl7 fake` comes from Rust's standard library, and protects nothing | No |

[`deny.toml`](../../deny.toml) also bans `ring`, `ml-kem`, `ml-dsa`, and
`oqs`, for the reasons under "Rust" in [`index.md`](index.md).

## Uses

The owner on this side is the maintainer unless another is named.

| Use | Algorithm seen | At risk | Other end |
|---|---|---|---|
| Message transport (MLLP, SOAP) | Whatever the caller supplies; the crates supply none | **Key exchange, now**, in each deployment | The deploying organization |
| Git over SSH to GitHub and GitLab | `mlkem768x25519-sha256` | No for key exchange. Host keys are Ed25519: later | The forge |
| Git over SSH to CodeFloe | `sntrup761x25519-sha512@openssh.com`, a hybrid, not ML-KEM | No for key exchange. Host key: later | CodeFloe |
| HTTPS to `gitlab.com`, `codefloe.com`, `hl7-rust.github.io`, and the crates.io hosts | Server accepts `X25519MLKEM768` | No, if the client offers it; `cargo` and macOS `curl` here do not | Each host |
| `cargo` and `curl` on the maintainer's macOS machine | Offer `X25519`, no hybrid | **Yes**, to any host | Each host |
| HTTPS to `github.com` and `api.github.com` | `X25519`; the hybrid alone is refused | **Yes** | GitHub |
| HTTPS to `registry.npmjs.org` | TLS 1.2, `X25519` | **Yes**, for public packages | npm |
| Commit and tag signing | SSH signature, Ed25519 | Later | Anyone who verifies |
| Container release manifest signing | OpenSSH `ssh-keygen -Y` signature, Ed25519 (`hl7-rust-container-release` namespace; see [`spec/containerization-with-podman/inventory.md`](../containerization-with-podman/inventory.md)) | Later | Anyone who verifies |
| Debian APT repository signing | OpenPGP signature, Ed25519 (key `82BF111F447042D14B08AF68D2724C1A0E3153FD`; see [`spec/debian-apt-package/index.md`](../debian-apt-package/index.md)) | Later | Anyone who installs via APT |
| crates.io publishing token | Bearer token over TLS | As the connection | crates.io |
| Crate checksums in lockfiles | SHA-256 | No | |
| Hosted CI, registries, and release artifacts | Theirs | Theirs | |
| Security reports by GitHub or email | TLS and the mail providers' | Theirs | |

Not found in the code: encryption of data at rest, tokens, certificates,
password storage, key wrapping, and WS-Security or XML signatures (the SOAP
crates leave them out on purpose).

## How the connections were measured

```sh
ssh -v -o BatchMode=yes -o PreferredAuthentications=none git@github.com exit 2>&1 | grep 'kex: algorithm'
openssl s_client -connect gitlab.com:443 -tls1_3 -groups X25519MLKEM768 </dev/null 2>&1 | grep -i group
```

With OpenSSH 10.6 and OpenSSL 4.1.0, from one macOS machine and one network.
The TLS command tests what a server accepts. `github.com`, `api.github.com`,
and `registry.npmjs.org` were measured twice that day with the same result,
from the same network; npm's registry refused a TLS 1.3 hello.

What clients offer was read from the ClientHello each sent to a local
`openssl s_server -trace`:

| Client | Offers |
|---|---|
| `curl` 8.7.1 (macOS, LibreSSL 3.3.6) | `X25519` and classical curves only |
| `cargo` 1.100.1 (the same system libcurl) | `X25519` and classical curves only |
| Node 26.8.1 (OpenSSL 3.5.7) | `X25519MLKEM768`, with a key share |
| `pnpm` 12.10.1 | Lists `X25519MLKEM768`; its first key share is `X25519` only, so the server must ask for the hybrid |

Not measured: a CI runner, or what `pnpm` ends up negotiating with a real
registry.

## Accepted risk: `cargo` on the maintainer's machine

Accepted by the maintainer, 2026-12-05. A recorded session could be
decrypted later. The crates downloaded are public and checked by lockfile
checksum; what is worth protecting is the publishing token. So publish with a
narrowly scoped, short-lived crates.io token and revoke it afterwards: a token
that no longer works is useless to whoever decrypts it. No custom libcurl
build. Revisit with the inventory review.

## For a deployment that carries messages

The caller owns the connection, so the caller does this
([`index.md`](index.md), "Order of work"):

1. Use TLS 1.3 and prefer `X25519MLKEM768`, on every hop, including any proxy
   or interface engine between the two systems. MLLP over plain TCP has no
   protection against a recording at all.
2. In Rust, wrap the stream with `rustls` and its `aws-lc-rs` provider, keep the
   default features, and check that no dependency selects `ring`. The wrapped
   stream implements `Read` and `Write`, which is what
   `hl7_2_mllp::IoTransport` takes.
3. Record the negotiated group, and do not refuse an older peer until its
   owner has agreed a date.

## Review

Yearly, next by 2027-12-04, and when a dependency, a transport, or a signing
practice changes. Open items are in [`tasks.md`](../../tasks.md).
