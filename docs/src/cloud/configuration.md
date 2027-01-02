# Configuration

A cloud reads one file, `cloud.toml` in the folder it is started in, or the one that `--config` or `QRACE_CLOUD_CONFIG` names:

```shell
qrace-cloud start --config /etc/qrace-cloud/cloud.toml
```

[`examples/cloud.toml`](../../../api/examples/cloud.toml) has every setting, with what it does. A setting that a cloud does not know is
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

Someone whose email changes at the provider has the new one here from their next sign-in, by the same rules. If another user has
it, they keep the old one, and the log says so.

`accounts.admins` names the first administrators. They make others, on the page
[**Users**](administration.md#users). When the email of one changes, change it here too, as whoever gets the old address becomes an
administrator.

Whoever runs the cloud makes a token for someone without a login, to try the cloud or for a program that nobody signs in for:

```shell
sudo -u qrace-cloud qrace-cloud token ada@example.com --days 7 --config /etc/qrace-cloud/cloud.toml
```

It runs jobs in the project that is only theirs. With `--everything` it does all that they may, so an administrator can
manage the cloud with it from a program.

To try the cloud's pages on your own computer without a provider, print an address that signs your browser in, once and within
five minutes:

```shell
qrace-cloud sign-in ada@example.com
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
project has waiting, `max_project_bytes` for all that its jobs keep here, `max_project_file_bytes` for the circuits that its members keep as files, and
`max_booking_days` for how far ahead a device
can be booked. The runner of a device has [rules of its own](../runner/booking_and_queuing.md) for how long a booking is
and how many a user has a day.

## Privacy

The cloud's pages have a privacy policy, which everyone can read without signing in. It says what the cloud holds about people
and, from `[retention]`, for how long. What the cloud cannot know, you say in `[privacy]`:

| Setting | What it says |
| --- | --- |
| `controller` | Who is responsible for the data, with an address |
| `contact` | Whom to write to about it, such as an email |
| `legal_basis.service` | What of the law lets you use the data to run jobs, and to manage accounts, projects, bookings and time |
| `legal_basis.security` | The same, to keep the cloud secure and to find faults |
| `legal_basis.statistics` | The same, for statistics on the use of the devices |
| `recipients` | Who else gets any of the data, in whole sentences: whoever hosts the cloud, sends its mail or signs people in |
| `transfers` | Where data goes outside the EU and the EEA, or `None.` |
| `authority` | Whom people can complain to |
| `log_days` | How many days you keep the cloud's log, which has the IP address of each request |
| `policy_url` | Where a policy of your own for the cloud is. The links then lead there, and nothing else is needed |

The [example](../../../api/examples/cloud.toml) has a value to start from for each. The policy leaves out what is not set, and the cloud
names it in its log when it starts. Which values are right for you is a question for whoever answers for data protection where
you are, not for the cloud.

The cloud does not delete its log, so `log_days` has to be what you set where the log is kept, such as `MaxRetentionSec` of
systemd's journal. Programs get all of this at `/api/v1/privacy`.

`[retention]` has the days for which the cloud keeps things:

- `unused_account_days`: an account that nobody uses, with its jobs. Its user is told `warning_days` before, and keeps it by
  signing in. That goes by mail, so it needs `[mail]`, and an account whose mail could not be sent stays. So does an
  administrator's, one that is shut out, and one that owns a project besides the personal one. Without this line, all accounts
  stay.
- `job_days`: a job after its end, with what it measured. Without this line, a job stays until its user deletes it. The
  runner of the device deletes its own copies by its own settings, and tells the cloud after how many days, for the policy.
- `request_days`, `notice_days` and `audit_days`: a request after it was decided, a notice, and who changed what.

## Devices

Devices are not in this file. An administrator adds one while the cloud runs, and [its runner registers](../runner/cloud.md) with
a token:

- on the page **Chips**, with **New chip**, or
- on the server, with this command:

  ```shell
  sudo -u qrace-cloud qrace-cloud new-chip loke --config /etc/qrace-cloud/cloud.toml
  ```

The second needs a cloud that has started once. Both show the command to run on the computer beside the chip. Its token works once, for 30 minutes.

- **For another computer**, make a new token on the chip's page. The runner before it goes on until the token is used, and is
  refused from then on. The cloud keeps the calibration and the jobs that have ended. Jobs that the old runner still has fail, and
  the bookings [stay with it](../runner/cloud.md#register-it).
- **When a chip is deleted**, its runner is refused and its jobs that have not ended fail. The other jobs stay, and no new chip can
  have the name until they are deleted.

After either, [delete the chip's data](../runner/deployment.md#delete-an-instance) from the computer that ran it. The privacy policy
says that you do: the cloud can no longer have that computer forget the users who delete their accounts.

The cloud keeps its own key in `private-key.pem` in `server.folder`, which it makes for itself alone. Keep a copy: with another
key, every runner has to register again. The files of the jobs are there too, so it needs space.
