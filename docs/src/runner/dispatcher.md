# The dispatcher: how jobs move through the workers

This page is for contributors who change how jobs are scheduled. The booking rules as users
see them are in [booking_and_queuing.md](booking_and_queuing.md). A worker's loop is the
scheduler lib, `src/libs/scheduler`; what it runs for each device, and in what order, is
`src/cli/worker/dispatcher.rs`; the steps themselves and the queries that claim
jobs are in the jobs service, `src/services/jobs/steps.rs` and `queue.rs`.

The runner has no queue. Each job is a row in the SQL `job` table. When a worker is free, it queries
that table to decide what to run next, with the booking rules written into the query. A
first-in-first-out queue cannot express a rule like "the booker's oldest job that fits in what
is left of their booking".

## A job's stages

Each stage has a queued step (`_Q`) and a working step (`_W`). A worker *claims* a job by
moving it from the queued step to the working step.

![The stages of a job](drawings/stages.svg)

| Stage | Status the cloud sees | What happens |
| --- | --- | --- |
| `PRE_PROC_Q` | `pending` | The API inserts the job and wakes the device's heavy worker. |
| `PRE_PROC_W` | `executing` | A heavy worker compiles the job and replaces its `estimated_duration`, until then a rough one from its circuits and shots, with the right one. |
| `EXEC_Q` | `pending` | The job waits for the booking rule to pick it. |
| `EXEC_W` | `executing` | A heavy worker runs the job on the instruments or the simulated chip. |
| `PST_PROC_Q` | `executing` | The results file is written; the heavy worker wakes the light workers. |
| `PST_PROC_W` | `executing`, then `successful` | A light worker computes the memory, marks the job `successful` and sends it to the cloud. |
| `FINAL_W` | `successful` | The light worker sends the cloud the final job. |

- The job's row holds the job as JSON (`data`) and the columns the dispatcher queries:
  `stage`, `status`, `user_id`, `created_at`, `estimated_duration`, `claimed_at`,
  `executed_at`, `is_booking_excluded` and `results_file`. A job of an
  [encrypted project](cloud.md#jobs-of-encrypted-projects) also has `sealed_key`, and `sealed_for`, the public key of the run of the
  runner that opens it. A claim passes over a job that is for another run, until the cloud gives its key again.
- A job that fails at any stage is marked `failed` with its reason, logged to the job
  supervisor log and sent to the cloud.
- The cloud hears about a job when it fails or is cancelled, when it gets its results and at `FINAL_W`. It is not told of the
  stages in between.
- The stages `REG_Q` and `REG_W` are not used.

## A worker's loop

`Dispatcher::run` loops over the worker's devices. On each pass it looks for work on each
device in turn, and starts the next pass from the device after the last one that ran
something, so a light worker serves every device fairly. It waits only when no device had
anything to do.

![A worker's loop](drawings/worker-loop.svg)

A heavy worker's priorities are: execute, then preprocess, then recalibrate. A recalibration
runs only when the device has nothing to execute or preprocess. While a device is switched
off, its heavy work stops, but its jobs still postprocess.

### Claiming a job

A claim is one transaction: pick the row, set its `stage` to the working step
and `claimed_at` to now, commit. The worker then runs the stage outside the transaction.

Two workers never claim the same row:

- On SQLite, `Db::begin_immediate` starts the transaction with `BEGIN IMMEDIATE`, which
  takes the write lock.
- On PostgreSQL, the query uses `SELECT … FOR UPDATE SKIP LOCKED`, and
  `begin_immediate` takes a transaction-scoped advisory lock, which serializes the
  other reads-then-writes as SQLite's write lock does: a job's updates, a booking's overlap
  check and the claim of an event kept for the cloud.

## Which job executes next

The claim of an execution chooses among the device's `EXEC_Q` jobs that are not cancelled or
failed, oldest first. Every one of them has its `estimated_duration` from preprocessing.

![Which job may run now](drawings/booking-rule.svg)

- **The booker** is a `Holder` (`src/services/bookings/holder.rs`): a user, or a project if the booking is for one. A project
  holds the jobs that are run for it, whoever sends them. The runner knows a project by its id only, which the cloud puts in
  the token of each job.
- **Idle** counts from the later of the booking's start and the end of the booker's last
  execution in it (`executed_at`, or, for one that failed or was cancelled, when it ended).
  The booker is never idle while one of their jobs executes.
- **Other users' jobs during a booking** run one at a time once the booker is idle. Each must
  end before the *next* booking starts, not before the current one ends. One that is already
  running when the booker submits again runs to completion.
- **Outside bookings**, a job longer than the time to the next booking waits, and shorter,
  newer jobs overtake it. Nothing ages a waiting job, so it can wait until
  `QRACE_RUNNER_MAX_EXECUTION_QUEUE_TIME` fails it.
- **`force_normal_queue=true`** on `POST /jobs` sets `is_booking_excluded`: the booker's job
  is treated like anyone else's.
- **Too long for the booking.** When preprocessing ends, a job of the
  active booker, not marked `force_normal_queue`, that is longer than the booking's time left
  fails at once. The booker can then book longer or resubmit with `force_normal_queue`. A job
  preprocessed before the booking starts is not checked; if it does not fit, it waits.
- A job still running when its booking ends runs to completion.
- **In a booking for calibration** no job of others runs, and those of the booker only if it is for `ordinary` jobs too. A
  recalibration is not claimed in one, nor if the last of its recipe that finished took longer than the time until the next
  one (`claim_due` of `src/services/recalibration/store.rs`). A booking that is still pending when it starts is deleted by the
  workers, and the queue takes no notice of it until then.

## Waking the workers

A worker with nothing to do waits (`src/libs/scheduler/wakeups.rs`) on a UDP
socket bound to a free loopback port. The worker writes that port to
`<storage root>/<device>/wakeups/<kind>-<pid>.port`. Whoever adds work reads the port files
and sends each worker an empty datagram, always after committing the change. The worker
drains every datagram that arrived, so a burst of wake-ups costs one pass.

![How a worker is woken](drawings/wakeup.svg)

| Event | Sender | Wakes |
| --- | --- | --- |
| a job submitted | API | heavy |
| a booking created or cancelled | API | heavy |
| a user erased, cancelling their jobs and deleting their bookings | API | heavy |
| a recalibration scheduled | API | heavy |
| a device switched on | API | heavy |
| a job executed | heavy worker | light |
| the key of an encrypted job given again | API | heavy and light |

Cancelling a job wakes no one, because it adds no work.

### The wait's timeout

Nothing sends a datagram when time passes, so each worker computes its own timeout
(`src/cli/worker/dispatcher.rs`):

- A **light worker** waits at most `QRACE_RUNNER_MAX_WORKER_WAIT_TIME` (5 s by default).
- A **heavy worker** with a job in `EXEC_Q` wakes at the next moment the booking rule could
  pick a different job: the active booking's end, the booker turning idle, or the next
  booking's start. It still waits at most `QRACE_RUNNER_MAX_WORKER_WAIT_TIME`.

That cap also bounds everything nothing announces: a due recalibration, a dead worker's job
reaching its timeout, and a lost datagram.

A starting worker deletes the port files of dead processes; a stopping one deletes its own.
A SIGTERM wakes the worker, so that it stops after the current stage instead of waiting out
its timeout.

## Timeouts and stuck processes

| Problem | What catches it |
| --- | --- |
| A stage runs too long | The limit, `QRACE_RUNNER_MAX_PREPROCESSING_TIME`, `QRACE_RUNNER_MAX_EXECUTION_TIME` or `QRACE_RUNNER_MAX_POSTPROCESSING_TIME`, fails the job. 0 means no limit. A stage that cannot be interrupted, as a long compilation or a wait on a cluster, ends its worker, which `qrace-runner start` restarts at once, after the job is failed. |
| A worker is stuck in a call that never returns | `qrace-runner start` kills the worker when it passes its deadline, and restarts it alone. |
| A worker stops | `qrace-runner start` restarts it alone, after 10 s, doubling up to 5 minutes while it keeps stopping. |
| The API hangs | `qrace-runner start` kills the API after 3 missed `/health` checks in a row, and stops the workers for systemd to restart the runner. |
| `qrace-runner start` itself hangs | systemd's watchdog (`WatchdogSec=60s` in `qrace-runner@.service`) restarts it. |
| A worker died mid-stage | The next pass of any worker fails the job once its working stage is older than that stage's limit. |
| An encrypted job waits for its key too long, at any stage | The same: each pass fails it after `QRACE_RUNNER_MAX_EXECUTION_QUEUE_TIME`. |
| A job waits in `EXEC_Q` too long | Each pass fails jobs older than `QRACE_RUNNER_MAX_EXECUTION_QUEUE_TIME` (a day by default). |

### Worker deadlines

Each worker sends `qrace-runner start` its deadline over its standard input, a socket
(`src/libs/scheduler/deadline.rs`), and `qrace-runner start` checks it every 5 s. The worker moves its deadline as it
goes:

- before a stage: the stage's time limit, plus `QRACE_RUNNER_CLOUD_RESPONSE_TIMEOUT` to tell the cloud, plus a
  minute; no deadline for a stage without a limit;
- at the start of a pass: `QRACE_RUNNER_CLOUD_RESPONSE_TIMEOUT` plus a minute;
- before a wait: the wait plus a minute;
- before its first pass, while it connects to the clusters: `QRACE_RUNNER_MAX_WORKER_START_TIME`
  (10 minutes by default).

A worker past its deadline is killed with `SIGKILL`, since its `SIGTERM` handler could not
run. `qrace-runner start` then restarts it alone, as it does a worker that stopped, after its back-off:
10 s, doubled for each stop in a row up to 5 minutes, and 10 s again after a run of 5
minutes. The
killed worker's job is later failed as overdue.

`qrace-runner start` notifies systemd's watchdog (`WATCHDOG=1`, in `src/libs/supervisor/systemd.rs`) on every check
that finds the API running, a worker waiting to restart or not, so the watchdog restarts the
runner only when `qrace-runner start` itself hangs. A worker run alone as a unit's main process
notifies the watchdog itself, from a thread, while its deadline holds.

### While a device's heavy worker is down

- The API still takes the device's jobs, bookings and recalibrations. Its wake-ups reach no
  one, and the jobs wait in `PRE_PROC_Q` or `EXEC_Q`, which the cloud sees as `pending`.
- The light workers go on postprocessing the device's executed jobs, and fail its job whose
  worker stopped mid-stage once that stage's limit passes, as `timed out`.
- The restarted heavy worker fails the recalibration its predecessor left `started`, then
  takes the waiting jobs on its first pass.

## Cancelling and deleting a job

- **Cancelling** sets the job's status to `cancelled`, which every claim's query excludes. The
  worker reads it every second while the job executes, and stops the sequencers of its clusters.
  Any other stage finishes. The job never reaches postprocessing, and keeps no results.
- **Ending is final.** `JobsStore::mark_ended` writes `successful`, `failed` or `cancelled`
  only to a job that has not ended, checking in the transaction that writes, and
  `JobsStore::update` keeps an ended job's status. So a cancel, a stage's end and a sweep of
  overdue jobs cannot overwrite one another, and the cloud hears of a job's end once.
- **Deleting** cancels the job if it has not ended, then deletes its row. A worker that
  finds the job of its stage deleted drops it and goes on.
- **Deleting** and **expiry** delete the job's files too: its upload, its preprocessed
  experiments, its results, and its experiments' folder in the executor's data, which
  preprocessing records on the row (`experiment_folder`) before it compiles.
- **Expiry**: an ended job's row is deleted `QRACE_RUNNER_JOBS_STORE_TTL` seconds after it was last
  written, by the next worker pass. A job that has not ended is kept,
  as it may wait unwritten at a stage whose time limit is 0.

## Recalibration

A recalibration is a row of the `recalibration` table: `scheduled` with a `due_at`, then
`started`, then `finished`, `failed` or `cancelled`. Its `recipe` is the name of the
[recalibration recipe](./configuration.md#recalibration-recipes) it runs, NULL being the full
recalibration. Each of them has a schedule of its own.

- **Scheduling** the full recalibration replaces its scheduled rows and stops the running one
  from repeating; recipes' rows are left alone. The new row is due now unless given a time, and
  repeats every `QRACE_RUNNER_DEFAULT_RECALIBRATION_INTERVAL` unless given an interval. The API
  schedules one at every start, due now or, without `QRACE_RUNNER_SHOULD_RECALIBRATE_AT_START`, an
  interval later, unless the one already scheduled is due sooner; stopping leaves it scheduled.
- **Recipes' schedules follow the config** at every start of the API. Each scheduled recipe
  gets one repeating row, due an interval later; one that is there already is kept, or, where
  the interval changed, takes the new one and is due no later than an interval from now. The
  scheduled rows of recipes no longer configured are deleted, as are the repeating ones of a
  recipe made manual, and a run under way of either does not repeat. A run queued by hand is
  kept while its recipe is configured.
- **Running by hand** (`POST /recalibration/recipes/{name}/run`) queues a row due now that
  does not repeat, at most one of a recipe queued or under way.
- **Running**: a heavy worker starts the earliest due row, of any recipe, and inserts the next
  one of its recipe an interval later, in one transaction. It runs under the executor lock and
  `QRACE_RUNNER_MAX_RECALIBRATION_QUEUE_TIME`, one at a time for a device. A row of a recipe that the
  worker's config does not have ends `failed`, and schedules no next.
- **Its nodes** are on the row, in `nodes`: the status and the times of each, the nodes it runs after, the qubits or couplers it runs
  for, and those that it did not calibrate. The worker writes them as each node starts and ends, and
  `/recalibration/runs/{run_id}/nodes` gives them. A node is `skipped` where nothing is left to run it for, or where the run ended
  before it.
- **What a node found** is a row of the `recalibration_result` table: the fits of each qubit or coupler or why it failed, and what was
  measured with the fitted curve, at most three lines of it. Of single shots, it has their share in each state, or 100 of each state
  where the node tells the states apart. `/recalibration/runs/{run_id}/nodes/{place}/results` gives it. All that
  was measured is in the tuner's files in `executor_data`.
- **Cancelling** (`POST /recalibration/runs/{run_id}/cancel`) ends a scheduled row `cancelled`. For
  a started one it sets `is_cancel_requested`, which the worker reads every second while the
  run lasts, and stops the tuner before its next node, or a coupler node before its next
  current. The row ends `cancelled`, and nothing of the run is saved or sent. The next row
  scheduled as it started stays.
- **The result** is saved as the device's calibration, sent to the cloud as `recalibrated`, and
  written to the calibration seed file so a restart keeps it. Later jobs use its frequencies,
  and the light workers discriminate with it.
- **Abandoned rows**: a starting heavy worker fails rows left `started` by a worker that
  stopped, unless another heavy worker holds the executor
  lock.
- **Expiry**: an ended row is deleted, with what its nodes found, `QRACE_RUNNER_RECALIBRATIONS_TTL` seconds after it ended, by the
  next worker pass; the last ended row of each recipe, and of the full recalibration, is kept.

## The executor lock

A file lock in the device's `executor_data` folder. It keeps a device's preprocessing,
executions and recalibrations from running at the same time on its instruments, in case two
heavy workers serve the same device.
