# Access

Two may ask the runner's API for something: the [cloud](cloud.md) that shares the device, if there is one, and the
[clients](#registered-clients) whose keys an admin has registered. Both sign every request with a private key of their own.

## Between the runner and its cloud

Each has a pair of RSA keys, and the public key of the other.

### How the cloud knows the runner

The runner opens its connections to the cloud: one for [its events](events.md), and one for
[the cloud's requests](cloud.md#what-goes-over-the-link). It signs each with `QRACE_RUNNER_PRIVATE_KEY_FILE`, in these headers:

| Header | Holds |
| --- | --- |
| `x-id` | the device's name |
| `x-request-id` | a new random id |
| `x-timestamp` | the seconds since 1970 |
| `x-signature` | the signature of `<x-id>-<x-request-id>-<x-timestamp>` |
| `x-qrace-job-key` | for the cloud's requests only: the public key for [encrypted jobs](cloud.md#jobs-of-encrypted-projects), in base64 |
| `x-qrace-job-key-signature` | the signature of `<x-id>-<x-request-id>-<x-timestamp>-<x-qrace-job-key>` |

The cloud checks the signature with the public key with which the device was [registered](cloud.md#register-it). It refuses the connection if the
signature is of another key, is too old, or was used before.

### How the runner knows the cloud

The cloud signs each request it makes with its private key:

| Header | Holds |
| --- | --- |
| `x-qrace-user-id` | the user the request is for, or nothing |
| `x-qrace-request-id` | a new random id |
| `x-qrace-timestamp` | the seconds since 1970 |
| `x-qrace-is-admin` | `True` if the user is an administrator of the cloud |
| `x-qrace-is-calibrator` | `True` if the user has leave to calibrate the device, in a request that needs it |
| `x-qrace-signature` | the signature |

- What is signed is
  `<x-qrace-user-id>|<x-qrace-request-id>|<x-qrace-timestamp>|<x-qrace-is-admin, or empty>|<HTTP method>|<URL path>`, so no
  request can be made an administrator's or moved to another route on its way. With `x-qrace-is-calibrator`, `|True` follows.
- The runner checks it with the key in `QRACE_RUNNER_CLOUD_PUBLIC_KEY_PATH`. It refuses a timestamp that is in the future or
  older than `QRACE_RUNNER_CLOUD_NONCE_TTL` seconds.
- It takes each `x-qrace-request-id` once. It writes the id to its database before the route runs, so a request cannot be
  repeated while it is under way, nor after a restart.
- A runner without `QRACE_RUNNER_CLOUD_URL` takes no such request.

## Job tokens

The cloud sends the circuits of a job with a token for that job alone.

- It asks for one with `POST /token`, naming the user, the job's id and its project. The runner adds the user if it does not know them.
- The token is a JWT: its `sub` is the user's id, its `job` the job's id, its `project` the project's, and it expires after `QRACE_RUNNER_JWT_TTL` seconds. The
  runner signs it with `QRACE_RUNNER_JWT_SECRET` and encrypts it with the cloud's public key, so that only the cloud can read it.
- `POST /jobs` takes it as `Authorization: Bearer <token>`, with the job file. The runner refuses the file if its `job_id` is
  not the token's job, or if the job exists already.
- The same token cancels that job (`POST /jobs/{job_id}/cancel`) and downloads its results (`GET /logfiles/{job_id}`).

## Registered clients

A program can use a device without a cloud if an admin of the runner has registered its public key: a person's own
program, or a server that submits jobs for its users. No client is registered by default.

### Register a client

1. The client makes a key pair and keeps the private key to itself. RSA keys of 3072 to 4096 bits are taken.

   ```shell
   (umask 077; openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out lab-laptop.key)
   openssl pkey -in lab-laptop.key -pubout -out lab-laptop.pem
   ```

2. The client gives the admin `lab-laptop.pem`, in a way that lets the admin know whose it is.
3. The admin adds it to the file that the device's `QRACE_RUNNER_CLIENTS_FILE` names:

   ```toml
   [clients.lab-laptop]
   # from this file's folder, or absolute
   public_key_path = "lab-laptop.pem"
   # when the key stops working; register a new one before then
   expires_at = 2027-12-31T00:00:00Z
   # where its requests may come from
   networks = ["10.20.0.0/16"]
   # whether its jobs may be pulse-level; false if left out
   is_pulse_allowed = false
   ```

Setting `QRACE_RUNNER_CLIENTS_FILE` needs a restart. The file itself is read at each request of a client's, so an entry works
as soon as it is saved, and one taken out is refused from its next request on; its jobs that have not ended still
run. The runner does not start with a file it cannot use. One that breaks later refuses every client until it is
mended, with the reason in the log. The file, the keys and the folders they are in may be writable by their owner only
(`chmod go-w`), who should be an admin: whoever can write there can register themselves.

### Cut a client off

Take its entry out of the file. Its jobs that have not ended still run.

**Never give a client's name to another program or person**: they would get the old one's jobs and results.

### What a client may do

| It may | It may not |
| --- | --- |
| submit jobs, and see, cancel, delete and download the results of its own | see the jobs of the cloud's users or of other clients |
| read the device's properties and calibration | book, recalibrate, switch the device off, manage users, or get job tokens |
| ask which devices take it, with `GET /devices` | do anything as an admin |

A client may name the user a request is for, in `x-client-user`. Users of one client do not see each other's jobs. The
runner trusts the client to name the right one, as it does the cloud. It keeps them as `client:<client>:<user>`, or
`client:<client>` where none is named, so they never meet the cloud's users. The cloud is not told of their jobs, but whoever
runs it can see and cancel a job whose id they know.

There is no limit on how many jobs a client may submit.

### How a client signs a request

| Header | Holds |
| --- | --- |
| `x-client-name` | the name it is registered under |
| `x-client-user` | the user it is for, up to 128 letters, digits and `-_.@`; may be left out |
| `x-client-request-id` | a new random id, of the same characters |
| `x-client-timestamp` | the seconds since 1970 |
| `x-client-signature` | the signature, in base64 |

The signature is RSA-PSS with SHA-256 and a salt of 32 bytes, of these lines, joined with `\n`:

```
qrace-client-v1
<x-client-name>
<x-client-user, or empty>
<x-client-request-id>
<x-client-timestamp>
<HTTP method>
<path, its escapes decoded>
<query as sent, without the ?>
<SHA-256 of the body, in lower-case hex>
```

- The body is signed, so a job cannot be swapped on its way.
- The path must start with the device's name, as in `/loke/jobs`, so a request copied from one runner does not hold
  on another. `/devices` is the exception: it only gives names. **Give each runner a name of its own**: of two that
  share a name and a client, each would take the same request once.
- A request is taken once, and for `QRACE_RUNNER_CLOUD_NONCE_TTL` seconds, 300 at most. The client's clock may be up to 30 seconds
  ahead.
- A signature that is not taken is always the same `401`, `user not authenticated`. The reason is in the log only.

### Keep it safe

- **Use HTTPS outside one machine.** Signatures stop a request from being changed or repeated, but circuits and results
  can still be read on the way, and replies are not signed. Put a reverse proxy with a certificate in front.
- **Behind a proxy, limit the networks there too.** The runner sees the proxy's address, so `networks` must hold that
  one, and says nothing of where the client is.
- **One key for each program or person**, with the shortest expiry that is practical, so that one can be cut off alone.
- **Follow the log.** Each signature that is checked is a line of the logger `qrace-runner.clients`, whatever `QRACE_RUNNER_LOG_LEVEL`:
  the client, its user, its address, what it asked for, and why it was refused if it was. While a device is switched
  off, some routes answer `503` before they look at who asks.

## Who may call what

Every path may be prefixed with a device's name (`/loke/jobs`); without one it reaches the first device.
Interactive docs are at `/docs`.
A laboratory can [keep its cloud](cloud.md#what-the-cloud-can-do) from administering the device.
"Client" is a [registered client](#registered-clients), whose paths always start with the device's name.

| Path | Auth | Notes |
| --- | --- | --- |
| `GET /health` | none | `{"status": "ok"}` while the API runs |
| `GET /devices` | client | the names of the devices that take the client |
| `/static-properties`, `/dynamic-properties` | cloud or client | the device's properties and calibration |
| `POST /token` | cloud | a job token; creates the user if new |
| `DELETE /users/{user_id}` | cloud admin | erases the user: deletes them and their bookings that have not ended, keeps their ended bookings and jobs without them, and cancels their jobs that have not ended. It answers while the device is offline, and succeeds for an unknown user, so that the cloud can repeat it |
| `DELETE /users/{user_id}/calibration` | cloud admin | deletes the user's bookings for calibration that have not ended, once their leave is taken back |
| `/bookings` | cloud | create, list, `PUT /{booking_id}` moves one to other times, `/{booking_id}/cancel`, `/config` |
| `/bookings/{booking_id}/approve`, `/decline` | cloud admin | decides on a [booking for calibration](booking_and_queuing.md#bookings-for-calibration) |
| `DELETE /projects/{project_id}/bookings` | cloud admin | deletes the bookings for a project that have not ended, once it is deleted |
| `/jobs` | job token, cloud or client | `POST` uploads (token or client); `GET` lists, `GET`/`DELETE /{job_id}` (cloud or client); `/{job_id}/cancel` (any) |
| `PUT /jobs/{job_id}/key` | cloud | the key of an [encrypted job](cloud.md#jobs-of-encrypted-projects), once the runner has restarted; 412 if it is for another run of the runner, as for an upload |
| `POST /jobs/check` | cloud or client | what is [wrong with circuits](./executors.md), without a job |
| `/logfiles/{job_id}` | job token or client | the job's [results file](./executors.md#the-results-file) |
| `/recalibration` | cloud admin | `/init`, `/cancel`, `/recipes`, `/recipes/{name}/run`, `/runs`, `/runs/{run_id}/nodes`, `/runs/{run_id}/nodes/{place}/results`, `/runs/{run_id}/cancel` |
| `/switch` | cloud admin | `/off`, `/on` |

"Cloud" is a request that the cloud has signed, and "cloud admin" one with `x-qrace-is-admin` too. A job's or booking's
routes also check that the user owns it, or is an admin.
