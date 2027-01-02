# Design of the cloud

`qrace-cloud` puts many chips behind one interface, to which people send jobs over the internet. They sign in to it, and send
it circuits from their programs. It gives each to the `qrace-runner` of the chip it is for, and keeps the results. A chip
with its runner is a **device** here.

![Who connects to a cloud, and what it keeps](drawings/cloud.svg)

## Who opens a connection to whom

Everyone connects to the cloud, and the cloud to no one. A laboratory's runner connects out to it, so the laboratory opens
no port and its network stays closed. Circuits and results pass through the cloud.

| Who | Shows who they are with |
| --- | --- |
| A person in a browser | a login with their organization, over OAuth2 or OpenID. The cloud keeps no password |
| A person's program | a token, which they made in their browser, for one project |
| A runner | a signature with its device's key, which is taken once, for five minutes. To register that key, a token of an administrator |

## People, projects and tokens

- A **user** is someone who has signed in. An **administrator** runs the service and makes others administrators. What is another's own, they
  neither read nor change: [jobs](#jobs), files, and who is in a project.
- A **project** has members, one of whom is its owner, and seconds on the devices, which its jobs use up. Only its owner lets
  others into it, renames it or makes another the owner. An administrator gives it time and storage, and can disable or delete it. If
  its owner is disabled, an administrator makes another of its members the owner. Each user has a project of their own as well.
- A **token** of a user is for one project: it runs its jobs, and sees the devices and their bookings. One that is for no
  project does what its user may do, for scripts, and its jobs name their project. Neither makes other tokens.

## Files

The members of a project keep circuits as files, at `/api/v1/projects/<project>/files`. Only members see them: an administrator
who is none does not. A path has the folders in it, as `pairs/bell.qasm`, so a folder is there as long as a file is in it. A
project has at most 1000 files of 1 MiB with 10 000 versions, and `limits.max_project_file_bytes` for all of them together. An
administrator gives a project more bytes than that. The files of a disabled project can still be read and changed: only
its jobs are refused.

A file that is created with something in it has to be OpenQASM 3, as `qrace-control` reads it, which the runners use too. If not,
the answer has the `line` and `column`. So nothing else is uploaded by another name. While someone writes, a file may be wrong, and
that is not looked at. `…/files/archive?folder=<path>` gives a folder as a `.zip`, or all files without a folder.

Several may write in a file at once, and the cloud puts their changes in order. A file has a `revision`, the number of changes it
has had. Whoever changes it says to which revision:

1. They send their changes to `POST …/files/<file>/changes`. If the file has that revision still, they are made.
2. If not, the answer is the status 409. They get what the others changed from `GET …/changes?since=<revision>`, make their own fit
   that, and send them again.

A change is written as CodeMirror, the editor of the pages, has it: `[3, [1, "b"], 2]` keeps three letters, puts `b` in place of
one, and keeps two. The pages leave the fitting to its package `@codemirror/collab`. A program that wants to write a whole file
puts it at `…/files/<file>/content`, and the cloud finds out what has changed. The changes are kept for a day at most, and of a
project the last 2000, or fewer if they have more than 1 MiB. One who was away for longer gets the status 410. They get the file
anew with `?client_id=`, which says in `client_revision` up to where their own changes were taken, and make the rest fit that.

A **version** is what a file was at a time, with a message if its author gave one. `POST …/files/<file>/versions` makes one, and
a job that names a `file_version_id` says later which version it ran. The job has a copy of its circuits all the same, so it
stays as it is when the file or the version is deleted. A file takes its versions with it.

**Git** has the same history in a repository. `GET …/files/bundle` gives one in a single file, a
[bundle](https://git-scm.com/docs/git-bundle), which `git clone files.bundle` reads. It has a commit for each version, and one
more for what has changed since. A repository is soon where everyone can read it, so a commit names its author by the part of their
email before the `@` alone. `POST …/files/bundle` takes one in, as `git bundle create files.bundle --all` makes it:

- Of its branches, only the one in use is read. Its `.qasm` files become files, and the commits that changed them versions.
- A file that is no OpenQASM 3, or whose path is taken, is in `refused` with the reason. Of the versions, those that are no
  OpenQASM 3 are left out.
- A bundle has at most 16 MiB, and 64 MiB once it is unpacked. A file whose path has more than 1024 bytes is left out.

Where each one's cursor is goes through `…/files/<file>/cursor` to the others, and is not kept.

In an [encrypted project](#encrypted-projects), paths, contents, changes and messages are stored encrypted. The cloud opens them for each
request of a member, so all of the above stays. What is downloaded is not encrypted.

## Devices

The runner of a device opens two kinds of WebSockets:

- **Its events**, at `/api/v1/devices/ws/<device>`. They say what the device is, what its last calibration found, whether it is
  switched off, and how its jobs go. The cloud answers each. A runner sends one again until it is answered, so one that comes
  twice does nothing the second time.
- **Its link**, a connection that it opens and keeps open, at `/api/v1/devices/links/<device>`. On it the cloud sends
  requests, which the runner answers as if they had come over HTTP. The cloud signs each with its own key, so a runner does
  nothing that its cloud did not ask.

A device is **online** while it has a link and is not switched off. A link on which nothing was heard for a minute is lost, and
the runner opens another. What was asked meanwhile may or may not have been done, so whoever asked must be able to ask again.

A device is there once a runner has [registered](../runner/cloud.md#register-it) for it, with a token that an administrator made.
The token works once, for 30 minutes, and the database has only its hash. The runner signs the token, its own key and the
fingerprint of the cloud's, so a request that somebody else catches is of no use for another key or another cloud. A new
registration takes the place of the one before: connections with the old key end at once, as they do when a device is deleted.

What goes over them is described [with the runner](../runner/cloud.md). A cloud is one process, since a link
belongs to the process it was opened to.

## Jobs

A job is some circuits for one device, and what they measured.

1. A program asks for a job, with a token for a project that has time left. It gets the job's id, the address to send the
   circuits to, and a token that is for this job alone.
2. It sends the file with the circuits there. The cloud keeps the file, asks the runner for a token for
   this job, and sends it. If the device does not run such circuits, the program is told why at once.
3. The runner tells how the job goes, and at last what it measured. The seconds that the job ran are taken from the
   project's, once. The last job of a project may take more than is left.
4. The cloud fetches the file with every shot and signal from the runner, and keeps it. Whoever asks for the file meanwhile
   reads it as it comes. A page that draws it asks for one measurement, and gets at most 2000 of its shots.

A program can hear sooner what is wrong with its circuits: `POST /api/v1/devices/<device>/check` takes the `params` of a job's
file and answers with `{"faults": [...]}`, empty if the device would take them. Each fault has a `message` and, as far as
they are known, the `circuit_index` from 0, the `line` from 1 and the `column` from 0. The runner looks, as it does at an
upload. There is no job then, and no time is taken. An upload that is refused has the same fields beside its `detail`.

A check costs nothing, so a user has one at a time, with a body of at most 1 MiB. Another one gets the status 429 until
the device is done with the first, even if nobody waits for that one any more. So does one that comes while the device has
too many of others to do. A check tells of ten faulty circuits at most, and is refused if its circuits are too long together.

Nobody knows beforehand how long a job runs. So a project has at most one job that has not ended, and one more for every ten
seconds that it has left. Nor does a device charge for more time than has passed: all that it ran since a job was sent to it
took no longer than that. What it may do is looked at again when a job is sent to its device: if its time has run out or its
user is no member any more, the job fails.

A device that is not online takes no jobs: whoever asks for one is told that the device is not available now, and there is no
job. Any step may break off, and no job is sent twice:

- **The device goes away before the circuits come**: the upload is told the same, and the job has failed.
- **The answer to a delivery is lost**: the device may have the job, so it goes on as pending. The cloud asks after it as soon as
  there is a link. If the device does not have it ten minutes after it was sent, the job has failed. If the device is not back
  within a week, the job has failed too, and what the device tells of it later still takes its time from the project,
  unless its owner has deleted it by then.
- **The device goes away while it has a job**: the job goes on, and the runner tells of it when there is a link again. The cloud asks
  then too, as a runner whose power failed has forgotten what it had yet to tell.
- **A runner says nothing of a job for ten minutes**: the cloud asks after it.
- **A job has ended**: it stays as it ended, whatever its device tells later.

People see their own jobs. The token of a project shows its user's jobs of that project. Of the jobs of others, an administrator
sees what running the service takes: whose a job is, its device and project, its times, how it ended, how long it ran, and how
many circuits and shots it has. They can cancel it. Its name, circuits, results, files and error are only for its user. In
`api/src/http/jobs.rs`, `show_outside` names each field that an administrator sees, so a new one is hidden until it is added there.

Whoever runs the server can still read all of it, unless the job is of an [encrypted project](#jobs-of-encrypted-projects). So can
whoever runs the computer of a device, for the jobs that run there.

Whoever deletes a job deletes it at its device too. The files are in the folder `jobs` of `server.folder`. A project whose files
have more than `limits.max_project_bytes` gets no further job until some are deleted.

## Bookings and upkeep

A runner keeps the bookings of its device, and its rules hold; the cloud passes on who asks. One that has not started can be
moved to another time in one step, and stays where it is if the new time is taken. Only someone with a project
that has time left may book, and only for the next days, or anyone who can sign in could keep a device from the others.
Everyone sees when a device is booked, and whether for a project. Only the one who booked it and administrators see by whom, and
only the project's members and administrators see for which.

A booking for a project is made by a member of it, and the project must have time left. The cloud checks both, as a runner knows no
projects: it has their ids, of the bookings and of each job.

A booking has `task_types`. One with `calibration` needs leave, which is of a user for a device (table `calibrators`): a project may
have thousands of members. The cloud says in what it signs that the user has it, and the runner has the last word. It is `pending`
until an administrator approves it, so the cloud makes a request of the kind `booking` of it. To decide on that asks the runner
first, so the device must be online. To cancel the booking ends the request, and to withdraw the request cancels the booking. One that
nobody decided on is declined once it has started, and its user is told.

Some bookings go whether their device is online or not: those for calibration of a user whose leave is taken back, and those of a project
that is deleted. The table `device_cancellations` has what each device has yet to cancel, and a device that is offline is asked when it
is back.

Administrators switch a device off and on, and say when it is calibrated. Each is noted in the table `audit`.

All else here needs the device to have a link: what cannot be asked now is refused, and does not wait.

## Requests and notices

Who has no right to something asks for it: a project, more time, more storage, pulses of their own, access to a project, or leave to book
a device for calibration. An administrator decides. For a place only the owner of the project does, so that no administrator lets themselves into
one. Whoever has the id of a project, which nobody can guess, can ask for a place in it, and see its name before that: not its owner,
members or time. To grant a request does what it asks for,
in the same step, so a granted project is there. An administrator may give another time than was asked for, and the one who
asked is told how much, but not who decided: the API says that to those who may decide. A user asks for at most 20 things a
day, as each is a mail to someone.

People are told what concerns them: a request that waits for them, what became of their own, that they are in a project now or
no longer, that they may book a device for calibration or no longer, that a booking of theirs was cancelled, that a project of theirs has little time
left, and what an administrator announces. They read it at
`/api/v1/notices`, and get it by mail too if the cloud has a mail server and they have not refused mail of that kind.
With `?all=true`, administrators see all that was announced, also what is for later or over.

A mail waits in the database until the server takes it. One that it does not take is tried five times within half an hour.

A page that is open need not ask again and again: `/api/v1/events` tells what has changed, as server-sent events. An event says
only what to ask for again, so nothing is shown there that the one who listens may not see. Each has a `kind`:

| `kind` | What has changed | Who hears of it |
| --- | --- | --- |
| `job` | The job `id` | The one whose it is |
| `notice` | There is a new notice, or one was read, taken back or is over | The one it is for |
| `device` | The device `name`, or its calibration | Everyone |
| `project` | The project `id`, such as its name, its time or who is in it. Not that a job took time from it | Its members, and one who was until now |
| `file` | The file `id` of the project `project_id`, or several without an `id`. With a `revision` it is the content alone | The members of the project |
| `cursor` | Where `email` writes in the file `file_id`. The event has all there is: nothing is to be asked for | The members of the project |
| `queue` | How many jobs wait for the device `device`. The cloud looks every five seconds | Everyone |
| `booking` | The bookings of the device `device`, by one that was made, changed or cancelled here, or by a user who was deleted. Not by one that its runner takes from elsewhere | Everyone |
| `everything` | So much at once that some of it is not told | |

## Privacy

The cloud says at `/api/v1/privacy` what a [privacy policy](configuration.md#privacy) needs and only its operator knows, and
how long it holds things. Its pages make the policy of it. A new kind of data about people changes the policy too. A user gets
all of it about themselves at `/api/v1/me/data`, and deletes it with `DELETE /api/v1/me`, in a browser only. What they wrote in
a project that they have left is not in it, as only members see its files. Nor is what is in an
encrypted project that does not open there: `locked_projects` names it with the reason, and each of its jobs has the reason as
`locked_reason`. Their bookings come from the devices, and
`missing_devices` names those that did not answer. An administrator can delete a user too.

Who is deleted is shut out first. Then go their jobs with the files, the project that is only theirs with the circuits in it,
and all else that has their name. What they wrote in the files of other projects stays, without their name. Each device is asked
to forget them as well: it cancels their jobs that have not ended and deletes their bookings to come. What it has of the others
stays without their name until it deletes them by its own settings, after 14 days unless its operators chose otherwise. A device
that is offline is asked when it is back. Whatever breaks off is done again within the hour.

The owner of a project that others may need gives it to another member first. If they do not, an administrator disables them, and then
gives it to a member who is not, or deletes it if there is none. The last administrator stays. What was
changed and by which id stays in the table `audit` for its time, where the id leads to nobody any more.

An operator chooses how long the cloud keeps things: [accounts that nobody uses](configuration.md#privacy), jobs, requests,
notices and the audit.

## Keys

A user can set a passphrase, in a browser only. It gives them a pair of keys, which opens their encrypted projects. The public
key is stored as it is, and the private one encrypted only, each time in another way:

| With | Where | Until |
| --- | --- | --- |
| The passphrase, through Argon2id | `user_keys` | It is changed or recovered |
| The recovery code, which is shown once | `user_keys` | It is renewed, or used to recover |
| The secret in the cookie of a browser where the passphrase was given | `sessions` | One signs out there, or the passphrase is changed, recovered or deleted in another browser |

The cloud stores neither the passphrase nor the code, so nobody can look them up. Who has lost both deletes the passphrase and sets
another. The keys are new ones then, and what only the old ones opened is lost. Tokens from before still open their projects. Who was the
last one who could open a project with other members has its owner delete it or remove the others first, as the cloud refuses to delete
the passphrase before.

A token that is for a project has a pair of its own in `tokens`, whose private key is encrypted with the token. It opens that project
and no other.

The database has the SHA-256 of each cookie and token, to know them again. What encrypts is derived from them with HKDF, so that
hash opens no key. Each encrypted key carries whose it is, and one that is put in place of another is not opened.

A passphrase has at least 15 characters, as who has a copy of the database can try as many as they like. Each try takes 64 MiB, so
a user has one at a time, and the cloud four. Whoever runs the cloud and changes its program can read a passphrase as it is given.

### Encrypted projects

Its owner [turns the encryption on and off](#turning-encryption-on-and-off), and a new one has it from its start if
that was asked for.

An encrypted project has a key, with which its files and the keys of [its jobs](#jobs-of-encrypted-projects) are encrypted. Each member has it in `project_members`, encrypted for them. So a
request opens the files only if it comes from a member's browser that was given the passphrase. Any other gets the status 423,
with what to do about it. A program opens the project with a token that a member made for it in such a browser. A token that is
for no project, or from before the project was encrypted, does not open it.

A new member gets the key in two steps, as somebody who can write to the database could put in keys of their own:

1. They tell a member the code of their key, who confirms it with `PUT /projects/<project>/encryption/members/<user>`. The key of
   the project is then encrypted for them.
2. The member tells them the code of the project's key, which they accept with `PUT …/encryption/key`. They keep a note of it, encrypted
   with their own key.

The codes are compared by telephone or side by side, and not in the cloud. A code has 80 bits, so nobody finds another key with
the same one.

**Whoever leaves opens nothing that comes later.** `project_keys` has a list of the members and tokens that were given the key,
encrypted with it. If one of them is no member any more, has come back since, has another public key, or is a token that has
ended, the next request of a member makes a new key before anything else. The old one is stored encrypted with the new one, so
what was there stays readable. A member takes a new key only if the one that they noted can be reached from it. Nobody writes with
the old one: a request that was under way gets the status 409.

**Whoever is deleted** leaves no key of theirs: the pair, its copies in browsers, the pairs of their tokens and what opened their projects
go with them, and it takes no passphrase. The others open all that they could before. The list of who was given the key has the id and the
public key of the one who is gone until the next request of a member, as only that can open it. If nobody can any more, they stay in
it, encrypted, until the project is deleted.

What it does not protect from:

- **Who runs the cloud and changes its program**, or reads its memory, sees what members use from then on.
- **Who writes to the database** can delete what is there, or put back what was there before. Once they delete the notes
  too, a project looks as if it were not encrypted.
- **Who has left and can write to the database** knows the old key. Until the new one is made, they can change who is given it.
- **What stays readable** are the names and members of projects, the times and lengths of files, and who changed them. Of a job it is what
  an administrator sees of it, and a reason of the programs' own, such as that it took too long.
- **Who runs the computer of a device** and changes its program, or reads its memory, sees the jobs that run there. So does
  an administrator who connects a computer of their own as a device, once a member sends it a job.
- **What memory leaves on a disk.** The packages turn off core dumps. Encrypt the swap space of the server and of each runner,
  [as its deployment says](../runner/deployment.md#encrypt-the-swap-space).
- **A project that nobody can open any more** is lost: its members have all lost their passphrase and recovery code, or the last one who
  could open it was deleted before another was confirmed. So that one cannot leave the project, nor be taken out of it, nor delete
  their passphrase, as long as it has other members. Without any, as in a personal project, nobody could be confirmed, so the passphrase
  can be deleted: otherwise who has lost it and the recovery code could never set another. The deletion of an account is never refused.
  `/api/v1/me/lost-projects` has what either would close, for the page to say so first, and administrators get it at
  `/api/v1/users/{id}/lost-projects`. The mail before an unused account is deleted names them too.

### Turning encryption on and off

`PUT /projects/<project>/encryption` does it, for the owner in a browser that has their passphrase. It is refused while a job of the
project waits or runs, or while a device still has what one measured.

Turned on, the files and the key of the project are written in one transaction, and the paths of deleted files in the audit are
replaced. Only the owner opens the project then, until they have confirmed the other members. Each job has a key of its own, so the
jobs follow one by one: what is still in the clear is in the table `clear_copies`, for the cloud itself and for each device that got the
job. The cloud encrypts its own within moments, or when a member next opens the project if it was stopped. A device deletes the job, with
what it measured, as soon as it is online. `has_clear_copies` of the project is true until all is done.

Turned off, the jobs come first and the rest in one transaction after them. If that fails, the jobs are encrypted again.

A new project can be asked for as encrypted. Nobody but its owner can make its key, so it has `is_encryption_awaited` until they open
it, and answers everyone with the status 423 before that.

What this does not reach:

- backups from before, the logs of runners, and what a database or a disk has freed but not written over,
- a job that was deleted or forgotten at the cloud before, which a runner keeps for up to 14 days,
- the own token of a job from before: it gets the status 423, as the cloud does not know it to encrypt the key of the job with it.

Who wants none of this begins with a new project.

### Jobs of encrypted projects

A job of an encrypted project has a key of its own, since its device runs it perhaps hours after its member has gone. The table `jobs`
has that key twice: encrypted with the key of the project, and with what the job's own token gives. So its members' requests open the
job, and so does its program. The cloud gives it to the runner too, encrypted with the [public key that the runner tells](../runner/cloud.md#jobs-of-encrypted-projects)
as it opens its link.

What is encrypted with the key of the job is its `circuit_name`, its `result`, a reason that may quote its circuits, in `sealed_reason`,
and its files below `jobs`. A file is in pieces of 64 KiB, each encrypted by itself: a part of it is read without the rest, and while the
rest still comes. The circuits go to the runner encrypted, and what it measured comes back so, and is stored as it comes.

- **Who cannot open the project** sees of their own job what an administrator sees of it, with the `locked_reason`. Its files have the status
  423. That is also so for who has left the project, also with the token of the job.
- **A runner that has restarted** has another key, and cannot open the jobs that wait. The cloud gives it their keys
  again at the next request of any member who can open the project. Until then `is_waiting_for_key` says so, the other jobs go
  first, and the job can be cancelled, without a reason if nobody there can open it.
- **A device with another computer** gets no job. `project_keys` has the fingerprint of the runner of each device that the project
  sent a job to, encrypted with its key. If a device has another one, programs get the status 409 until a member has
  accepted it in a browser, with `PUT /projects/<project>/encryption/devices/<device>`. Jobs that wait for the old computer
  stay without a key. The first runner of a device that a project meets is believed: compare its fingerprint with the laboratory if
  that matters.
- **A runner older than 2027.2**, or one that was not started with `qrace-runner start`, tells no key, and gets neither such a
  job nor its circuits to check.
- **Once the project is deleted**, the contents of its jobs and their keys are too. What its members see of them stays until they delete
  them.

## Statistics

`/api/v1/statistics/jobs` tells an administrator, or a program with the token of one, what the jobs did: on which device,
when, for how long, with how many circuits and shots, and how it ended. It tells neither whose they were nor what they ran. A
random name stands for each user and project, by which the jobs of one belong together, and goes with them when they are
deleted. A user can choose to have none, with `PUT /api/v1/me/statistics`.

The jobs come in the order in which they last changed, so a program that asks again from its last row gets what is new or
has changed since. What a user deletes comes no more, but a program keeps what it has.

## Signing in without a provider

`qrace-cloud sign-in <email>` prints an address that signs a browser in as that user, for trying the pages on one's own
computer. It is good for once and for five minutes, and the database has only the hash of its secret.

It works only while nothing but its own machine reaches the cloud: `server.address` is `127.0.0.1` or `::1`, `server.url` is
one of them or `localhost`, and there are no `trusted_proxies`. Else the command refuses, and there is no such path in the
API. So a cloud behind a proxy, whose `server.url` is the address people type, has nothing of it.

What an attacker could do with it:

- **One who may run the command** has to read `cloud.toml` and write to the database. They could make a token that does
  everything, or change the database, without it.
- **One who reads the address before it is used**, in a terminal or in the list of programs that run, signs in as that user, if
  they are on the same machine and faster. That is why it is good for so short a time and only once.
- **One on another machine** reaches no such cloud. If its owner leads others to it all the same, as with a tunnel, they still
  need an address that the command has just printed.

It is not for a cloud that others reach, as whoever held such an address would be let in from anywhere, without the provider that
says who they are.

## Safe on the open internet

- **Encrypted, or on one machine only.** A cloud whose address is without `https` refuses to listen to other machines. A
  proxy in front has the certificate.
- **Limits.** Each address may ask so many times a minute, with bodies of a limited size, and each request has a limited
  time.
- **Whom a request is from** is believed of the proxies in `server.trusted_proxies` only.
- **The log** has each request's address, method and path, but not what follows the `?`, which may be a secret. An address is
  personal data: keep the log no longer than you need it.
- **A stolen database opens nothing.** Of tokens and sessions it has only hashes, the cloud's key is a file beside it, and the
  [keys of users](#keys) are encrypted.
- **A laboratory that is taken over speaks for its own devices only.** Each has a key of its own.
- **Other sites cannot act for a user.** A change that a browser asks for has to come from the cloud's own address, and a login
  has to end in the browser where it began.
- **What one may not see is not there.** The answer is that of something that does not exist. A test asks every route
  without signing in, and another asks for each thing that the cloud has of one user as a second one. Of bookings the
  device's runner says whose they are.
- **Who changed what** is in the table `audit`.
- **Its own faults are not told** to the one who asks. They are in the log.

## The API

It is below `/api/v1`, and describes itself in OpenAPI at `/api/v1/openapi.json`. The description is also in the repository,
in [`api/openapi/openapi.json`](../../../api/openapi/openapi.json), where a test keeps it right.

`server.pages` may name a folder of web pages, which are served beside the API and use nothing else. [Those of
this repository](../pages/design.md) are in its package.

Such pages have one at `/login`, on which people choose how to sign in. A login that fails leads there, with a code of the
reason in the address, as `/login?error=expired`. Nothing that the provider wrote goes into the address. The codes are:

| `error` | Why nobody was signed in |
| --- | --- |
| `given-up` | The provider sent them back without signing them in, as when they gave up |
| `expired` | The login was begun in another browser, or more than ten minutes ago |
| `other-way` | Their email is that of a user who signs in with another provider |
| `not-allowed` | The cloud does not let them in: their account is closed, their email is not of the `email_domains`, or their provider has not checked it |
| `provider-failed` | The provider does not answer, or not as it should. The log of the cloud says more |

Without `server.pages`, the answer is an error like that of every other route.

## Its parts

The cloud is the crate `qrace-cloud`, in the folder `api`:

| Folder | What it does |
| --- | --- |
| `src` | The library and the program: configuration, limits, the commands |
| `src/http` | The API |
| `src/services/accounts` | Users, logins, projects and tokens |
| `src/services/devices` | Devices, calibrations and the links to their runners |
| `src/services/jobs` | Jobs, their files, and their way to a device and back |
| `src/services/notices` | What people are told, and its mail |
| `src/libs/db` | The database, in SQLite or PostgreSQL. Its tables are in `migrations` |
| `src/libs/git` | Git repositories in one file |
| `tests` | One program. `tests/utils` has a database for each test, and a provider that signs in whom a test says |
| `pkg` | The package for Debian and Ubuntu, with the service |
