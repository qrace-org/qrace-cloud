# Configuration

A cloud reads one file, `cloud.toml` in the folder it is started in, or the one that `--config` or `QRACE_CLOUD_CONFIG` names:

```shell
qrace cloud start --config /etc/qrace-cloud/cloud.toml
```

[`examples/cloud.toml`](../examples/cloud.toml) has every setting, with what it does. A setting that a cloud does not know is
an error, so a misspelt one is not passed over. Let nobody but the cloud read the file: it holds secrets.

## Signing in

People sign in with a provider: their university, their company, Google, Microsoft or GitHub. A cloud keeps no passwords. Each
`[[logins]]` is one provider. Register the cloud with it first, with this address for it to send people back to:

```
https://cloud.example.com/api/v1/auth/<name of the login>/callback
```

| `kind` | For | It needs |
| --- | --- | --- |
| `openid` | a provider that speaks OpenID Connect, as most do | `issuer`: the address before `/.well-known/openid-configuration` |
| `github` | GitHub. With `url` and `api_url`, a GitHub Enterprise | |

An email counts only if the provider has checked that it is the person's:

- **`is_email_trusted`** believes an `openid` provider that does not say whether it has, as Microsoft's does not. Set it only if
  its people cannot choose their own email. One that says it has *not* checked is never believed.
- **`email_domains`** lets in only the emails of these domains. Name them for GitHub and Google, where anyone has an account.
- **`is_linked_by_email`** makes someone with the email of a user who came with another provider that same user. Whoever has the
  email there gets the account here, so set it only for a provider you trust as much as the others.

`accounts.admins` names the first administrators. They make others, over the API.

Whoever runs the cloud makes a token for someone without a login, to try the cloud or for a program that nobody signs in for:

```shell
qrace cloud token ada@example.com --days 7 --config /etc/qrace-cloud/cloud.toml
```

It runs jobs in the project that is only theirs. With `--everything` it does all that they may: an administrator rules over
the cloud with it from a program.

To try the cloud's pages on your own computer without a provider, print an address that signs your browser in, once and within
five minutes:

```shell
qrace cloud sign-in ada@example.com
```

It [works only for a cloud](design.md#signing-in-without-a-provider) that nothing but its own machine reaches.

## Mail

With a mail server, the cloud mails people what concerns them, such as an answer to a request:

```toml
[mail]
server = "smtp.example.com"
port = 587
encryption = "starttls"
username = "cloud"
password = "what-the-mail-server-gave-for-it"
from = "The Lab <cloud@example.com>"
```

`encryption` is `starttls`, or `tls` for a server that speaks it from the start, usually on port 465. It is `none` only for a
server at `127.0.0.1`. Without `[mail]`, people read it on the cloud's pages only.

## Limits

`[limits]` keeps one user from taking the cloud from the others: the requests of an address, the sizes of files, the jobs that a
project has waiting, `max_project_bytes` for all that its jobs keep here, and `max_booking_days` for how far ahead a device
can be booked. The backend of a device has [rules of its own](../../qrace-backend/docs/booking_and_queuing.md) for how long a booking is
and how many a user has a day.

## Privacy

Many countries have a law on what one holds about people. `[privacy]` says who is responsible for it: `controller`, whom to
ask with `contact`, and `policy_url` for the whole text. People read it at `/api/v1/privacy`.

`[retention]` has the days for which the cloud keeps things:

- `unused_account_days`: an account that nobody uses, with its jobs. Its user is told `warning_days` before, and keeps it by
  signing in. That goes by mail, so it needs `[mail]`, and an account whose mail could not be sent stays. So does an
  administrator's, and one that is shut out. Without this line, all accounts stay.
- `job_days`: a job after its end, with what it measured. Without this line, a job stays until its user deletes it. The
  backend of the device deletes its own copies by its own settings.
- `request_days`, `notice_days` and `audit_days`: a request after it was decided, a notice, and who changed what.

## Devices

Each `[[devices]]` is a device whose backend may connect:

1. Name a folder in `server.folder`, which the cloud makes for itself alone. It makes its key there, in `private-key.pem`, when it
   first starts with a device. Keep a copy: with another key, every backend has to be told. The files of the jobs are there
   too, so it needs space.
2. Get the public key of the device from its operators, in a way that lets you know it is theirs, and name its file:

   ```toml
   [[devices]]
   name = "loke"
   public_key = "/etc/qrace-cloud/loke.pem"
   ```

3. Restart the cloud. Its operators get the cloud's public key from `https://cloud.example.com/api/v1/public-key`, and
   [set up their backend](../../qrace-backend/docs/cloud.md).

A device has one cloud, and a key that no other cloud knows: a cloud that is broken into could use what the backend signs for it
at another within five minutes.

A device that is taken out of the file is not shown any more, and its backend is refused.
