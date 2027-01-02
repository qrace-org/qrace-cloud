# Proposal: files that only members can read

The files of a project, and the circuits and results of its jobs, are someone's work. This page compares ways to encrypt them where
they are stored. Nothing of it is decided, unlike [step 1 of calibration by users](calibration.md#1-ones-own-work-stays-ones-own), which
comes first: it takes away what an administrator can read through the pages and the API. Encryption is for what is left: who reads the
database, the disk or a backup.

## Who can read what is stored

| | Today | 1. A key at the server | 2. A key that members unlock | 3. Encrypted in the browser |
| --- | --- | --- | --- | --- |
| An administrator, in the pages | Yes, until step 1 | No | No | No |
| Who has a copy of the database or a backup | Yes | No, without the key's file | No | No |
| Who runs the server, from what is stored | Yes | Yes | No | No |
| Who runs the server and changes its program | Yes | Yes | Yes, once a member signs in | Yes: it serves the page that encrypts |
| Who runs the computer of a chip | The jobs | The jobs | The jobs | The jobs |

The last row stays: a chip's computer has to read a circuit to run it. Administrators say which computers those are.

## 1. A key at the server

Each project gets a random key, which encrypts its contents. The project's key is itself encrypted with the key of the server, in a file whose
place the configuration says.

- Users notice nothing. All that the cloud does with files stays: checks, writing together, versions, archives and git.
- That file must not be in the cloud's folder, which is [backed up whole](../docs/src/cloud/deployment.md#keep-it). It needs a backup
  elsewhere: if it is lost, so are all contents.

## 2. A key that members unlock

The key of a project is stored only in forms that a member can open:

- **Each user has a pair of keys.** The public one is stored as it is. The private one is stored encrypted with a passphrase, which the cloud
  does not keep.
- **The project's key is encrypted for each member**, with their public key. Only who can open it can do that for another, so only a
  member can let someone in.
- **Public keys have to be proven.** Who writes to the database could put their own in place of a member's, and would be given the
  project's key. So the project's key also signs the public keys in the project, and one without that signature is not
  used. Who lets someone in compares a short code of their key with them.
- **A token has a copy of its own**, encrypted with the secret of the token, of which the cloud has only the hash. So only a member can
  make a token that reads files.
- **Results** arrive when nobody is there. They are encrypted with a public key of the project, whose signature nobody can check at that
  moment. So who writes to the database could still read the results that arrive until a member signs in and the false key is found.

While a member is signed in, the cloud can open the project's key in its memory, so that it checks files and writes archives as today.

What it costs:

- **A passphrase beside the sign-in.** Google, Microsoft and others tell the cloud who someone is, but give it no secret to encrypt with.
  It is asked for once in each new browser.
- **What is lost stays lost.** Without the passphrase and a recovery code, the files of a project with one member are gone. No
  administrator can help. In others, a member lets them in again.
- **A member who leaves** knew the key, so the project gets a new one, and its contents are encrypted again.

## 3. Encrypted in the browser

As 2, but the cloud never has the key. Then the cloud can no longer check that a file is OpenQASM, apply the changes of people who write
together, or make archives and git repositories. All that would move into the pages, and into every other program
that uses the API. It protects little more than 2, as the cloud serves the page that encrypts.

## Recommendation

1. Step 1 of calibration by users.
2. A key at the server. It is small, costs users nothing, and its keys by project are what the next one needs.
3. A key that members unlock, as a choice for each project, for those whose work is worth a passphrase.

## To decide

- Is a passphrase acceptable, and that files are lost with it?
- Is it a choice for each project, or for all?
