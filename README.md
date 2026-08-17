# rust-from-first-principles — the KV store

A key-value store built over five lectures, in Rust, with **no dependencies at all**.
`std` and a compiler. That is the whole list.

This repository is the code half of *Rust From First Principles* (Hindi, 10 lectures).
The videos explain *why* each part exists; this explains how to run it.

---

## What you need

```
rustc 1.85 or newer      (edition 2024; built and recorded on 1.95.0)
```

No Cargo.toml. No crates. Every step is one file that builds with plain `rustc`.

## The history is the syllabus

Each lecture is one commit, and each commit has a tag:

```bash
git log --oneline           # read the syllabus
git checkout kv-step-07     # the store exactly as it stood at that lecture
git diff kv-step-09 kv-step-10   # precisely what lecture 10 added — 28 lines
```

| tag | lecture | what it adds |
|---|---|---|
| `kv-step-06` | 6 | a `HashMap`, three operations, ownership in the API |
| `kv-step-07` | 7 | a parser, an error enum, `?`, and a ttl that expires |
| `kv-step-08` | 8 | `trait Store`, two implementations, `dyn` |
| `kv-step-09` | 9 | a TCP accept loop — one connection at a time |
| `kv-step-10` | 10 | one thread per connection, `Arc<Mutex<dyn Store + Send>>` |

## Run a step

```bash
git checkout kv-step-07
./verify.sh
```

`verify.sh` builds the step and exercises it — a session for steps 6–8, and for 9–10 it starts
the server, talks to it and stops it again. It is the same script the course runs before
recording, so it cannot drift from the video.

By hand instead:

```bash
rustc --edition 2024 -O main.rs -o store
./store                       # steps 6-8
./store 127.0.0.1:7878 map    # steps 9-10, then: nc 127.0.0.1 7878
```

The server takes a backend argument, `map` or `vec` — same binary, chosen at startup. That is
what the trait object in lecture 8 was paid for.

## The failure worth reproducing yourself

Lecture 9's server serves one connection at a time. A description of that is unconvincing; the
measurement is not.

```bash
git checkout kv-step-09
rustc --edition 2024 -O main.rs -o server && ./server 127.0.0.1:7878 map &
# one client that connects and then just sits there for three seconds,
# and a second that only wants one GET
```

The second client's `connect` returns in well under a millisecond. Its **first reply takes
about 2.8 seconds.** Connected and served are not the same thing — and a monitor counting
connections would have called that server healthy.

Then `git checkout kv-step-10` and watch the same reply come back in under a millisecond.

## What this is not

This is **teaching code**. No persistence, no eviction, no auth, no limits, no real protocol
framing — a newline inside a value breaks it — and one global lock. It is built to make five
mechanisms visible, and it is not a database. Do not put data in it.

Redis has twenty years of work in it that this deliberately does not. What this gives you is
the ability to read about that work and know which pressure each part is answering.

## Licence

MIT. Use it, teach from it, break it.
