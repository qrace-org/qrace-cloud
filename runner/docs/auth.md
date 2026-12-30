# Authentication and Authorization

Most of the heavy lifting for authentication is carried out by [MSS](https://github.com/tergite/tergite-frontend).
Have a look at the [MSS auth documentation](https://github.com/tergite/tergite-frontend/blob/main/docs/auth.md)
to understand the authentication flow.

## Authentication between backend and frontend

### How MSS authenticates backends

The backend should be able to send events like 'initialized', 'recalibrated', 'job_updated', along with fresh data like
device parameters, calibration data and job results.

- In order for only authentic backends to send data to MSS, we use the backend's `QRACE_BACKEND_PRIVATE_KEY_FILE` (RSA) PEM file to sign
  websocket connections to MSS.
- MSS on the other end has the public key of each backend, at its `[[backends]]` entry's `public_key_path`, and a list of
  all allowed backends in its config file.
- Each websocket connection to the `/devices/ws/{device-name}` must have a number of custom headers and a signature
    - `x-id` (contains name of device)
    - `x-request-id` (contains random secret that is always different for each request)
    - `x-signature` (contains the signed `<x-id>-<x-request-id>-<x-timestamp>`)
    - `x-timestamp` (contains the timestamp when the signature was made. the signature is valid for only a given time-to-live)
- MSS checks this signature using that backend's public key.  
  It must have been generated with the private key of the device of the given `{device-name}` and it must not be expired.  
  Otherwise, the connection is rejected.

### How the backend authenticates MSS

MSS should be able to send data and request for other data from the backend. 

- In order for only authentic MSS to talk to the backend, MSS uses its private key (RSA) PEM file to sign a secret
- The secret is attached to the headers of the request. The request must have at least the following headers
    - `x-mss-user-id` (contains id of the user who from whom the original request to MSS was made, or none if no user was involved)
    - `x-mss-request-id` (contains random secret that is always different for each request)
    - `x-mss-signature` (contains the signed secret)
    - `x-mss-timestamp` (contains the timestamp when the signature was made. the signature is valid for only a given time-to-live)
    - `x-mss-is-admin` (contains the 'True' if the user, from whom the original request in MSS came)
- The signed secret is `<x-mss-user-id>|<x-mss-request-id>|<x-mss-timestamp>|<x-mss-is-admin, or empty>|<HTTP method>|<URL path>`,
  so the headers cannot be given admin or moved to another route
- The backend validates this signature using MSS's public key at `QRACE_BACKEND_MSS_PUBLIC_KEY_PATH`. It rejects requests with invalid
  signatures, and those whose timestamp is in the future or older than `QRACE_BACKEND_MSS_NONCE_TTL` seconds.
- The backend accepts each `x-mss-request-id` once: it claims the nonce in its SQL database, for `QRACE_BACKEND_MSS_NONCE_TTL` seconds,
  before the route runs, so a request cannot be replayed while it is in flight, nor after the backend restarts.

## Job tokens

A user's SDK uploads a job to the backend directly, not through MSS, so it needs a credential of its own.

- MSS asks for one with `POST /token`, signed as above, naming the user and the job's id.
- The backend creates the user if it does not know them, and returns a JWT for that job alone: its `sub` is the user's id, its
  `job` the job's id, and it expires after `QRACE_BACKEND_JWT_TTL` seconds. It is signed with `QRACE_BACKEND_JWT_SECRET` and encrypted with
  MSS's public key, so that only MSS can read it.
- MSS decrypts the token and hands it to the user, whose SDK sends it as `Authorization: Bearer <token>` with the job
  file to `POST /jobs`. The backend refuses the upload if the file's `job_id` is not the token's job, or the job exists already.
- The same token cancels that job (`POST /jobs/{job_id}/cancel`) and downloads its log file
  (`GET /logfiles/{job_id}`) without MSS; the other job routes take MSS's signed headers.

## Registered clients

A program can use a device without MSS if an admin of the backend has registered its public key: a person's own
program, or another frontend that submits jobs for its users. No client is registered by default.

### Register a client

1. The client makes a key pair and keeps the private key to itself. RSA keys of 3072 to 4096 bits are taken.

   ```shell
   (umask 077; openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out lab-laptop.key)
   openssl pkey -in lab-laptop.key -pubout -out lab-laptop.pem
   ```

2. The client gives the admin `lab-laptop.pem`, in a way that lets the admin know whose it is.
3. The admin adds it to the file that the device's `QRACE_BACKEND_CLIENTS_FILE` names:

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

Setting `QRACE_BACKEND_CLIENTS_FILE` needs a restart. The file itself is read at each request of a client's, so an entry works
as soon as it is saved, and one taken out is refused from its next request on; its jobs that have not ended still
run. The backend does not start with a file it cannot use. One that breaks later refuses every client until it is
mended, with the reason in the log. The file, the keys and the folders they are in may be writable by their owner only
(`chmod go-w`), who should be an admin: whoever can write there can register themselves.

### Cut a client off

Take its entry out of the file. Its jobs that have not ended still run; an MSS admin stops them with
`DELETE /users/client:<client>`, and the same for each of its users, `client:<client>:<user>`.

**Never give a client's name to another program or person**: they would get the old one's jobs and results.

### What a client may do

| It may | It may not |
| --- | --- |
| submit jobs, and see, cancel, delete and download the results of its own | see the jobs of MSS's users or of other clients |
| read the device's properties and calibration | book, recalibrate, switch the device off, manage users, or get job tokens |
| ask which devices take it, with `GET /devices` | do anything as an admin |

A client may name the user a request is for, in `x-client-user`. Users of one client do not see each other's jobs. The
backend trusts the client to name the right one, as it does MSS. It keeps them as `client:<client>:<user>`, or
`client:<client>` where none is named, so they never meet MSS's users. MSS is not told of their jobs, but its admins
can see and cancel a job whose id they know, and see the clients' users in `GET /users`.

There is no limit yet on how many jobs a client may submit, and none of MSS's applies.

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
- The path must start with the device's name, as in `/loke/jobs`, so a request copied from one backend does not hold
  on another. `/devices` is the exception: it only gives names. **Give each backend a name of its own**: of two that
  share a name and a client, each would take the same request once.
- A request is taken once, and for `QRACE_BACKEND_MSS_NONCE_TTL` seconds, 300 at most. The client's clock may be up to 30 seconds
  ahead.
- A signature that is not taken is always the same `401`, `user not authenticated`. The reason is in the log only.

### Keep it safe

- **Use HTTPS outside one machine.** Signatures stop a request from being changed or repeated, but circuits and results
  can still be read on the way, and replies are not signed. Put a reverse proxy with a certificate in front.
- **Behind a proxy, limit the networks there too.** The backend sees the proxy's address, so `networks` must hold that
  one, and says nothing of where the client is.
- **One key for each program or person**, with the shortest expiry that is practical, so that one can be cut off alone.
- **Follow the log.** Each signature that is checked is a line of the logger `qrace-backend.clients`, whatever `QRACE_BACKEND_LOG_LEVEL`:
  the client, its user, its address, what it asked for, and why it was refused if it was. While a device is switched
  off, some routes answer `503` before they look at who asks.

MSS's key is still needed to start the backend, though MSS need not be running.

## Who may call what

Every path may be prefixed with a device's name (`/loke/jobs`); without one it reaches the first device.
Interactive docs are at `/docs`.
"Client" is a [registered client](#registered-clients), whose paths always start with the device's name.

| Path | Auth | Notes |
| --- | --- | --- |
| `GET /` | MSS | a greeting, for MSS to check its signature |
| `GET /health` | none | `{"status": "ok"}` while the API runs |
| `GET /devices` | client | the names of the devices that take the client |
| `/static-properties`, `/dynamic-properties` | MSS or client | the device's properties and calibration |
| `POST /token` | MSS | a job token; creates the user if new |
| `/me` | MSS | `GET` the user's profile; `DELETE` erases the user, as `DELETE /users/{user_id}` does |
| `/users`, `/users/{user_id}` | MSS admin | create, list; `DELETE /users/{user_id}` erases the user: deletes them and their bookings that have not ended, keeps their ended bookings and jobs without them, and cancels their jobs that have not ended. It answers while the device is offline, and succeeds for an unknown user, so that MSS can retry it |
| `/bookings` | MSS | create, list, `PUT /{booking_id}` moves one to other times, `/{booking_id}/cancel`, `/config` |
| `/jobs` | job token, MSS or client | `POST` uploads (token or client); `GET` lists, `GET`/`DELETE /{job_id}` (MSS or client); `/{job_id}/cancel` (any) |
| `POST /jobs/check` | MSS or client | what is [wrong with circuits](./executors.md), without a job |
| `/logfiles/{job_id}` | job token or client | the job's [results file](./executors.md#the-results-file) |
| `/recalibration` | MSS admin | `/init`, `/info`, `/cancel`, `/recipes`, `/recipes/{name}/run`, `/runs`, `/runs/{run_id}/cancel` |
| `/switch` | MSS admin, or MSS for `/status` | `/off`, `/on`, `/status` |

Admin-only routes require `x-mss-is-admin`. A job's or booking's
routes also check that the user owns it, or is an admin.
