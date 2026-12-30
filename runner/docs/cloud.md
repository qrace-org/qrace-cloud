# Sharing a device through a cloud

A [`qrace-cloud`](https://github.com/qrace-org/qrace/tree/main/qrace-cloud) shares devices over the internet. The backend
connects to it, and it never connects to the backend, so the laboratory opens no port.

```
  the laboratory                                     the internet
  qrace-backend ──── events ──────────────────────►  qrace-cloud
                ──── opens the link ─────────────►
                ◄─── requests, over the link ─────
```

- **Events** say what the device is and how its jobs go, as [they do to MSS](mss_events.md).
- **The link** is a connection that the backend opens and keeps open, a websocket. On it the cloud sends requests: a job, a
  booking, a cancellation. They are the requests that MSS makes over HTTP, [signed in the same way](auth.md), and the same
  API answers them by the same rules. A request that the cloud did not sign gets nothing.

## Set it up

1. Give the cloud's administrator the device's name, `QRACE_BACKEND_DEFAULT_PREFIX`, and the public half of its key:

   ```shell
   openssl pkey -in private-backend-key.pem -pubout -out loke.pem
   ```

2. Save the cloud's public key, and name it and the cloud in the device's settings:

   ```shell
   curl https://cloud.example.com/api/v1/public-key -o public-cloud-key.pem
   ```

   ```shell
   QRACE_BACKEND_CLOUD_URL=https://cloud.example.com/api/v1
   QRACE_BACKEND_MSS_PUBLIC_KEY_PATH=public-cloud-key.pem
   ```

3. Restart the backend. Its log says `loke is linked to its cloud`.

A link that is lost is opened again after a second, and then ever later, up to `QRACE_BACKEND_MSS_MAX_RECONNECTION_DELAY`.
A cloud without `https` is refused, but for one on the same machine.

A device has one frontend: this cloud, or a tergite-frontend.

## What the cloud can do

A backend believes its cloud, as it would tergite-frontend. The cloud says who a user is, whether they are an administrator and
whether they may send pulses. So whoever runs the cloud, or breaks into it, can

- run any job, with pulses too, within the limits of the device's configuration,
- see every job and what it measured, and cancel and delete it, also those of [clients with keys](auth.md),
- see and cancel every booking,
- make and delete users, and make them administrators of the device,
- switch the device off and on, and recalibrate it.

It gets nothing else of the laboratory: it reaches this API only, and no other program or file. Connect a device only to a
cloud whose operators you would let do this.

To end it, take `QRACE_BACKEND_CLOUD_URL` out, name another key in `QRACE_BACKEND_MSS_PUBLIC_KEY_PATH`, as the backend believes
whatever that key has signed, and restart the backend.

## What goes over the link

A text message is the head of a request, or of its answer, in JSON:

```json
{"id": "8d1f…", "method": "GET", "path": "/loke/jobs/52e7…", "headers": {"x-mss-user-id": "…"}}
{"id": "8d1f…", "status": 200, "headers": {"content-type": "application/json"}}
```

Its body follows in binary messages: the 16 bytes of the id, then a piece of 64 KiB at most. A message with the id alone ends
the body, and there is one also if the body is empty. The messages of several requests may be mixed. An answer that has no
end broke off, and is not to be used. Each side ends a websocket on which it has heard nothing for a minute; the backend
sends a ping every 20 seconds.
