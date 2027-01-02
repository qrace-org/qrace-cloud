# Events to the cloud

A runner tells its [cloud](cloud.md) what happens, with events over a websocket of the cloud's, `/devices/ws/{device}`. The
code is in `src/libs/cloud`. A runner without a cloud sends no events and keeps none.

The cloud keeps users, projects, chip time and the job's record. The runner keeps the bookings, its own
copy of the users who have booked or submitted, the jobs it runs and the device's parameters.

## The events

Each event is one JSON text frame:

```json
{"id": "<uuid>", "name": "<event>", "data": { ... }}
```

The cloud answers each one with:

```json
{"id": "<the event's id>", "status": "success" | "error", "detail": "<reason>"}
```

A frame that the cloud cannot read, or names another device's record, gets an `error` reply.
The socket stays open.

| Event | `data` | Sent by | When |
| --- | --- | --- | --- |
| `initialized` | `Device`: the device's properties, with the `pulse_limits` of a device that takes pulse-level jobs, `is_calibration_allowed` if the cloud's users may book it for calibration, and the days for which it keeps a job that has ended, `job_days`, and a past booking, `past_booking_days` | heavy worker | at start, after loading the executor |
| `recalibrated` | `DeviceCalibration`, with the frames and `defcal`s of a device that takes pulse-level jobs | heavy worker | at start, right after `initialized`; after each recalibration |
| `job_updated` | `Job`, whole | the worker running the job; the API, if it is cancelled | when it fails or is cancelled; when it gets its results; at `FINAL_W` |
| `switched_off` | `{"date"}` | API | on `POST /switch/off` |
| `switched_on` | `{"date"}` | API | on `POST /switch/on` |

The `Job` of an [encrypted project](cloud.md#jobs-of-encrypted-projects) has `sealed_result` in place of `result`, and `sealed_reason` in place
of a `failure_reason` or `cancellation_reason` that may quote its circuits. Both are texts that only the key of the job opens. A
reason of the runner's own, such as that a stage timed out, stays as it is.

The cloud never sends requests on the socket. It only answers the runner's events.

## The connections

![The connections to the cloud](drawings/connections.svg)

- **One socket per device per process.** The API, the heavy worker
  and every light worker each hold their own `CloudClient` and socket for a device. The cloud keeps
  them all; they do not displace each other.
- **Opened lazily**, on the first event. The client pings every 20 s and drops a connection
  whose ping goes unanswered for 20 s. The next event reconnects.
- **Kept open by the heavy worker.** Each pass of its loop reopens its device's socket if it
  has closed, as when the cloud restarts, so that the cloud counts the device online again within about
  `QRACE_RUNNER_CLOUD_MAX_RECONNECTION_DELAY`, or once a job or recalibration the worker is busy with
  ends. Its attempts follow the kept events' (below).
- **The URL** is `QRACE_RUNNER_CLOUD_URL`, as `wss://` for `https`, with `/devices/ws/<prefix>` after it.
- **The handshake is signed** with the runner's private key (`QRACE_RUNNER_PRIVATE_KEY_FILE`). See
  [Access](auth.md#how-the-cloud-knows-the-runner) for the headers and what the cloud checks. A
  refused handshake counts as a failed connection attempt.
- **Online and offline.** The cloud shows a device as online while any of its sockets is live and
  it is not switched off. A process that dies without closing its sockets leaves the device
  offline within 90 s.

## Sending an event

`CloudClient::send_event_json` sends an event and waits for its reply as one operation. If the
connection drops before the reply, it reconnects and sends the same event again.

![An event that is sent again after its connection dropped](drawings/event.svg)

| Setting | Default | Meaning |
| --- | --- | --- |
| `QRACE_RUNNER_CLOUD_RESPONSE_TIMEOUT` | 120 s | Deadline for the whole operation, retries included. |
| `QRACE_RUNNER_CLOUD_CONNECTION_MAX_ATTEMPTS` | 5 | Reconnections allowed per event, after the first attempt. |
| `QRACE_RUNNER_CLOUD_CONNECTION_TIMEOUT` | 5 s | Time to open one connection. |
| `QRACE_RUNNER_CLOUD_MAX_RECONNECTION_DELAY` | 60 s | Longest sleep between reconnections. |

- **Errors**: past the deadline or out of attempts, `CloudError::Timeout`. A reply whose status
  is not `success`, `CloudError::Rejected`.
- **At least once.** If the cloud handled an event but its reply was lost, the runner sends it again with
  the same id. Each event carries the whole job, device or calibration, so handling it twice
  leaves the same state.
- **Order** is kept within a process, which sends one event at a time. There is no order
  across processes.
- **Blocking.** The sending worker or route waits for the reply, up to the deadline.

## Proxies

The websocket goes through an HTTP proxy that the environment names, by `CONNECT`, as the
common websocket clients choose it: `ws_proxy` or `wss_proxy`, then `socks_proxy`,
`https_proxy`, and for a `ws://` URL `http_proxy`, in either case, a lowercase name winning.
`no_proxy` lists the hosts and domains reached directly (`*` for all). `all_proxy` is not read, and
SOCKS proxies are not supported.

## When the cloud cannot be reached

Neither a job nor a worker depends on the cloud answering (`send_event`, in
`src/libs/cloud/events.rs`):

- An event that runs out of time or attempts is **kept** as a row of the `cloud_event` table,
  and the worker carries on.
- While a device has kept events, new ones are kept **behind them** without being sent, so
  the cloud gets the device's events in order.
- **Each pass of a worker's loop** sends its devices' kept events first, oldest first, with a
  single connection attempt. After a failure it waits `QRACE_RUNNER_CLOUD_MAX_RECONNECTION_DELAY` before
  trying again. A process claims an event while it sends it, so two processes never send the
  same one; a claim older than twice `QRACE_RUNNER_CLOUD_RESPONSE_TIMEOUT` lapses.
- An event the cloud **refuses** is logged and dropped: sending it again would not change the cloud's
  answer.
- A **switch** is the exception. The API sends it directly, since it is answering the cloud's own
  request. The switch is still recorded, and the route answers 504.

![Events kept until the cloud answers](drawings/kept-events.svg)

## Changing an event's schema

`openapi/openapi.json` publishes the events (`DeviceEvent`, with what each one carries)
and the cloud's `EventResponse`. The cloud may be of an older or a newer version than the runner, so they are a contract:

- **Nothing undeclared is sent.** The device, calibration and job models declare every field
  they send and drop any other.
- **Changes are additive.** A new field is optional with a default, so a cloud without it
  ignores it and an older runner without it is still read. A field is never renamed, retyped or
  removed in one release: it is deprecated for one release first.
- **In order**: add the field here and in the spec, then in the cloud, in the folder `api`.
