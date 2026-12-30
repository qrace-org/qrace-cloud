# Contributing to qrace-backend

**This project is not accepting pull requests from the general public yet.**

**It is currently being developed by the core developers only.**

## Government Model

[Chalmers Next Labs AB (CNL)](https://chalmersnextlabs.se) manages and maintains this project on behalf of all contributors.

## Version Control

Tergite is developed on a separate version control system and mirrored publicly on GitHub.
If you are reading this on GitHub, then you are looking at a mirror. 

## Contacting the Tergite Developers

Since the GitHub repositories are only mirrors, no GitHub pull requests or GitHub issue/bug reports 
are looked at. Please get in touch via email <quantum-nextlabs@chalmers.se> instead. 

Take note that the maintainers may not answer every email.

## But We Use [GitHub Flow](https://docs.github.com/en/get-started/quickstart/github-flow), So All Code Changes Happen Through Pull Requests

Pull requests are the best way to propose changes to the codebase (we
use [GitHub Flow](https://docs.github.com/en/get-started/quickstart/github-flow)). We actively welcome your pull
requests:

1. Clone the repo and create your branch from `main`.
2. If you've added code that should be tested, add tests.
3. If you've changed APIs, update the documentation.
4. Ensure the test suite passes.
5. Make sure your code lints.
6. Issue that pull request!

## Any contributions you make will be under the Apache 2.0 software licenses

In short, when you submit code changes, your submissions are understood to be under the
same [Apache 2.0 License](./LICENSE.txt) that covers the project. Feel free to contact the maintainers if that's a concern.

## Write bug reports with detail, background, and sample code

[This is an example](http://stackoverflow.com/q/12488905/180626).
Here's [another example from Craig Hockenberry](http://www.openradar.me/11905408).

**Great Bug Reports** tend to have:

-   A quick summary and/or background
-   Steps to reproduce
    -   Be specific!
    -   Give sample code if you can.
-   What you expected would happen
-   What actually happens
-   Notes (possibly including why you think this might be happening, or stuff you tried that didn't work)

People _love_ thorough bug reports. I'm not even kidding.

## License

By contributing, you agree that your contributions will be licensed under its Apache 2.0 License.

## Contributor Licensing Agreement

Before you can submit any code, all contributors must sign a
contributor license agreement (CLA). By signing a CLA, you're attesting
that you are the author of the contribution, and that you're freely
contributing it under the terms of the Apache-2.0 license.

The [individual CLA](https://tergite.github.io/contributing/icla.pdf) document is available for review as a PDF.

Please note that if your contribution is part of your employment or 
your contribution is the property of your employer, 
you will also most likely need to sign a [corporate CLA](https://tergite.github.io/contributing/ccla.pdf).

All signed CLAs are emails to us at <quantum-nextlabs@chalmers.se>.

## Set up and test

Set up the project as the [README's quick start](./README.md#quick-start) does, up to
`cargo build`, then:

```shell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

- `cargo fmt --all` fixes the formatting.
- The two-qubit simulated device's full recalibration test, from rough guesses through every
  node, takes minutes, so it is ignored unless asked for. CI runs it on a tag, and in a pipeline started by hand. On your machine:

  ```shell
  cargo test --release --locked -p qrace-backend-executor --test recalibration -- --ignored
  ```

### Where the tests are

Each crate's tests are in its `tests/` folder, with shared helpers in `tests/common/`, and a few
beside their code in `src/`. `tests/fixtures/` holds the configs of the simulated devices and
the reference data the crates share.

- `crates/backend/tests/` drives each route through the app, with a mock MSS.
- `crates/libs/circuits/tests/schedule_snapshots.rs` checks that random circuits still play what
  they did before the v2026.11 refactor.
- `crates/backend/tests/openapi.rs` checks that `crates/backend/openapi/openapi.json`, the schema MSS and
  the SDK generate their models from, is served unchanged.

### Before a merge request

- the full test suite;
- tergite-frontend's [`dev/e2e_native_test.sh`](https://github.com/tergite/tergite-frontend/blob/main/dev/e2e_native_test.sh)
  against this checkout: `BACKEND_PATH=../qrace/qrace-backend ./dev/e2e_native_test.sh`;
- the change tried on a running backend with a simulated device and MSS.
- for a change that may touch speed or memory, the performance suite, on the machine its
  baseline was recorded on, which fails if any measure is more than a tenth worse:
  `cargo test --release -p qrace-backend --test performance -- --ignored --nocapture`. A baseline
  belongs to one machine: record one of your own with `QRACE_BACKEND_PERF_RECORD=1` into a file that
  `QRACE_BACKEND_PERF_BASELINE` names, before the change, and compare after it. Or compare with a commit
  in one go: `./dev/compare_performance.sh origin/main` builds both and measures them in turn.

CI runs the tests that a change can break, as [the page for all components](../CONTRIBUTING.md#tests) says. Its job
`performance`, started by hand, compares a branch with the commit it left `main` at.

## Where to start

| Task | Where |
| --- | --- |
| New endpoint | a route in `crates/backend/src/http/routes/`, its entry in `crates/backend/openapi/openapi.json`, and a test in `crates/backend/tests/` |
| New setting | a field of `DeviceSettings` in `crates/libs/config/src/settings.rs` **and** an entry in `examples/env.example` |
| New table | the queries in the service that owns it, `crates/services/<service>/src/`, and a new revision in `crates/libs/db/src/migrations.rs` with its SQL for both databases |
| New event to MSS | the events in `crates/libs/mss/src/events.rs`; see [docs/mss_events.md](./docs/mss_events.md#changing-an-events-schema) |
| New job stage or scheduling rule | `crates/services/jobs/src/steps.rs` and `queue.rs`, and the order a worker takes them in, `crates/backend/src/cli/worker/dispatcher.rs`; see [docs/dispatcher.md](./docs/dispatcher.md) |
| New executor | [docs/executors.md](./docs/executors.md#adding-an-executor) |

Read [docs/design.md](./docs/design.md) first for how the code is laid out.

## Conventions

### Layout

The folders show the architecture, so that how a request travels can be read off the tree.

1. **Three parts.** `crates/backend` is the **interface**: every way a user reaches the backend,
   its HTTP routes and its commands. `crates/services` holds the **services**, the backend's
   business, a folder each: access, bookings, jobs, recalibration, devices. `crates/libs`
   holds the **libs**, what the business uses but is not about: the scheduler, the
   supervisor, circuits, the executor, results, MSS, the database, the config.
2. **Follow the user.** Something a user reaches directly, with a request or a command, is
   interface. Something only reached through other code is a service, if it is what the
   backend is for, or a lib, if it is plumbing. A worker is started by `qrace-backend start`, so it is
   not interface: `cli/worker` hands the jobs and recalibration services to the scheduler
   lib, which runs them.
3. **Inward only.** The interface calls services and libs; services call libs, and other
   services without a cycle; libs call neither. A lib that needs a service's behaviour takes
   it as an argument.
4. **A service owns its data.** Its tables' queries sit in its folder; the database lib only
   connects, runs statements, migrates and locks.
5. **A folder holds one kind of thing.** `routes/` holds routes and nothing else; reading a
   request lives in `requests/`, the logic a route calls in a service.
6. **Routes are declared.** Each file in `routes/` opens with its table of method, path and
   handler, so a path and the code that serves it sit side by side.
7. **Utils stay by their user.** A helper used in one place sits next to it, in that folder's
   `util.rs`; once a second component needs it, it moves to a lib.
8. **The root holds what tools look for there.** Example configs are in `examples/`, design
   notes in `docs/`.

### Code structure

Code reads like an article: the overview first, the detail below it. New code follows these
rules, and code a change touches is brought in line with them.

1. **A public function is a short list of calls**, each to a function named for the one thing
   it does. Don't extract one-liners, and don't split performance-critical loops.
2. **Callees sit below their callers.** A file runs: constants, types, public functions in the
   order a caller uses them, then private helpers in the order they are first called.
3. **A comment that labels a phase is a missing function.** `// Construct the pulse schedule`
   becomes the name of a function.
4. **Data is a struct; state gets a type that owns it.** A component that owns state across
   calls (a websocket, the dispatcher) is a type with methods; stateless behaviour is a free
   function with explicit arguments. No trait with one implementation, but the one a lib
   declares for what it is given, as the scheduler's `Work`.
5. **Dependencies arrive as arguments.** Nothing reads a global or the environment, except
   where a process starts up (see [docs/design.md](./docs/design.md#startup)).
6. **One home per kind of thing.** Status codes only in `crates/backend/src/http`; the crates below return
   their own errors.
7. **Everything a device owns is keyed by the device.** One process serves several devices.
8. **Prefer a reputable library to our own code.** The commit that adds our own says why.
9. **Obvious beats clever.**

### Readable code

The code is its own tutorial. A reader who knows Python and is new to Rust follows it from the top with nothing
else to read first, as they would the code of an article that teaches sorting: each function does one thing, its
name says which, and a larger thing is a few of them put together.

**Small pieces, put together**

1. **A function does one thing.** If saying what it does takes an "and", it is two functions.
2. **A name saves opening the function.** It says what the function gives or does, so a caller reads without
   looking inside. A comment needed to say what a function returns is a name to change.
3. **A larger step is its smaller steps, by name.** A public function reads as a short list of calls; how each is
   done is in a helper below, or in a submodule once the helpers are a topic of their own. A job upload is
   checked, stored, and its worker woken, each by a function of its own.
4. **A file opens with what it offers**, and a folder with a doc comment saying what it is for, its parts
   declared in the order a reader needs them.
5. **A type is named for what it means**: `Booking`, `JobStatus`, `Acquisition`, not `Data`, `Info` or `Helper`.

**Plain constructs**

6. **A loop or a `match` over a chain.** A `for` loop, `if let` or `match` rather than a chain of iterator or
   `Option` adaptors (`fold`, `flat_map`, `and_then`, `map_or_else`), unless the chain is one obvious step:
   `map` then `collect`, `filter` then `count`, `sum`.
7. **One step a line.** An intermediate result gets a name rather than nesting calls inside calls.
8. **Own rather than borrow into a struct.** A struct holds a `String` or a `Vec` rather than a borrow with a
   lifetime, unless the performance suite shows the copy costs.
9. **Functions and enums over traits and closures.** A plain function, or a `struct`/`enum` with a `match`,
   rather than a trait, a generic or a closure passed around. A closure is for a short, local step.
10. **Rust's machinery stays low.** Lifetimes, `Arc`, `Mutex`, `Box<dyn …>` and generic bounds live in the
    helpers that need them, not in the functions a reader starts from.

**Few comments**

11. **Names and small functions explain, not comments.** A comment that says what code does is a name to change
    or a function to split out.
12. **A short comment where Rust has what Python does not**: a lifetime, a borrow the checker insists on, a
    trait, a pointer type (`Box`, `Rc`, `Arc`), a `Mutex`, an `Option` or `Result` used in a way a Python reader
    would not guess, or `unsafe`. A line or two in plain words, where it is used: "`'a`: the program's text
    is borrowed rather than copied, so the tree cannot outlive it".

A rewrite for readability keeps behaviour and speed: the snapshots and the performance suite check
it.

### Style

- **`cargo fmt` and `cargo clippy` are authoritative**; CI fails on any finding. `unsafe` code
  is forbidden.
- **Names**: variables are nouns naming their content (`job_filter`, not `data`); functions
  are verbs; booleans start with `is_`/`should_`. A thing that is constructed is a type;
  anything else is got, so `get_*`, not `build_*`/`make_*`.
- **Docs**: a `//!` line or paragraph at the top of each file, and `///` on what another
  module uses, where its name does not say it all.
- **Comments must earn their place**: the constraint, the gotcha, the *why* the code cannot
  say. Never restate the code or narrate a fix's history.
- **No banner comments** (`// --- section ---`).
- **Tests**: the name says what it tests.
- **Licence header**: every source file carries qrace's Apache-2.0 header.

### Commits and changelog

- [qrace's page](../CONTRIBUTING.md#commits-changelog-and-roadmap) says how a change is committed. A change to a file that a doc
  names updates that doc in the same commit.
- A change to how circuits play is also recorded in [docs/how_circuits_run.md](./docs/how_circuits_run.md).

### Releases

A release bumps the version of every component, as [qrace's page](../CONTRIBUTING.md#versions) says, and the
`info.version` of `crates/backend/openapi/openapi.json`.

## References

This document was adapted from [a gist by Brian A. Danielak](https://gist.github.com/briandk/3d2e8b3ec8daf5a27a62) which
was originally adapted from the open-source contribution guidelines
for [Facebook's Draft](https://github.com/facebook/draft-js/blob/a9316a723f9e918afde44dea68b5f9f39b7d9b00/CONTRIBUTING.md)
