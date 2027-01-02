# Bookings and the queue

A chip runs one job at a time. Jobs run in the order in which they come, until somebody books the chip: during a booking, the jobs
of the one who booked it go first, or, if it is for a project, the jobs of that project.

People book on the [pages of a cloud](../tutorial.md#4-sign-in) or [from a program](#book-from-a-program). The runner keeps the
bookings, so its rules hold whoever asks. A program with [a key of the runner](auth.md#registered-clients) cannot book.

## Book from a program

The toolkit [qrace](https://qrace-org.github.io/qrace/latest/) books a chip of a cloud for half an hour, an hour from now. It needs
a token that is for no project: on the page **Tokens** of the cloud, choose **None** as its project.

```python
from datetime import datetime, timedelta
from pathlib import Path

from qrace import Provider, QuantumCircuit

token = Path("bob.token").read_text().strip()
provider = Provider("https://cloud.example.com/api/v1", token)
backend = provider.get_backend("sim_2q")

starts_at = datetime.now() + timedelta(hours=1)
backend.create_booking(starts_at, starts_at + timedelta(minutes=30))
```

Once the booking has started, the jobs that you send go first:

```python
project = provider.projects()[0]
circuit = QuantumCircuit(1).h(0).measure_all()
job = backend.run(circuit, shots=1000, project_id=project.id)
print(job.result().get_counts())
```

As the token is for no project, each job names the project whose time it takes. The toolkit
[describes the rest](https://qrace-org.github.io/qrace/latest/sdk/reference/provider.html#bookings): the rules of a chip, and how to
list, move and cancel bookings.

## Basic flow

### Booking the chip

- A booking has a start and an end. It starts now or later, and overlaps no other booking.
- It is for the one who books, or for one of their projects that has time left. Any member can book for a project.
- It can be moved or cancelled until it starts, by the one who booked it or by an administrator. If the new time is refused, it stays
  where it is.
- Its length, and how many a user has a day, are limited by the runner's settings:

| Setting | Default | What it says |
| --- | --- | --- |
| `QRACE_RUNNER_MIN_TIME_SLOT_LENGTH` | 120 | The shortest booking, in seconds |
| `QRACE_RUNNER_MAX_TIME_SLOT_LENGTH` | 21600 | The longest booking, in seconds: 6 hours |
| `QRACE_RUNNER_MAX_SLOTS_PER_DAY` | 1 | How many bookings a user has on a day, in UTC, those for projects included. One that runs past midnight counts on both days |
| `QRACE_RUNNER_MAX_IDLE_TIME` | 900 | After how many seconds without a job of the booker's the chip runs those of others |
| `QRACE_RUNNER_PAST_BOOKING_DAYS` | not set; 365 in the `runner.env` of `provision` | How many days after its end a booking is deleted. Without it, bookings stay |

A cloud has [limits of its own](../cloud/configuration.md#limits) too, such as how far ahead one can book.

### Choosing the next job

Before a job can run, its circuits are compiled, and that says how long it will take. Of the jobs that are ready, the chip runs the
oldest that the bookings allow.

#### When nobody has booked the chip

A job runs if it ends before the next booking starts. One that is too long for that waits, and shorter ones overtake it.

#### During a booking

Here the booker's jobs are, in a booking for a project, those that any member runs for that project, and no others of theirs.

1. The booker's jobs run first, the oldest before the others, if they end before the booking does.
2. Everybody else's wait. Once the booker has had no job running for `QRACE_RUNNER_MAX_IDLE_TIME`, they run too, one at a time, if they
   end before the next booking starts.
3. As soon as the booker has a job ready again, it is next. A job that is running is never stopped for another.

A job that is still running when the booking ends goes on to its end.

### When a job is likely to start

The page of a waiting job says when it is likely to start. The runner goes through the jobs and bookings before it, by the rules
above. It is an estimate:

- The jobs before it may end early, fail or be cancelled, and a booker's new jobs go before it.
- Before a job is compiled, its length is known only roughly, from its circuits and shots.
- There is none while the chip is calibrated. Calibrations that are due later are not counted.

### Bookings for calibration

A booking says what it is for with `task_types`: `ordinary` jobs, as it is unless it says otherwise, `calibration`, or both.

- One for calibration needs leave to calibrate the chip, which the administrators of the cloud give, and
  `QRACE_RUNNER_IS_CLOUD_CALIBRATION_ALLOWED=true` at the runner.
- It is `pending` until an administrator approves it. It holds its time meanwhile, and is deleted if nobody has approved it by its
  start. One that is moved has to be approved again.
- Nothing of others runs in it, also while the booker is idle. The booker's own jobs run if it is for `ordinary` too.
- None of the chip's [recalibrations](#recalibrations) starts in it. None starts before it either if the last of the same recipe took
  longer than what is left until the booking.
- An administrator can cancel it while it is under way, to recalibrate at once. It also ends if the booker's leave is taken back.

### Jobs that fail

Some jobs fail instead of running:

- **Too long for the booking.** A job of the booker that is compiled during their booking fails if it is longer than what is left. Send
  it again once the booking is over.
- **Too long in the queue.** A job that has waited longer than `QRACE_RUNNER_MAX_EXECUTION_QUEUE_TIME`, a day by default, fails.

### Recalibrations

[Recalibrations](configuration.md#calibrators) run when there is no job that may run. They look at the bookings
[for calibration](#bookings-for-calibration) only: one can start during another booking, and the next job of the booker then waits
for its end.

## In the API

A runner describes its API at `/docs`. These are the routes for bookings and jobs; [Access](auth.md#who-may-call-what) says who may
call each, and how a request is signed.

| Route | What it does |
| --- | --- |
| `POST /bookings` | Books the chip |
| `GET /bookings` | Lists the bookings |
| `GET /bookings/config` | Gives the limits of a booking |
| `PUT /bookings/{booking_id}` | Moves a booking |
| `POST /bookings/{booking_id}/cancel` | Cancels a booking |
| `POST /bookings/{booking_id}/approve`, `/decline` | Decides on a booking for calibration. To approve it, the body has its `start_utc` and `end_utc`, so that nobody approves others than they have seen |
| `POST /token` | Makes the token with which a cloud sends one job |
| `POST /jobs/check` | Checks circuits, and makes no job of them |
| `POST /jobs` | Sends a job |
| `GET /jobs`, `GET /jobs/{job_id}` | Lists the user's jobs, or gives one |
| `GET /jobs/{job_id}/estimate` | Says when a waiting job is likely to start |
| `POST /jobs/{job_id}/cancel` | Cancels a job that has not ended |
| `DELETE /jobs/{job_id}` | Deletes a job. One that is running is refused with 409, as only its end says how long it ran |
| `GET /logfiles/{job_id}` | Downloads the results file of a job |

### Examples

These show what is sent and what is answered. The headers that sign a request are left out, as each request needs
[its own signature](auth.md#how-the-runner-knows-the-cloud).

**Book the chip**, with `POST /bookings`. One for the booker alone has no `scope` and no `project_id`:

```json
{
  "start_utc": "2027-01-18T09:00:00Z",
  "end_utc": "2027-01-18T10:00:00Z",
  "scope": "project",
  "project_id": "6f0c1c5e-3a53-4be1-9d5b-0d2f6a1f7c11"
}
```

The answer has the booking's length in seconds too. Its `scope` is `individual` if it is for the booker alone:

```json
{
  "id": "68530559-b54d-4ffe-9f3b-d17bbf141c43",
  "device_name": "sim_2q",
  "user_id": "105f22e1-6b2a-4b0e-a8a1-0c35309cb420",
  "project_id": "6f0c1c5e-3a53-4be1-9d5b-0d2f6a1f7c11",
  "scope": "project",
  "start_utc": "2027-01-18T09:00:00Z",
  "end_utc": "2027-01-18T10:00:00Z",
  "total_duration": 3600.0,
  "task_types": ["ordinary"],
  "status": "approved"
}
```

**Get the token of a job**, with `POST /token`. The cloud chooses the job's id, and names the project that the job is run for:

```json
{
  "user_id": "105f22e1-6b2a-4b0e-a8a1-0c35309cb420",
  "job_id": "17be2242-ebd1-46c4-b249-8bbe018d321c",
  "project_id": "6f0c1c5e-3a53-4be1-9d5b-0d2f6a1f7c11"
}
```

The `access_token` of the answer is encrypted, and [the cloud decrypts it](auth.md#job-tokens) with its private key:

```json
{"access_token": "kVb3Qx0iGm4...", "token_type": "bearer"}
```

**Send the job**, with its circuits in a file, `job.json`:

```json
{
  "job_id": "17be2242-ebd1-46c4-b249-8bbe018d321c",
  "params": {
    "shots": 1024,
    "circuits": [
      {
        "name": "flip",
        "qasm": "OPENQASM 3.0;\ninclude \"stdgates.inc\";\nbit[1] c;\nx $0;\nc[0] = measure $0;\n"
      }
    ]
  }
}
```

The file is uploaded as `upload_file`, with the decrypted token. This needs no signature:

```shell
curl http://localhost:8010/jobs \
  -H "Authorization: Bearer $JOB_TOKEN" \
  -F "upload_file=@job.json;type=application/json"
```

The answer is the job, whose `status` is `pending`. With `/jobs?force_normal_queue=true`, it waits like the jobs of others, also
during a booking of its user.

**Cancel the job**, with the same token as long as it is valid: `QRACE_RUNNER_JWT_TTL` seconds, 900 by default. The reason may be left
out, and the job keeps it as its `cancellation_reason`:

```shell
curl http://localhost:8010/jobs/17be2242-ebd1-46c4-b249-8bbe018d321c/cancel \
  -H "Authorization: Bearer $JOB_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"reason": "The wrong circuit"}'
```

[The dispatcher](dispatcher.md) describes how the workers follow these rules.
