# Plan: encrypted projects

The owner of a project can have it encrypted. All that its members make and measure is then stored in a form that only they can open: files,
circuits, calibrations and results, at the cloud and at the runner. It is for every project, whether it calibrates or not.

It is meant for version 2027.2.0, with [calibration by users](calibration.md), and is built with it: in
[one order](calibration.md#order), and as candidates of that version. Whoever takes a step from here reads this page,
[CONTRIBUTING.md](../CONTRIBUTING.md) and the design of the part that the step changes.

## What is decided

| Question | Decision |
| --- | --- |
| Which projects | Each project chooses. Unless it does, it has no passphrase and is not encrypted |
| What | All contents, wherever they are stored: in a database, in a file that stays, or in one that is there only while a job runs |
| Who can open them | The members. An administrator who is none cannot |
| When they are open | In the memory of the programs, while a member uses them or a chip runs them |
| After a runner restarts | Its key was in memory only, so the encrypted jobs that wait pause until a member is back. With a key in a file they would go on, but who runs that computer could open them without changing the program |
| How one sees it | A lock wherever something of an encrypted project is shown |
| What it is for the project | A main feature, told in the README and the documentation once it is complete |

## What it protects, and what not

| Who | Can they read the contents? |
| --- | --- |
| An administrator, through the pages or the API | No |
| Who has a copy of a database, a disk or a backup, of the cloud or of a runner | No, without a member's passphrase |
| Who runs one of the computers, from what is stored there | No |
| Who runs one of them, and changes its program or reads the memory of one that runs | Yes, of what is used from then on |
| Who connects a computer of their own as a chip, which any administrator can | Yes, of the jobs that members then send to it |

The last two stay, as a chip has to be told in the clear what to play. The documentation says so beside each promise.

**What stays readable** is what running the service takes: the name, description and members of a project, and of a job whose it is, the chip,
the times, how it ended, how many circuits and shots it has, and the length of its files. Everything else is a content, also the
name of a file or a circuit, the message of a version, and the error of a job. Only the fixed reasons of the programs themselves stay readable,
as that a job took too long or that its chip was deleted: they quote nothing, and are written when nobody is there with a key.

**A chip whose computer changes is not trusted by itself.** The project keeps, signed with its key, the registration key of each runner that its
members have sent jobs to. If a chip has another one, its runner gets no key of a job that waits, and the page asks before it sends a new
job: the chip has a new computer, which the laboratory should have told of. A program with a token is refused until a member has accepted it
in a browser.

## The keys

| Key | Of whom | Where it is stored |
| --- | --- | --- |
| A pair of keys | Each user who has a passphrase, and each token that is for a project | The public one as it is. The private one encrypted with the passphrase, or with the secret of the token |
| The project's key | Each encrypted project | Once for each member and token, encrypted with their public key |
| The job's key | Each job of such a project | Encrypted with the project's key, with the job's own token, and with the key of the chip's runner |
| The runner's key | A pair for each runner, made anew whenever it starts | In memory only |

- **Passphrase.** One for a user, and not one for each project. Who sets it gets a recovery code, which is shown once and opens the private
  key too. Whoever has a copy of the database can try passphrases on it, so a short one is refused, and trying is made slow
  with Argon2id.
- **Passkeys.** One opens one's projects with a passphrase or with a passkey, whichever one chooses first, and can add the other later, and
  as many passkeys as one likes. A password manager or a device keeps a passkey. The private key is stored once more for each, encrypted
  with what the extension `prf` of WebAuthn gives. Not every browser and password manager has it: a passkey without it is not added, and
  the page says why. Each way in comes with the one recovery code, which opens the private key once. It is then used up, and the next one
  is shown. One can also have it made anew. To remove the last passkey of somebody without a passphrase is to delete their passphrase,
  with the same refusal. A passkey is for one domain: once a cloud has moved to another, those without a passphrase need the recovery code.
- **Signed in.** Each browser asks for the passphrase or a passkey once. The session then has a copy of the private key, encrypted with the
  secret in its cookie. So each request brings what opens the contents, and nothing open is kept between two.
- **A secret gives two values that have nothing to do with each other.** The cloud stores the SHA-256 of each cookie, token and job's token, to
  know them again. What encrypts is derived from the secret in another way, with HKDF. If it were that hash, the database would open
  everything.
- **Tokens.** Only a token that is for an encrypted project opens it, and only a member can make one, in a browser where the passphrase was
  given. Any other token gets an error that says so.
- **New members.** Only who can open the project's key can encrypt it for another:
  1. The owner lets someone in. Until they have a passphrase, they see that the project waits for it.
  2. The members then see a short code of the new member's key, and so does the new member. They compare it, by telephone or side by
     side, and a member confirms it. Before that, nobody is given the key.
  3. The cloud encrypts the project's key for them, and signs their public key with it.
- **Why the code:** who writes to the database could put a key of their own in place of the new member's, and would be given the project's key.
  Once it is signed, a key that is swapped has no signature and is given nothing.
- **A member also knows the project's key again.** Who writes to the database could give a member another project's key, to read what they
  write from then on. So each member has a note of the right one, sealed with a secret that is derived from their private key. The note is made
  when they first open the project, after they have compared a code of its key with a member, as in step 2. Another key is refused
  unless it is the successor of that one. If the note is missing, they compare again.
- **Who leaves** knew the key, so the project gets a new one for what comes after. It is made at the next request of a member, before
  anything is written, as only a member's request can. That holds also if they left because their account was deleted. The old one is
  stored encrypted with the new one, so nothing has to be encrypted again.

Only ciphers of well-known libraries are used, and each content carries what it is and whose, so that one cannot be put in place of another.

## The cloud

| Where | What is encrypted |
| --- | --- |
| `files`, `file_changes`, `file_versions` | Path, content, change and message |
| `jobs` | `circuit_name`, `result`, `reason` unless it is a fixed one, and the folders `circuits` and `data` with the files `.part` |

- All that the cloud does with files stays, as each request can open them: checks, writing together, versions, archives and git
  repositories.
- Two files may still not have the same path. The cloud opens the paths of a project to compare them, as the database no longer can.
- `data` is encrypted in pieces of 64 KiB, each by itself. So one measurement is read, and a download goes on where it broke off, without
  opening the whole file.
- The audit has the path of a file or a folder that is deleted (`api/src/http/files.rs`). For an encrypted project it has the numbers of the
  files instead.
- The cloud's log, its notices and its mails have no contents.
- What [calibration by users](calibration.md) adds to a job is a content as well: the settings, nodes and start of a calibration, the
  values of one's own calibration, and the data that waits for an analysis. The step that adds one encrypts it, at the cloud and at the
  runner, and widens the test below.

## The runner

A job is opened when a chip runs it, perhaps hours after its member has gone. So its key goes to the runner with it:

1. The runner makes a pair of keys as it starts, signs the public one with the key it is registered with, and tells it to the cloud.
2. A member sends a job. The cloud encrypts the job's key with it. The circuits reach the runner encrypted with the job's key.
3. The runner opens them in memory to compile and to play them, and encrypts what it stores and what it sends back with the job's key.
   The cloud stores that as it comes.

| Where | What is encrypted |
| --- | --- |
| `job.data` in the database | `result`, and `failure_reason` and `cancellation_reason` unless they are fixed ones. The other fields stay readable, as the runner needs them to claim, time and cancel a job that it cannot open |
| `cloud_event.data` in the database | The same fields, in the events that wait for the cloud |
| The upload pool | The circuits as they arrive, also `.received-…` |
| The preprocessed experiments | The circuits again, with what they are compiled with |
| The results file, and the data of a calibration | What was measured, from the first byte that is written |
| The folder of the experiment | `log.txt`, whose messages quote circuits |

What writes in the clear today writes less for such a job:

- **The job supervisor log and the runner's own log**, which the system's journal keeps, say which job failed and at which stage. The error is in
  the job alone. Today `steps.rs` and `tasks.rs` log it too.
- **The tuner** writes datasets and the chip's state into a folder of its own. `SessionConfig.output` is `None` for such a calibration, so that it
  writes none, and the runner stores what it gets from the events.

- **The private key is never on a disk.** `qrace-runner start` makes it and gives it to the API and the workers, which are programs of their
  own, through a pipe. It does so again when one of them is started anew. A worker that is started by hand takes no such jobs.
- **After a restart** of the whole runner, the jobs that wait cannot be opened. The cloud encrypts their keys for the new one at the next
  request of any member who can open the project. Until then they wait, the others go first, and the page says for what they wait.
  They can be cancelled, and they fail after the same time as any job.
- **What had run is not lost.** Its results are on the disk, encrypted with the job's key. Those that are ready are sent as they are. Those
  that still have to be worked out wait for the key as well.
- The packages turn off core dumps, and the documentation says to encrypt the swap space.

## The pages

- **A lock with the tooltip "Encrypted"** is beside the name of the project where one chooses it, above the files in the editor, and on each
  job, result and calibration, as an icon of the same component everywhere. The list of projects has it too.
- **Encryption** is a switch in the details of a project, and in the form for a new one. Only the owner has it, and the members are told when it
  changes. To turn it off asks first, in red, as all is stored in the clear then. It can be turned on or off only while no job of the
  project waits or runs, and none has results that the cloud has still to fetch, so that each job is stored in one way from its start to
  its end.
- **Passphrase** is in Settings, where one sets it, changes it, and gets a new recovery code.
- A browser that has not been given it shows a lock and a field in place of the files, and not an error.
- What is downloaded is not encrypted, and is the user's to keep safe.

If a project is encrypted later, the cloud encrypts what it had, and replaces the paths of its deleted files in the audit. It has each runner
delete what it still has of the project's jobs, which it otherwise keeps for 14 days. The lock is there once all have done so. Until then
the page says which chip is offline.

Some of what is from before stays readable: old backups, errors in the logs of the runners until those are deleted, and what a database has
freed but not yet written over. The page says so once, before. Who wants none of it begins with a new project.

## What people can do with their data

It is the same as in a project that is not encrypted:

- **A copy.** `GET /me/data` has what one wrote and measured, readable. What does not open in that browser is named there with the
  reason, and never left out without a word.
- **Deletion.** With a user go all their keys: the pair, its copies in browsers, those of tokens, and what opened projects and jobs. It takes no
  passphrase, so one who has lost everything can be deleted, by themselves or by an administrator.
- **The others** open all that they could before. The one who is gone opens nothing new.
- **The privacy policy** says what is kept about keys, and for how long.

The files and the jobs have this already. Each step that encrypts more has a test of it.

## What it costs

- **What is lost stays lost.** Without the passphrase and the recovery code, a project with one member cannot be opened again by anybody. In
  others, a member gives the key again.
- **The last member who can open a project stays** as long as it has other members. The cloud refuses that they leave, or that the owner
  removes them, and says to confirm another member first. Of two who leave at the same moment, one stays. The owner can still
  delete the project. They keep their passphrase in the same way. If they have lost it and the recovery code, the owner has to delete the
  project, or remove the others, before they can set another. Who is alone in a project can confirm nobody, and is told its name
  before they delete the passphrase.
- **A deletion of an account is never refused** for this, be it by oneself, by an administrator or as it is unused. Before one deletes an
  account, the page names the projects that nobody can open afterwards, and so does the mail to the owner of an unused one.
- An administrator cannot help with a job from its contents. They see its number and when it failed, and its owner sends them the
  error.

## Steps

A step that is done is taken out, and the others keep their numbers.

| # | Step | Where | Done when |
| --- | --- | --- | --- |
| 6 | What the world is told | README, documentation, the descriptions of the packages and repositories | Each promise has beside it what is not protected |
| 7 | Passkeys | Cloud, pages | In a browser with a virtual authenticator, somebody without a passphrase opens an encrypted project with a passkey. One without `prf` is refused, and a removed one opens nothing. A recovery code opens once, and the next one is shown |

**The test that it is true** is `api/tests/traces.rs`. It puts a rare word into a file, a circuit's name and a comment of a program, makes
errors that quote it, and measures a known pattern. It runs the jobs on a twin, and stops the programs at each stage, as if the power had
failed. Then it looks for the word and the pattern in every file and database of the cloud and the runner, on SQLite and on
PostgreSQL, and in what the programs have logged, and finds neither. The same test without encryption finds both. Whatever
stores more, as the calibrations do, is added to it.

Step 7 comes before step 6. Before step 6, someone who knows cryptography and has not written it reviews it. The privacy policy changes with the steps.

## Chosen here, and open to change

- One passphrase for a user, and not for each project.
- A new member has to be confirmed by comparing a code. A link that the owner sends could prove the key as well, and would suit a project with
  thousands of members better.
- The number of circuits and shots stays readable, as the statistics have them.
- The name of a project stays readable, as administrators decide on its requests.
