# Agents

Instructions for coding agents working in this repository.

- Read [CONTRIBUTING.md](./CONTRIBUTING.md), its **Conventions** above all: where code goes
  (Layout), how it is written (Code structure, Style), and how it is committed (Commits and
  changelog). They hold for agents as for people.
- Read [docs/design.md](./docs/design.md) for how the parts fit together, and the [docs](./docs) for
  the part you change.
- Write code that is its own tutorial for a reader who knows Python, as CONTRIBUTING's Readable
  code says: a function does one thing and its name says which, a larger step is a few of them
  put together, and a short comment only where Rust has what Python does not, such as a
  lifetime, a trait, `Arc`/`Mutex` or `unsafe`.
- Keep the backend's outside behaviour: its REST API, its events to MSS, its settings and
  files. A change to any of them is a changelog entry, under **Changed**.
- Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`
  and `cargo test --workspace --locked` before you commit.
- Keep speed and memory: before and after a change that may touch them, run the performance
  suite against a baseline of this machine, as [CONTRIBUTING.md](./CONTRIBUTING.md#before-a-merge-request)
  says.
