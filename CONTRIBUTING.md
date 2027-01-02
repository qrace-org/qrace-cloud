# Contributing to qrace-cloud

**This project does not accept pull requests from the general public yet. Its core developers develop it.**

[Chalmers Next Labs AB](https://chalmersnextlabs.se) manages and maintains it on behalf of all contributors. Write to
contact@quantum.chalmersnextlabs.se.

## Layout

| Folder | What is in it |
| --- | --- |
| `ui` | The web pages, in React |
| `api` | The cloud, `qrace-cloud`: accounts, projects, bookings and jobs. It serves the pages too. In Rust |
| `runner` | The runner, `qrace-runner`: runs jobs on a chip and calibrates it. In Rust |
| `docs` | The documentation, one [mdBook](https://rust-lang.github.io/mdBook/) for all three |
| `tools` | The packages, the version, the notices and the drawings |
| `plans` | What is planned in detail, for items of the roadmap that are too long for it |

How each is built is in its design: [the pages](./docs/src/pages/design.md), [the cloud](./docs/src/cloud/design.md) and
[the runner](./docs/src/runner/design.md). The three meet over the network only: the pages ask the cloud's API, and a runner
connects to the cloud. So `api` and `runner` are Cargo workspaces of their own, and neither uses code of the other.

What one calls from a program is not here but in the toolkit, [qrace](https://github.com/qrace-org/qrace). The runner takes
`qrace-control`, `qrace-tuner` and `qrace-twin` from it. To change both at once,
have Cargo take them from a checkout of it beside this one, without a change to any file:

```shell
cargo --config 'paths=["../../qrace"]' test
```

## Set up

You need [Rust](https://rustup.rs) 1.94 or later with a C compiler, and Node 22.18 or later. Docker is for the tests on PostgreSQL
and for the packages. This builds all three, and starts them with a simulated chip and a sign-in that believes any email:

```shell
(cd ui && npm ci && npm run build)
(cd api && cargo build)
(cd runner && cargo build && pkg/share.sh target/debug/share/qrace-runner)
cd ui
QRACE_PROGRAMS="$PWD/../api/target/debug:$PWD/../runner/target/debug" npm run cloud
```

Open <http://127.0.0.1:8031> and sign in with any email; you are an administrator as `ada@example.com`. Ctrl+C stops it all and
deletes what it kept. The first build of the runner takes a few minutes.

## Tests

Run those of what you change, such as `cargo test jobs` after a change to the jobs, and one package after a change to
its scripts. Everything runs once, before a branch is merged into `main`. GitLab and GitHub do the same: a push runs the tests
of the folders that it touches, and a pipeline that is started by hand, or by a tag, runs everything. Nothing runs on a
schedule.

| Folder | Commands |
| --- | --- |
| `ui` | `npm run lint`, `npm run check:api`, `npm run build`, `npm test -- --run` |
| `api`, `runner` | `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` |
| `api`, if a statement of SQL changes | `scripts/test-postgres.sh`, which runs the tests again on PostgreSQL, in a container |
| `runner`, if the executor changes | `cargo test --release --locked executor::recalibration -- --ignored`, a calibration through every node |
| `api`, `runner`, if what they store or log of a job changes | `cargo test --locked traces -- --ignored` in `api`, which looks for it at each stage of a job, as below |
| `docs` | `docs/build.sh`, which also checks the links and the drawings |

**The pages in a browser** are tested against a cloud and a runner, which the tests start. This runs all three in the images of
the CI, so it needs only Docker and the built pages:

```shell
(cd ui && npm ci && npm run build)
ui/playwright/docker.sh
```

The name of a test after it, as `run` or `bookings`, runs that one only. If a test fails, its trace is in `ui/test-results`, and
what the cloud and the runner logged is in `ui/test-results/programs`. To do without Docker, install the browser and build the
programs:

```shell
cd ui
npx playwright install chromium
QRACE_PROGRAMS="$PWD/../api/target/debug:$PWD/../runner/target/debug" npm run e2e
```

**What is stored of an encrypted project** is tested with both programs too. The test ends them at each stage of a job, as if the
power had failed, and looks for the circuits and results in all that they have written. It needs the runner of the checkout, or the
folder of another that `QRACE_PROGRAMS` names, and about a minute. `scripts/test-postgres.sh traces -- --ignored` has both use
PostgreSQL:

```shell
(cd runner && cargo build --locked && pkg/share.sh target/debug/share/qrace-runner)
cd api
cargo test --locked traces -- --ignored
```

**The pictures of the pages** in the documentation are taken of the same cloud, in about five minutes, with `npm run pictures`
instead of `npm run e2e`. It needs [ffmpeg](https://ffmpeg.org). Take them again when a page that they show looks different.

**Speed and memory of the runner** are compared with those of a commit by `runner/dev/compare_performance.sh origin/main`. It fails
if a measure is more than a tenth worse. Run it for a change that may touch them.

## The pages

To see each change as you save it, start a cloud that expects people at the address of the development server, and that server in
another terminal. It is at <http://127.0.0.1:5173>:

```shell
npm run cloud -- http://127.0.0.1:5173
npm run dev
```

After a change of the API, `npm run generate:api` writes its types again.

### Words

The pages are an interface, not a text to read:

- **Names** are the standard ones that people know from GitHub or Google Cloud. Menu items, headings, tabs, columns and labels are
  one word, or two if one would be unclear. What the page says already is not said again: a chip's page has "Parameters", not
  "Chip parameters".
- **A heading says by itself what is open**: "Time request", not "Time". Above a name that somebody gave stands what it is the
  name of, as "Project" in a `RecordTitle`, and a question says it too: "Delete token “Laptop”?".
- **No sentence** stands below a heading, a field or a button. What someone could not know goes in an `InfoTooltip`.
- **What stays visible** are errors, what happens if something that cannot be undone is confirmed, in one sentence, and that a
  new token is shown once.
- **Buttons** are verbs. Known icons, such as copy, close and more (⋯), may stand alone, with a tooltip and a label for screen
  readers.
- **Data** goes in columns, as Type, Project and Amount, and never in a sentence. An empty list says "No tokens".
- **Numbers and times** are short: "2 h", "5 min ago". There is no full stop after labels and short messages.
- **The privacy policy** is a document, so it has sentences and paragraphs, as only the tutorials do beside it. Who changes what is
  kept about people, sent to others or logged changes it too.

### Tutorials

Each tutorial of the page Run is a folder in `ui/tutorials`, in the order of their names. Its `README.md` begins with its level
(`beginner`, `intermediate` or `expert`) and its title, and ends with "Ideas to try". A link to one of its programs that is a
paragraph by itself shows the program.

- It suggests, and never checks or limits what people write.
- Its programs need two qubits at most, so that they run on any chip. Where a chip matters, as in the names of frames, the text
  says what to change.
- `ui/playwright/tutorials.spec.ts` runs every program on the simulated chip. Give it the outcome that the text promises.
- Have somebody of its level read it and try its ideas before it is merged.

## The cloud

- Everything of the API is below `/api/v1`. What is there may gain fields and routes, and loses none: what breaks a program goes
  to `v2`.
- An error is `{"detail": "..."}`, with the status that fits.
- It is on the open internet: a new route gets a test that a stranger, and a user of another project, are refused.
- `openapi/openapi.json` describes the API. A test fails when it is out of date; write it again with
  `QRACE_UPDATE_OPENAPI=1 cargo test --test tests openapi`, and look at what changed.
- A change to the tables is a new file in `migrations`. One that has been released is never changed.
- The same statements run on SQLite and PostgreSQL, so a column is `TEXT`, `BIGINT` or `DOUBLE PRECISION`. A time is a `BIGINT`
  of milliseconds since 1970, and yes or no a `BIGINT` of 1 or 0.
- What reads and then writes does so in one transaction of `Db::begin`.

## The runner

Keep what others see of it: its REST API, its events, its settings and its files. The cloud and the clients rely
on them. A change to any of them is in the changelog, under `Changed`.

What the cloud and the runner say to each other changes on both sides in one commit. The browser tests of `ui` run the two
together.

| Task | Where |
| --- | --- |
| New endpoint | a route in `src/http/routes/`, its entry in `openapi/openapi.json`, which is written by hand, and a test in `tests/interface/` |
| New setting | a field of `DeviceSettings` in `src/libs/config/settings.rs`, and its line in `examples/env.example`, with what it does |
| New table | the queries in the service that owns it, `src/services/<service>/`, and a new revision in `src/libs/db/migrations.rs` with its SQL for both databases |
| New event | `src/libs/cloud/events.rs`; see [the events](./docs/src/runner/events.md#changing-an-events-schema) |
| New job stage or scheduling rule | `src/services/jobs/steps.rs` and `queue.rs`, and the order a worker takes them in, `src/cli/worker/dispatcher.rs`; see [the dispatcher](./docs/src/runner/dispatcher.md) |
| New executor | [Executors](./docs/src/runner/executors.md#adding-an-executor) |

A change to how circuits play is also written down in [How circuits run](./docs/src/runner/how_circuits_run.md).

## Code in Rust

The code is its own tutorial. A reader who knows Python and is new to Rust follows it from the top with nothing else to read
first.

**Layout**

1. **Three parts.** The interface is every way a user reaches the program: its routes, `src/http`, and its commands, `src/cli`
   of the runner and `src/program.rs` of the cloud. `src/services` holds what the program is for, a folder for each topic.
   `src/libs` holds what the services use but are not about.
2. **Inward only.** The interface calls services and libs; services call libs, and other services without a cycle; libs call
   neither. A lib that needs a service's behaviour takes it as an argument.
3. **A service owns its data.** The queries of its tables are in its folder.
4. **Routes are declared** in one table, so that a path and the code that serves it stand side by side.
5. **A helper used in one place** is next to it. Once a second component needs it, it moves to a lib.

**Functions**

1. **A function does one thing**, and its name says which. If saying what it does takes an "and", it is two functions.
2. **A public function is a short list of calls**, each to a function named for the one thing it does. A comment that labels a phase
   is a missing function.
3. **Callees are below their callers.** A file runs: constants, types, public functions in the order a caller uses them, then
   private helpers.
4. **A loop or a `match` over a chain** of iterator or `Option` adaptors, unless the chain is one obvious step. One step a line.
5. **Functions and enums over traits and closures.** No trait with one implementation, but the one a lib declares for what it is
   given. Lifetimes, `Arc`, `Mutex` and generic bounds stay in the helpers that need them.
6. **Data is a struct, and state gets a type that owns it.** Own rather than borrow into a struct.
7. **Dependencies arrive as arguments.** Nothing reads a global or the environment, except where a process starts.
8. **Prefer a reputable library to our own code.** The commit that adds our own says why.

**Names and comments**

1. Variables are nouns, functions are verbs, and booleans start with `is_` or `should_`. A type is named for what it means:
   `Booking`, not `Data`.
2. A short doc comment on what others use, where its name does not say it all.
3. A comment says what the code cannot: a constraint, a gotcha, a why. It never restates the code or tells its history. One
   line helps where Rust has what Python does not, such as a lifetime.
4. No banner comments. The name of a test says what it tests.
5. Every source file has the licence header. `unsafe` is forbidden.

## Commits, changelog and roadmap

- One logical change per commit, with its tests, its documentation and its entry in the changelog.
- A commit message has a subject in the imperative, 72 characters at most, and, when the reason is not obvious, a body that says
  why. No attribution footers.
- Every change that a user or an operator notices gets an entry in [CHANGELOG.md](./CHANGELOG.md) under `[Unreleased]`, in
  `Added`, `Changed` or `Fixed`, with the others of its part: cloud, runner, pages. It says in one or two sentences what changed
  and what one would have hit before. The reasoning goes in the commit's body.
- [ROADMAP.md](./ROADMAP.md) lists only what is left to do. The commit that finishes an item deletes it there, and one that finds
  or leaves a gap adds it. A long item has a page in `plans`, which goes with it.
- Branches are merged, and never squashed. [CREDITS.md](./CREDITS.md) keeps every name in it, also when what they wrote is
  written anew.

## Documentation

Write for a reader who is new to it: short sentences, one idea in a paragraph, and an example where it helps.

- **Links** name the file they lead to, as GitHub follows them. `tools/book/prepare.py` makes them links of the site.
- **Drawings** are written in Python, in `tools/drawings`, and never by hand. `python3 tools/drawings` draws them again.
- `mdbook serve docs` shows the site while you write.

## Notices

Each package has the licence and [NOTICE](./NOTICE), which holds the notices of the code that its program is derived from and of
the libraries it is built with. Write it again when a `Cargo.lock` changes, or the CI fails:

```shell
python3 tools/notice/write_notice.py
```

The notices of code that you port go in `tools/notice/own.txt`. Those of the pages' libraries are gathered as the pages are built,
in `licenses.txt`.

## Packages

These build the packages for Debian and Ubuntu in `dist`, and try them in a container:

```shell
(cd ui && npm ci && npm run build)
tools/package/build-linux.sh
tools/package/pack.sh Linux
tools/package/check.sh
```

The last three take the name of a package, such as `qrace-runner`, for that one only. GitHub tries a package when its files change,
and GitLab does not. On a Mac, `tools/package/build.sh`, `tools/package/pack.sh Darwin` and
`tools/package/check-archive.sh` do the same for the archive for macOS.

## Releases

The pages, the cloud and the runner have one version, `{year}.{month}.{patch}` without leading zeros. It is not the toolkit's.
A cloud and a runner of the same year and month work together, so a change to what they tell each other comes with the first
release of a month, never with a later patch.

`.github/workflows/release.yml` makes a release for the tag `v<version>`:

1. Take the toolkit from crates.io, by its version, in `runner/Cargo.toml`: a release that takes it from a commit is refused.
2. Give all three the version with `tools/version.sh <version>`, and its changes a section with a date in the
   changelog. Merge that to `main`.
3. "Run workflow" on GitHub builds and tries the packages, those for macOS if you choose so, and publishes nothing.
4. Push the signed tag, `git tag -s v<version>`. When all tests have passed, the packages are on the release's page, and the
   documentation is published. If the code is at fault and nothing is published yet, mend it and replace the tag, which stops
   what still runs of it.

The tag `v<version>-rc.<number>` makes a candidate in the same way. It is a pre-release with a section of its own in the
changelog, and the documentation leaves it out. The release's own section then gathers the entries of its candidates.
