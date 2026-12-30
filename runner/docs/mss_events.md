# Talking to MSS

The backend and MSS talk over two channels, one in each direction:

- **MSS → the backend**: signed HTTP calls. See [auth.md](auth.md).
- **The backend → MSS**: events over a websocket of MSS's, `/devices/ws/{device}`. This page
  describes them. The code is in `crates/libs/mss`.

MSS keeps users, projects, QPU seconds and the job's record. The backend keeps the bookings, its own
copy of the users who have booked or submitted, the jobs it runs and the device's parameters.

## The events

Each event is one JSON text frame:

```json
{"id": "<uuid>", "name": "<event>", "data": { ... }}
```

MSS answers each one with:

```json
{"id": "<the event's id>", "status": "success" | "error", "detail": "<reason>"}
```

A frame that fails MSS's validation, or names another device's record, gets an `error` reply.
The socket stays open.

| Event | `data` | Sent by | When |
| --- | --- | --- | --- |
| `initialized` | `Device`: the device's properties, with the `pulse_limits` of a device that takes pulse-level jobs | heavy worker | at start, after loading the executor |
| `recalibrated` | `DeviceCalibration`, with the frames and `defcal`s of a device that takes pulse-level jobs | heavy worker | at start, right after `initialized`; after each recalibration |
| `job_updated` | `Job`, whole | the worker running the job | when it fails; when it gets its results; at `FINAL_W` |
| `switched_off` | `{"date"}` | API | on `POST /switch/off` |
| `switched_on` | `{"date"}` | API | on `POST /switch/on` |

MSS never sends requests on the socket. It only answers the backend's events.

## The connections

![The connections to MSS](drawings/connections.svg)

- **One socket per device per process.** The API, the heavy worker
  and every light worker each hold their own `MssClient` and socket for a device. MSS keeps
  them all; they do not displace each other.
- **Opened lazily**, on the first event. The client pings every 20 s and drops a connection
  whose ping goes unanswered for 20 s. The next event reconnects.
- **Kept open by the heavy worker.** Each pass of its loop reopens its device's socket if it
  has closed, as when MSS restarts, so that MSS counts the device online again within about
  `QRACE_BACKEND_MSS_MAX_RECONNECTION_DELAY`, or once a job or recalibration the worker is busy with
  ends. Its attempts follow the kept events' (below).
- **The URL** is `QRACE_BACKEND_MSS_DEVICE_EVENTS_ENDPOINT`. By default it is `ws://` (or `wss://` for an
  `https` MSS) on the host and port of `QRACE_BACKEND_MSS_MACHINE_ROOT_URL`, path `/devices/ws/<prefix>`. With
  `QRACE_BACKEND_CLOUD_URL`, it is [the cloud's](cloud.md).
- **The handshake is signed** with the backend's private key (`QRACE_BACKEND_PRIVATE_KEY_FILE`). See
  [auth.md](auth.md#how-mss-authenticates-backends) for the headers and what MSS checks. A
  refused handshake counts as a failed connection attempt.
- **Online and offline.** MSS shows a device as online while any of its sockets is live and
  it is not switched off. A process that dies without closing its sockets leaves the device
  offline within 90 s. See tergite-frontend's DESIGN.md.

## Sending an event

`MssClient::send_event_json` sends an event and waits for its reply as one operation. If the
connection drops before the reply, it reconnects and sends the same event again.

![An event that is sent again after its connection dropped](drawings/event.svg)

| Setting | Default | Meaning |
| --- | --- | --- |
| `QRACE_BACKEND_MSS_RESPONSE_TIMEOUT` | 120 s | Deadline for the whole operation, retries included. |
| `QRACE_BACKEND_MSS_CONNECTION_MAX_ATTEMPTS` | 5 | Reconnections allowed per event, after the first attempt. |
| `QRACE_BACKEND_MSS_CONNECTION_TIMEOUT` | 5 s | Time to open one connection. |
| `QRACE_BACKEND_MSS_MAX_RECONNECTION_DELAY` | 60 s | Longest sleep between reconnections. |

- **Errors**: past the deadline or out of attempts, `MssError::Timeout`. A reply whose status
  is not `success`, `MssError::Rejected`.
- **At least once.** If MSS handled an event but its reply was lost, the backend sends it again with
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

## When MSS cannot be reached

Neither a job nor a worker depends on MSS answering (`send_mss_event`, in
`crates/libs/mss/src/events.rs`):

- An event that runs out of time or attempts is **kept** as a row of the `mss_event` table,
  and the worker carries on.
- While a device has kept events, new ones are kept **behind them** without being sent, so
  MSS gets the device's events in order.
- **Each pass of a worker's loop** sends its devices' kept events first, oldest first, with a
  single connection attempt. After a failure it waits `QRACE_BACKEND_MSS_MAX_RECONNECTION_DELAY` before
  trying again. A process claims an event while it sends it, so two processes never send the
  same one; a claim older than twice `QRACE_BACKEND_MSS_RESPONSE_TIMEOUT` lapses.
- An event MSS **refuses** is logged and dropped: sending it again would not change MSS's
  answer.
- A **switch** is the exception. The API sends it directly, since it is answering MSS's own
  call. The switch is still recorded, and the route answers 504.

![Events kept until MSS answers](drawings/kept-events.svg)

## Changing an event's schema

`crates/backend/openapi/openapi.json` publishes the events (`DeviceEvent`, with what each one carries)
and MSS's `EventResponse`. MSS and the SDK generate their models from it, so it is a
contract:

- **Nothing undeclared is sent.** The device, calibration and job models declare every field
  they send and drop any other.
- **Changes are additive.** A new field is optional with a default, so an MSS without it
  ignores it and an older backend without it is still read. A field is never renamed, retyped or
  removed in one release: it is deprecated for one release first.
- **In order**: add the field here and in the spec; then MSS copies the spec
  (its `dev/openapi/sync.sh`), regenerates its models and stores the field; then the SDK
  regenerates its models.
