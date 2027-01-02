# Sharing a device through a cloud

A [cloud](../cloud/design.md) shares devices over the internet. The runner
connects to it, and it never connects to the runner, so the laboratory opens no port.

```
  the laboratory                                     the internet
  qrace-runner ──── events ──────────────────────►  qrace-cloud
                ──── opens the link ─────────────►
                ◄─── requests, over the link ─────
```

- **[Events](events.md)** say what the device is and how its jobs go.
- **The link** is a connection that the runner opens and keeps open, a websocket. On it the cloud sends requests: a job, a
  booking, a cancellation. The API answers them as it does those over HTTP. A request that the cloud did not
  [sign](auth.md#how-the-runner-knows-the-cloud) gets nothing.

## Register it

1. An administrator of the cloud adds the chip, with **New chip** on the page **Chips** or with `qrace-cloud new-chip <name>` on the
   server. Either shows a command with a token, which works once, for 30 minutes.

2. Run that command on the computer beside the chip:

   ```shell
   sudo qrace-runner register --url https://cloud.example.com --token qrace_reg_loke.x7Yq… --fingerprint 9f3c…
   ```

   Without `--token`, it asks for the token, which then stays out of the shell's history. If this computer has no instance of the
   chip's name, one is made first, with the same `--device` and `--port` as for [`provision`](deployment.md#install-as-a-service).
   Settings in another place are named with `--env-file`.

3. Configure a new instance for its chip, as [Deployment](deployment.md#install-as-a-service) says, and start it. If it was running
   already, restart it:

   ```shell
   sudo systemctl enable --now qrace-runner@loke
   ```

   Its log says `loke is linked to its cloud`, and the chip is online.

No private key leaves its computer. The runner sends its public key, with a signature that holds for this token and this cloud
alone. It writes the cloud's address and public key into its settings, `QRACE_RUNNER_CLOUD_URL` and
`QRACE_RUNNER_CLOUD_PUBLIC_KEY_PATH`. The fingerprint is the SHA-256 of the cloud's key: if it is another, nothing is sent.

To move a chip to another computer, make a **New token** on its page and register there. The old computer is refused as soon as
the token is used, and what it has stays on it: the bookings, the recalibration schedule and its copies of the jobs. When no
job is waiting, [delete the instance](./deployment.md#delete-an-instance) there: nobody tells it any more which users to forget.

The two tell each other their versions in the header `x-qrace-version` as the link is opened. If the year or the month
differs, as in 2027.1.0 and 2027.2.0, both logs have a warning: install versions of the same year and month.

A link that is lost is opened again after a second, and then ever later, up to `QRACE_RUNNER_CLOUD_MAX_RECONNECTION_DELAY`.
A cloud without `https` is refused, but for one on the same machine.

A device has one cloud, and a private key that no other cloud knows: a cloud that is broken into could use what the runner signs for it
at another within five minutes. Make a new key before you register it at another cloud.

## Jobs of encrypted projects

The contents of a job can be [encrypted](../cloud/design.md#jobs-of-encrypted-projects), so that only the members of its project read
them. `qrace-runner start` makes a pair of keys whenever it starts, and tells the cloud the public one, [signed](auth.md#how-the-cloud-knows-the-runner), as
it opens the link. The cloud sends such a job with its circuits encrypted, and with the key of the job encrypted for that pair:

```json
{"job_id": "52e7…", "sealed_key": "…", "sealed_for": "<the public key>", "sealed_file": "<the job file, encrypted, in base64>"}
```

The runner opens it in memory, to check, compile and play it. It stores and sends back encrypted what it has of it: the upload, the
[preprocessed experiments](executors.md#encrypted-jobs), the results file and the log of the experiment, and the result and a reason that quotes
the circuits. Its own log says which job failed and at which stage. Who asks for the results file gets it encrypted.

- **The private key is in memory only.** `qrace-runner start` gives it to the API and the workers through a pipe, again when one of them
  restarts. An API or a worker that is started by hand has none, and takes no such job.
- **After a restart** of the whole runner, the jobs that wait cannot be opened. The cloud gives their keys again, with `PUT /jobs/{job_id}/key`,
  once a member is back. Until then the others go first, and a job fails after
  `QRACE_RUNNER_MAX_EXECUTION_QUEUE_TIME`. What had run is kept, and is worked out once the key is there.
- **What stays readable**: whose a job is, its times, its number of circuits and shots, the lengths of its files and how it ended.
- **Who runs this computer** and changes the program, or reads its memory, can read the jobs that run from then on. The
  package turns off core dumps. [Encrypt the swap space](deployment.md#encrypt-the-swap-space), as memory may be written there.

## What the cloud can do

A runner believes its cloud. The cloud says who a user is, whether they are an administrator and
whether they may send pulses or calibrate. So whoever runs the cloud, or breaks into it, can

- run any job, with pulses too, within the limits of the device's configuration,
- see every job and what it measured, unless it is encrypted, and cancel and delete it, also those of [clients with keys](auth.md),
- see and cancel every booking, and approve those for calibration,
- add and delete users,
- switch the device off and on, and recalibrate it.

Three [settings](configuration.md) of the runner say what it may not do:

| Setting | If `false` |
| --- | --- |
| `QRACE_RUNNER_IS_CLOUD_ADMIN_ALLOWED` | Its administrators cannot switch or recalibrate the device, or change the bookings and jobs of [clients with keys](auth.md) |
| `QRACE_RUNNER_IS_CLOUD_PULSE_ALLOWED` | It cannot run jobs with pulses |
| `QRACE_RUNNER_IS_CLOUD_CALIBRATION_ALLOWED`, which it is unless you set it | None of its users can book the device [for calibration](booking_and_queuing.md#bookings-for-calibration) |

It still says who each of its own users is, and so can do all that they can.

It gets nothing else of the laboratory: it reaches this API only, and no other program or file. Connect a device only to a
cloud whose operators you would let do this.

To end it, take `QRACE_RUNNER_CLOUD_URL` out and restart the runner, which then takes nothing that the cloud has signed.

## What goes over the link

A text message is the head of a request, or of its answer, in JSON:

```json
{"id": "8d1f…", "method": "GET", "path": "/loke/jobs/52e7…", "headers": {"x-qrace-user-id": "…"}}
{"id": "8d1f…", "status": 200, "headers": {"content-type": "application/json"}}
```

Its body follows in binary messages: the 16 bytes of the id, then a piece of 64 KiB at most. A message with the id alone ends
the body, and there is one also if the body is empty. The messages of several requests may be mixed. An answer that has no
end broke off, and is not to be used. Each side ends a websocket on which it has heard nothing for a minute; the runner
sends a ping every 20 seconds.
