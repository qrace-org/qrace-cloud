# Plan: calibration by users

Users calibrate a chip as they run circuits on it: with the nodes of the tuner or with nodes of their own, in a booking made for it.
What they find is theirs. Whoever takes a step from here reads this page, [CONTRIBUTING.md](../CONTRIBUTING.md) and the design of
the part that the step changes.

It is meant for version 2027.2.0, as the cloud and the runner tell each other more than in 2027.1.

## What is decided

| Question | Decision |
| --- | --- |
| Who may calibrate | A user, not a project: a project may have thousands of members. An administrator grants it for each chip, and can take it back |
| Whose is the result | The user's, like a job. No administrator can read it, take it over or make it the chip's |
| When | In a booking whose `task_types` has `calibration`. An administrator approves each such booking |
| Who else runs meanwhile | Nobody, also when the chip is idle. The chip's own scheduled calibrations wait too |
| Where | On the chip that the user chooses. A digital twin is one of them, marked as a twin everywhere. Nothing has to run on it first |
| Working together | A booking can be for a project. Then the jobs of all its members have the same priority |
| Configuration | The user edits a copy. It changes nothing for the chip or for others, and limits are not in it |
| A booking that waits for approval | It holds its time, so that nobody is promised the same |
| Calibrating a twin | It needs a booking and its approval, as on the chip |
| Code of users | Never at the runner or the cloud. Analyses of one's own are in JavaScript, in one's own browser. The runner gets numbers |
| Nodes | Mostly data, those of the tuner too |

## How it is today

| | | Where |
| --- | --- | --- |
| Pulses | A project asks, an administrator grants. The runner holds each job to the `[pulse_limits]` of the chip | `api/src/services/accounts/requests.rs`, `runner/src/libs/circuits/limits.rs` |
| Calibration | For administrators. A recipe is a list of the tuner's nodes. What it finds becomes the chip's for everybody | `runner/src/services/recalibration/`, `runner/src/libs/calibrator/` |
| Bookings | For one user. Others' jobs run once the booker was idle for 15 minutes | `runner/src/services/bookings/`, `runner/src/services/jobs/queue.rs` and `agenda.rs` |
| Scheduled calibrations | Run when no job may run, and do not look at bookings | `runner/src/services/recalibration/run.rs`, `run_due` |
| Own nodes | In Rust only, with `Graph::add_node`. The program is data, its sweep and its analysis are functions | `qrace-tuner/crates/tuner/src/nodes/mod.rs` in [qrace](https://github.com/qrace-org/qrace) |
| Twins | A runner with `[simulator.chip]` is a chip of its own. Its pages say "Simulator", but not in the list from which one chooses a chip to run on | `runner/src/libs/executor/twin.rs` |

## 1. One's own work stays one's own

A calibration can only be as private as a job, and a job is less private than it should be:

- An administrator reads every job with its circuits and results: `find_job` in `api/src/http/jobs.rs`.
- An administrator can add anyone to a project, and so themselves, and then reads its files: `get_to_change` in
  `api/src/services/accounts/projects.rs`. The members are told, and it is in the audit.

After this step:

- An administrator sees of another's job only what running the service takes: whose it is, the chip, the project, the times, how it
  ended and how long it ran. They can cancel it. They get neither its name, circuits, counts, files nor error.
- Only the owner of a project lets people in, whether by adding them or by granting their request for membership. Today `decide` in
  `requests.rs` lets any administrator do that too. Only the owner makes someone else the owner, or renames it.
- A project whose owner is disabled or is being deleted gets a new one from an administrator, who can choose only among its members. So
  nobody's work is lost with an owner, and no administrator gets in this way.
- An administrator still gives a project time and storage, and disables it.
- The privacy policy, `docs/src/cloud/administration.md` and both designs say the same.

Two things stay, and the documentation says so. Whoever runs the cloud's server can read what is on it, which
[encryption](encryption.md) is about. And whoever runs the computer of a chip can read the jobs that run there. Administrators say
which computers those are.

## 2. Bookings for a project, and for calibration

A booking gets two fields:

| Field | Values | Default |
| --- | --- | --- |
| `scope` | `individual` or `project`, which then has a `project_id` | `individual` |
| `task_types` | A list of `ordinary` and `calibration` | `["ordinary"]` |

Who runs during a booking:

| | `individual` | `project` |
| --- | --- | --- |
| Ordinary jobs, if `ordinary` is in the list | Those of the booker | Those that any member runs for that project, the oldest first |
| Calibrations, if `calibration` is in the list | Those of the booker | Those of members who may calibrate this chip |
| Jobs of others, without `calibration` | Once nobody of the above ran for `QRACE_RUNNER_MAX_IDLE_TIME`, as today | The same |
| Jobs of others, with `calibration` | Never | Never |

- **The runner knows no projects.** The cloud tells it the project of each job, in the claims for `POST /token`, where it tells
  `is_pulse_allowed` today.
- **Any member can book for a project.** It counts as a booking of theirs for `QRACE_RUNNER_MAX_SLOTS_PER_DAY`.
- **Approval.** A booking with `calibration` is `pending` until an administrator approves it under **Approvals**, where it is a request
  of the kind `booking`. It holds its time meanwhile, so that nobody is promised the same. If nobody decides before it starts, it is
  deleted and the booker is told. One that is moved has to be approved again.
- **The chip's own calibrations**, scheduled or started by an administrator, wait until a booking with `calibration` is over. None starts
  either if the last run of the same recipe took longer than what is left until such a booking. Who has to calibrate at once cancels
  the booking first, and the booker is told.
- **The end.** A calibration that still runs when its booking ends is stopped before its next node, as **Cancel** does. However it
  ends, the couplers are then ramped back to the currents of the chip's calibration. Today the tuner leaves each at the current that a
  node has found for it.
- `Agenda` follows the same rules, so that the estimated start of a job stays right.
- The calendar shows which bookings are for calibration, and which for a project.

## 3. Leave to calibrate

- A request of the kind `calibration` names a chip, not a project. Once granted, the user may calibrate that chip.
- Administrators see it with the user, grant it without a request, and take it back.
- Once it is taken back, the cloud has the runner cancel the user's bookings for calibration on that chip, also one that is under way, and
  their jobs that need leave, whether they wait or run. A runner that is offline is asked when it is back, as when a user is deleted.
- The cloud tells the runner with each call whether the user may calibrate, in what it signs.
- The runner has a setting of its own, `QRACE_RUNNER_IS_CLOUD_CALIBRATION_ALLOWED`, `false` unless set. It also needs the limits of
  [step 5](#limits). So the laboratory decides last, as with pulses.

An administrator can so let most people calibrate a twin, and a few the real chip.

## 4. The twin, marked as one

- `[general_config]` of a runner gets `twin_of`, with the name of the real chip. The device's properties have it too.
- Wherever a chip's name is shown, a twin has the badge **Digital twin**: where one chooses a chip, on its page, on its bookings, and on
  each job, calibration, plot and downloaded file that comes from it.
- `qrace-runner provision` can begin a twin from the files of the real chip: with the frequencies, pulses and coherence times that its
  calibration knows. What no calibration measures, such as noise, it leaves with an example and a comment.
- A twin has its own queue and bookings, so nobody's time on the real chip goes to it.

## 5. A calibration is a job

A user's calibration is a job with `params.calibration` in place of `params.circuits`. So it has an owner, a project that pays, a
place in the queue, a status, a file of results, a download, and an end by deletion or with the account, all without a second
machinery:

```json
{
  "params": {
    "calibration": {
      "nodes": ["rabi_oscillations", "ramsey_correction"],
      "elements": ["q12", "q13"],
      "node_config": { "rabi_oscillations": { "all": { "amplitude_points": 41 } } },
      "start": null
    }
  }
}
```

- `nodes` and `elements` say what runs, and on which qubits or couplers. Without `elements`, on all.
- `start` is what an earlier calibration of the user found in the same project, to go on from. Without it, the run starts from the chip's.
- The result has the data of each node, its fits, and the values found. The pages show it with the graph and plots that
  administrators have today (`ui/src/components/calibration/`), while it runs as well.
- The runner never writes it to the chip's seed or to `<seed>.qrace-tuner.json`.

Some rules for jobs do not fit one that calibrates:

| | A job with circuits, today | A job that calibrates |
| --- | --- | --- |
| When it may run | In any free time | Only in a booking with `calibration`, of its user or of its project. The runner takes it only if there is such a booking, and it fails when the last one is over |
| How long it may wait | A day | Until the last such booking is over |
| Whether it starts | If its estimated time fits before the next booking | If any time is left. It has no estimate before its first node |
| How long it may run | `QRACE_RUNNER_MAX_EXECUTION_TIME`, 600 s | Until the booking ends. What it has found by then is kept |
| What its project pays | The time on the chip | The same, with the time in which it waits for an analysis, as nobody else can use the chip |

### Jobs with a calibration of one's own

An ordinary job can have `params.own_calibration`: the values that a calibration of the user found. Its circuits are compiled with
them, and its readout is told apart with them. Without it, a job uses the chip's, as today.

- It is data that comes with the job, so the runner keeps nothing between jobs, and need not believe it. It may have only the fields that
  nodes of the tuner store, without the currents of couplers.
- **All that the job plays is held to [the limits](#limits)**, its gates too. `check_pulse_limits` looks only at pulses that a circuit itself
  has, as gates are the laboratory's today. With amplitudes and frequencies of the user, they no longer are.
  Pulses that a circuit itself has stay within `[pulse_limits]`, and still need the project's leave for pulses.
- **The limits are measured from the chip's calibration**, never from the job's. Else a user would choose where they begin.
- The compiler (`libs/circuits/compile.rs`) and the discriminator (`libs/results/lda.rs`) take the job's calibration in place of the chip's.
- The currents that park the couplers stay the chip's. A node may find another one and show it, but no such job sets it.
- It needs leave to calibrate that chip, and no booking.
- Beside **Chip** and **Shots**, one chooses **Calibration**: the chip's, or one's own by name. Those of the same project are offered, so
  that what an [encrypted project](encryption.md) has found is not stored in the clear by another.

### A copy of the configuration

| File of the runner | For the user |
| --- | --- |
| `node_config.calib.toml`: what each node sweeps | A copy to edit, sent as `node_config` |
| `device_config.calib.toml`: what is known of the chip before | The rough frequencies and lengths of pulses, as part of the copy. Attenuations are shown and cannot be changed |
| `spi_config.calib.toml`: which output biases which coupler | Not shown. The largest current is among the limits |
| `runner_config.toml`, the hardware and the instruments | Not shown, but for the limits |

- The runner has a list of what a copy may set, and refuses all else by name. What is new in a file is so refused until someone decides.
- The runner gives the copy to begin with at a route of its own, and only to those who may calibrate.

### Limits

A section `[calibration_limits]` in `runner_config.toml` says what the calibration of a user may do. A runner without it refuses them all.

- It has the fields of `[pulse_limits]` with values of its own: a spectroscopy moves a frame further than a job may.
- It also has the most repetitions, points and seconds of a node, and the largest current of a coupler.
- **All that a user's calibration plays is held to it**, also a node of the tuner that they did not change. Each program is checked
  after it is compiled and before it is played.
- **A current is in no program**, so it is checked where it is set: for each that a node sweeps, for one that a node or a script has found
  and the coupler is then parked at, and for those in `start`, which are set as the session opens.
- The tuner has to do both, as it compiles the programs and sets the currents. So it takes the limits as data, in `SessionConfig`. This is
  new in qrace, in all its languages.
- The pages show the limits. Nobody changes them there.

## 6. Nodes as data

In qrace, before step 7. A node becomes two texts, one with its data and one with its program, for the tuner's own 36 as for a
user's:

```toml
name = "my_rabi"
element = "qubit"
program = "my_rabi.qasm"
after = ["qubit_01_spectroscopy"]
needs = ["clock_freqs:f01", "rxy:duration"]
repetitions = 1024

[settings]
amplitude_max = 0.9
amplitude_points = 61

[sweeps.mw_amplitudes]
from = 0.002
to = "amplitude_max"
points = "amplitude_points"

[analysis]
fit = "cosine"
fixed = { phase = 3.141592653589793 }
max_error = { frequency = 0.05 }
min_signal_to_noise = 3

[store]
half_period = "rxy:amp180"
```

- **`element` is one kind, `qubit` or `coupler`, and not a list.** It says how the program is written: for a qubit it drives and reads
  one, for a coupler it needs two qubits and a current. A node for both would be two programs. Which qubits it runs on is another
  question, and a list: `elements` of the run.
- **Sweeps** are `values`, `from`, `to` and `points`, or `around`, `span` and `points`, where `around` names a field of the chip's
  state. A number can be the name of a setting. There are no formulas.
- **Fits** are the models in `crates/tuner/src/fit/models`, a peak and a dip. Each says by name what it finds, as `half_period` of a cosine.
  What lies outside the sweep counts as not found.
- **`builtin`** in place of `fit` names an analysis in Rust. The benchmarks and the discrimination of states keep theirs, as no list of fits
  describes them. The same word stands for the other parts that are algorithms: a sweep, the further inputs of a program
  (`get_inputs`), and a coupler's currents with the search over them (`Search`).
- **The other fields of `Node` are data already**, and get a key each: `outer_sweeps` with `outer_fields`, `reads_from`, `keeps_shots` and
  `keeps_fields`.
- **`element` has a third kind for the tuner's own nodes**, `coupler_fit`: one that measures nothing, and fits what other nodes stored.
- **`caller`** in place of `fit` leaves the analysis to whoever drives the tuner. The run then gives an event with the data, and waits for
  the fits or for word that there are none. It fits the C ABI, which gives events and calls nothing of the caller's.
- **`store`** may name only fields that nodes of the tuner store.
- A user's node may name only the builtins that the tuner lists for that, each with what it needs.
- `Graph` owns its nodes, in place of `&'static Node`, and reads them from text. `add_node` is in all ten languages, with a test in each.

The move changes no result: the comparisons with recorded data and the tune-ups of the twin stay as they are and pass.

## 7. Own nodes in the editor

- A project's files may also be `.toml` and `.js`, beside `.qasm`. A `.toml` has to be a node or a copy of a configuration, and the
  line and the reason are told if it is not. A `.js` is only text to the cloud: it never runs it, and gives it back as plain text.
- The editor has an example for a node, completes its fields, and marks what the runner refuses.
- **Run** of a node runs it as a calibration on the chosen chip. What it needs of other nodes comes from `start` or from the chip.
- `params.calibration` gets `own_nodes`, with the texts. The runner reads them with the tuner and holds them to the limits.
- Whoever wants their nodes for themselves keeps them in their personal project.

## 8. Analyses in one's own browser

A node with `caller` names a script, which fits what the chip measured:

```js
export function analyse({ element, sweeps, i, q }) {
  return { half_period: { value: 0.357, error: 0.001 } };
}
```

1. The runner measures the node, and tells the cloud that the job waits for an analysis.
2. The page gets the data, runs the script for each element, and sends the values.
3. The runner checks that they are finite numbers for fields in `store`, and goes on.

- **Two routes of the API**, one for the data that waits and one for the values. Any program with the user's token can answer, so Python
  on one's own computer, or an extension of VS Code, needs nothing more.
- **Time.** The runner waits 60 seconds unless set otherwise. Without an answer, the node fails as it does when a fit finds nothing. If
  the page is closed, nobody answers.
- **A script of a colleague is a stranger's.** The files of a project are shared, and a script in the page could act as whoever opens
  it. So it runs in a worker inside an `iframe` with `sandbox="allow-scripts"`, from a page with its own security policy that
  allows no connection. It gets the data by message and nothing else, and is stopped after 30 seconds. Tests try to reach the
  cloud, the cookies and the page from it.
- **No libraries from elsewhere**, as it has no connection. It has the fits of the tuner instead, compiled to WebAssembly as the language
  server is.
- **Again** runs the script on data that is there already, without a chip. So one writes it without using up a booking.

## Steps

Each step is useful by itself, and is reviewed, documented and in the changelog before the next begins.

| # | Step | Where | Done when |
| --- | --- | --- | --- |
| 1 | One's own work stays one's own | Cloud, pages | `tests/api/strangers.rs` asks each route as an administrator too, and gets nobody's circuits, results or files. Granting their own request for membership is refused |
| 2a | Bookings for a project | Runner, cloud, pages | Two members run in turn in one booking, and a third user waits |
| 2b | Bookings with `task_types`, and their approval | Runner, cloud, pages | Nothing of others, and no calibration of the chip's own, starts in one |
| 3 | Leave to calibrate, by user and chip | Runner, cloud, pages | Leave for the twin gives none for the chip, and taking it back cancels the user's bookings, also one under way |
| 4 | Twins marked as such | Runner, cloud, pages | A browser test finds the badge wherever the twin's name is |
| 5a | Limits in the tuner | qrace, ten languages, and a release | A program and a current beyond a limit fail before they are played or set |
| 5b | Calibration as a job, with the tuner's nodes | Runner, cloud, pages | A user calibrates the twin, its own values stay, and the same job outside a booking does not run. Taking back the leave stops one that runs |
| 5c | Jobs with one's own calibration | Runner, cloud, pages | The same circuit gives better counts with it on a twin whose own calibration is off. A gate with too large an amplitude is refused |
| 6 | Nodes as data | qrace, ten languages, and a release | All 36 nodes are read from texts, those with algorithms by `builtin`, with the results of before |
| 7 | Own nodes in the editor | Runner, cloud, pages | `my_rabi` above finds the pi pulse of the twin |
| 8 | Analyses in the browser | Runner, cloud, pages | The script finds the same as the fit, and the tests of the sandbox pass |

Step 2b comes with step 3: before there is leave, nobody can book for calibration. Steps 5a and 6 can go on beside the others, as
they are in another repository. [Encryption](encryption.md) comes after step 1 and before step 5b, so that calibrations are encrypted from
their first day.

## Later

- **An extension for VS Code** that signs in to a cloud, whose address one gives, and has what the page Run has. Its analyses are in
  the Python of one's own computer. It uses the routes of step 8.
- **Work in the middle of a job**, as circuit knitting needs: a job that waits for its user between circuits, in the same way as a node
  waits for its analysis.
- **Sharing a calibration** with the members of a project, by its owner.

## Chosen here, and open to change

The table at the top is settled. These are not, and whoever builds a step can take another way if it is better:

- Any member can book for a project, and not its owner only.
- In a booking for a project the oldest job is next, so one member with many jobs can keep the others waiting.
- A calibration takes the time of a project that the user chooses, like a job.
