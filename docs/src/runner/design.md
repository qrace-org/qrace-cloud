# Design of the runner

A map of the runner for contributors: what its parts are, how a job moves through them, and
where to find things in the code. Each topic links to a page in [this folder](.) with the
details. How to set up, test and follow the code conventions is in
[CONTRIBUTING.md](../../../CONTRIBUTING.md).

## What it is

`qrace-runner` is the program beside the instruments. It runs the jobs of one or more quantum devices: those on Qblox clusters
through qrace-control, or simulated ones. It works alone, for clients whose keys an admin has registered, or shares its
devices through a [cloud](cloud.md). The paths are those of the folder `runner`.

| Part | Path | Role |
| --- | --- | --- |
| **API** | `src/http/` | The REST API that the cloud and registered clients call: jobs, bookings, users, device properties, recalibration, switch. It reads each uploaded job's circuits with qrace-control, to refuse what the device cannot run. |
| **Workers** | `src/cli/worker/` | Run each job's stages and the recalibrations, taking them from the SQL database. |
| **Executor** | `src/libs/executor/` | Compiles OpenQASM 3 circuits to the device's native programs and runs them, and recalibrates the device with its calibrator. |

It is one Rust binary, `qrace-runner`, with qrace-control and qrace-tuner linked into it.

## How it fits in

![The processes of qrace-runner and what they talk to](drawings/runner.svg)

The runner and its cloud meet in two places, and the runner opens the connection of each:

1. **The cloud asks the runner** over [the link](./cloud.md), with requests signed with the cloud's key. See
   [Access](./auth.md#how-the-runner-knows-the-cloud).
2. **The runner tells the cloud** what happened (a device started, recalibrated, a job ended) with [events](./events.md).

A program whose key an admin has registered uses the API over HTTP, and the cloud is not told of its jobs. See
[Access](./auth.md#registered-clients).

## A job's journey

![A job's way through the processes](drawings/job.svg)

There is no message queue. A job is a row in the SQL `job` table, and the workers query that
table to decide what to run next, with the booking rules in the query. Workers that have
nothing to do sleep until the API or another worker wakes them with a UDP datagram.

How the stages, the booking rules, wake-ups and timeouts work:
[dispatcher.md](./dispatcher.md). The booking rules as users see them:
[booking_and_queuing.md](./booking_and_queuing.md).

## Code map

The code is in three parts, so that a request can be followed down the tree:

- **Interface**, `src/http` and `src/cli`: every way a user reaches the runner, its HTTP routes
  and its commands.
- **Services**, `src/services`: what the runner is for, a folder for each topic, each owning its
  tables.
- **Libs**, `src/libs`: what the services use but are not about.

```
.
├── src/
│   ├── http/                   # the API: server, router, middleware, request, reply
│   │   └── routes/             # a file a resource, each opening with its table of routes
│   ├── cli/                    # the commands: start, serve, worker, provision and others
│   │   └── worker/             # the dispatcher, which hands the services to the scheduler
│   ├── services/
│   │   ├── access/             # users, request signatures and nonces, job tokens, registered clients
│   │   ├── bookings/           # bookings and their rules
│   │   ├── devices/            # what a device publishes, its switch, what a worker runs it with
│   │   ├── jobs/               # jobs: upload, store, queue, stages, tasks, updates to the cloud
│   │   └── recalibration/      # when recalibrations are due, and running one
│   └── libs/
│       ├── scheduler/          # a worker's loop, wake-ups and time limits
│       ├── supervisor/         # what `qrace-runner start` runs the processes under; systemd
│       ├── circuits/           # reading, refusing and compiling circuits
│       ├── executor/           # running circuits on the clusters or the twin
│       ├── calibrator/         # recalibration with qrace-tuner
│       ├── results/            # result files, memory, discrimination
│       ├── crypto/             # what the jobs of encrypted projects are encrypted with
│       ├── cloud/              # the client of the cloud, the keys, and the events kept for it
│       ├── db/                 # the SQL database: connection, statements, migrations, locks
│       ├── config/             # each device's settings and config files
│       └── validation/         # checking JSON bodies and values
├── openapi/                    # the OpenAPI schema and its pages
├── examples/                   # example configs, which the packages install
├── tests/                      # a folder for each of the parts above, and what several share
│   ├── interface/              # the API and the commands
│   └── fixtures/               # the simulated devices' configs
├── pkg/                        # the service, provisioning, the package's scripts
└── dev/                        # starting the runner of a checkout, and comparing its speed
```

### Following a request

A job upload enters at `POST /jobs` in `http/routes/jobs.rs`. The route reads the form,
checks the job token with `http/middleware/auth.rs`, which asks the access service, and calls
the jobs service's `actions::enqueue`, which stores the job and wakes the heavy worker.

The heavy worker, `qrace-runner worker`, runs `cli/worker/dispatcher.rs` under the scheduler lib. For
each device in turn the dispatcher keeps the jobs and recalibrations right and calls the jobs
service's `steps`, which claim the next job from `queue.rs`, run its stage's task from
`tasks.rs` on the executor lib, and move it on with `stages.rs`. A recalibration due runs
through the recalibration service's `run.rs`. The cloud hears of each change through the jobs
service's `updates.rs`.

### Layers

Dependencies point inward: the interface calls services and libs; services call libs, and
other services without a cycle; libs call neither. A lib that needs a service's behaviour takes
it as an argument: the scheduler runs whatever implements its `Work` trait, which
`cli/worker` gives it.

- A **route** reads its request, checks its caller and calls a service. SQL, the cloud's protocol and
  the executor live below it, and status codes only in `http/reply`.
- A function takes the device's resources as an argument and never reaches for a global. This
  is what lets one process serve several devices, and lets tests swap the executor, through the
  `Executor` trait.

## Runtime

### Processes

`qrace-runner start` runs these as child processes:

| Process | Does |
| --- | --- |
| API | answers HTTP, on a Tokio runtime |
| Heavy worker, one per device | preprocessing, execution and recalibration: the work that needs the instruments |
| Light workers | postprocessing for every device: the work that does not |

A worker that stops, or that `qrace-runner start` kills as stuck, is restarted alone, after a delay
that doubles from 10 s up to 5 minutes while it keeps stopping, so one device's failing heavy
worker leaves the other devices running. The API stopping, or stuck, stops them all, so the
service manager restarts the runner as a whole: the API serves every device, so none is
reachable without it, and systemd then shows, and limits, a runner that keeps failing. See
[dispatcher.md](./dispatcher.md#timeouts-and-stuck-processes).

### Startup

Each process reads each device's settings once, as it starts, and passes them down with what
it opens from them: the database, job store, client of the cloud, keys, and in a heavy worker the
executor.

- The **API** creates each device's folders, migrates the database and schedules the first
  recalibration.
- A **heavy worker** also migrates (it may start first), loads the executor, saves the
  device's properties and calibration and sends them to the cloud.
- Migrations run under a file lock at the storage root, so processes don't race.

### A request's path

1. A request under `/<device>/...` goes to that device; any other path goes to the first
   device.
2. CORS, if a device sets `QRACE_RUNNER_CORS_ORIGINS`.
3. The reply is given the `X-Request-ID` header.
4. The route is given its device's resources, after the cloud's signature, a registered client's or the job
   token is checked ([auth.md](./auth.md)).
5. An error becomes its status code and `detail`.

## Devices

One process tree can serve several devices, one env file each. A device is named by its
`QRACE_RUNNER_DEFAULT_PREFIX`, and everything it owns (jobs, bookings, switch, recalibrations,
executor, files) is keyed by that name. Databases may be shared between devices. How to run
several: [deployment.md](./deployment.md#serve-several-devices-from-one-process).

## Data

**SQL** (`QRACE_RUNNER_BOOKING_DB_URL`, SQLite by default; PostgreSQL works too):

| Table | Holds |
| --- | --- |
| `user`, `booking` | users who have booked or submitted, shared by the devices of the database, and each device's bookings |
| `job` | each device's jobs and their stages |
| `recalibration` | recalibrations done, kept for `QRACE_RUNNER_RECALIBRATIONS_TTL`, running and due |
| `recalibration_result` | what each step of a recalibration found and measured |
| `device_parameters` | each device's properties and calibration |
| `switched_off_device` | devices that are switched off |
| `nonce` | the cloud's and the registered clients' request ids, against replays |
| `cloud_event` | events kept while the cloud was unreachable |

The API and the heavy workers migrate it as they start, recording the revision in
`alembic_version`.
`tests/libs/db/migrations.rs` checks the resulting schema. On SQLite the database runs in WAL mode, so it wants a local disk.

**Files**, under `<QRACE_RUNNER_STORAGE_ROOT>/<device>/`: each job's upload, preprocessed experiments,
[results file](./executors.md#the-results-file) and experiment folder in the executor's data, kept until the job is deleted
or expires; the rest of the executor's data and its lock, the workers' wake-up port files and
the job supervisor log, rotated as `QRACE_RUNNER_JOB_SUPERVISOR_LOG_MAX_BYTES` and
`QRACE_RUNNER_JOB_SUPERVISOR_LOG_BACKUP_COUNT` say.

**Configuration**: each device's env file and the files it names. See
[configuration.md](./configuration.md).

## Limitations

- **The cloud learns late what happened while it was unreachable.** Kept events reach it once it is
  back. A switch made in the meantime reaches it only when switched again.
- **A worker run alone is watched only by systemd.** Outside a unit with `WatchdogSec`,
  nothing restarts a stuck `qrace-runner worker` or `qrace-runner serve`.
- **Nothing ages a waiting job.** Outside bookings, a long job waits while shorter ones
  overtake it, until `QRACE_RUNNER_MAX_EXECUTION_QUEUE_TIME` (a day) fails it.

## Other instruments

The executor and its calibrator are the only parts that drive the instruments. To run a chip on others,
[add an executor](./executors.md#adding-an-executor). [The roadmap](../../../ROADMAP.md) lists what is left to do.

## Further reading

| Page | For |
| --- | --- |
| [dispatcher.md](./dispatcher.md) | how jobs move through the workers: stages, booking rules, wake-ups, timeouts, recalibration |
| [events.md](./events.md) | the events to the cloud, retries, outages, changing their schema |
| [auth.md](./auth.md) | signatures, clients, job tokens, and who may call which endpoint |
| [executors.md](./executors.md) | compiling and running circuits, pulse-level jobs, the simulated chip, adding an executor |
| [how_circuits_run.md](./how_circuits_run.md) | what the runner does to a circuit that can change its results |
| [booking_and_queuing.md](./booking_and_queuing.md) | bookings and queueing as users see them |
| [configuration.md](./configuration.md) | the config files, simulated devices |
| [deployment.md](./deployment.md) | installing and running as a service |
