# Changelog

All notable changes to qrace-cloud are listed here. The format follows [Keep a
Changelog](https://keepachangelog.com/en/1.1.0/), and versions are `{year}.{month}.{patch}`, with `-rc.{number}` for a
candidate. An entry starts with the part it is about: the cloud, the runner or the pages.

## [Unreleased]

### Changed

- **Cloud**, **Pages**: questions, notices and mails about a digital twin say that it is one, and its requests keep that. Before, only the
  lists and pages did, and requests only while the chip was there.

## [2027.2.0-rc.1] - 2027-01-02

### Added

- **Pages**: the owner of a project changes its name and description on the page Projects. Before, only the API let them.
- **Pages**: Run warns when the storage of a project is full, with a link to ask for more. Before, a file then ran without a version
  and nothing said so.
- **Pages**: the button Circuit in Run shows the circuit of a file beside it, drawn again as one types. It is drawn in the browser.
- **Pages**: the editor of Run completes the names of a chip's frames, such as `q12_drive`, if the chip takes pulses.
- **Pages**: Run has tutorials beside the editor, from a first circuit to pulses of one's own. Their programs open as new files.
- **Runner**: a new simulated chip takes pulse-level jobs. Before, it refused them until its operator set pulse limits. One that was made
  with 2027.1.0 still refuses them: add these lines to the end of its `runner_config.toml` and restart it.

  ```toml
  [pulse_limits]
  max_amplitude = { drive = 1.0, readout = 1.0, coupler = 1.0 }
  max_frequency_offset = 400e6
  max_energy_per_shot = { drive = 1e-4, readout = 1e-4, coupler = 1e-4 }
  max_energy_per_job = { drive = 10.0, readout = 10.0, coupler = 10.0 }
  max_pulse_duration = 500e-6
  max_samples_per_waveform = 16384
  max_capture_duration = 16e-6
  ```
- **Cloud**, **Pages**: one sets a passphrase in Settings, and comes back with a recovery code if it is lost. It opens one's encrypted
  projects.
- **Cloud**, **Pages**: the files of an encrypted project are stored so that only its members can open them, and one who has left opens
  nothing new.
- **Cloud**, **Runner**: each release has a file `SHA256SUMS`, to check its packages with. Before, one compared them by eye with what
  GitHub shows.
- **Cloud**: a token that a member makes for an encrypted project opens it, until the token ends. Before, no token did.
- **Cloud**, **Runner**: the circuits, results and errors of a job of an encrypted project are stored so that only its members open them,
  at the runner too. A runner older than 2027.2 gets no such job.
- **Cloud**: the owner of a project turns its encryption on and off, with all that is in it. Its jobs from before are encrypted at the cloud, and
  deleted at their chips as soon as each is online.
- **Cloud**, **Pages**: whoever asks for a new project can have it encrypted from its start. Nothing is stored in it before its owner has
  opened it.
- **Pages**: the owner of a project switches its encryption on and off on the page Projects, which says for which chips it waits.
- **Pages**: a lock is beside the name of each encrypted project and job, and above the files in Run.
- **Pages**: the privacy policy says what is kept about keys and for how long, and that whoever runs the server cannot read the files and
  jobs of encrypted projects from what is stored.
- **Pages**: Run asks before it sends a job of an encrypted project to a chip that has another computer, and says why a job does not open
  or for what it waits.
- **Cloud**, **Pages**: the last member who can open an encrypted project cannot leave it, nor delete their passphrase, before another one
  is confirmed. Whoever deletes an account, and the owner of one that is about to be deleted as unused, is told which projects nobody can
  open afterwards.
- **Cloud**, **Runner**, **Pages**: a chip can be booked for a project, and the jobs of all its members then go first. Before, only the
  jobs of the one who booked it did.
- **Runner**: with `QRACE_RUNNER_IS_CLOUD_CALIBRATION_ALLOWED=true`, users with leave book the chip for calibration. Once approved, no job
  of others and no recalibration starts in such a booking. It is `false` unless set.
- **Cloud**, **Pages**: an administrator gives a user leave to book a chip for calibration, by a request or on the page Users, and approves
  each such booking. Both are offered only for chips whose laboratories allow it, and taking it back cancels the bookings.
- **Runner**: a simulated device with `twin_of` is the digital twin of a real one, and `qrace-runner provision --twin-of` makes it from that
  one's configs and calibration. The results files have the attributes `device` and `twin_of`.

### Changed

- **Cloud**, **Runner**: the services of the packages write no core dumps, which would have the contents and keys of encrypted projects.
- **Runner**: it tells the cloud a public key as it opens its link, and has the new route `PUT /jobs/{job_id}/key`. A job of an encrypted
  project has `sealed_result` and `sealed_reason` in its events and its record.
- **Cloud**: administrators see of another's job only whose it is, its chip, project, times, size and how it ended, and can cancel
  it. The job then says so. Before, they read and deleted its circuits, results, files and errors.
- **Cloud**: only the owner of a project adds and removes members and decides on requests to join. Before, administrators did too, and could
  let themselves in.
- **Cloud**: only the owner of a project renames and transfers it. If they are disabled, an administrator can give it to another of its
  members. Before, administrators renamed any project and gave it to anyone.
- **Cloud**: a new owner of a project is told of the requests to join it that wait. Before, only the one before them was.
- **Cloud**, **Runner**: the warning about a cloud and a runner that may not work together asks for the same year and month of both.
  Before, it asked for the same minor version, which their versions do not have.
- **Cloud**: who booked a chip is told if an administrator cancels the booking. Before, it was gone without a word.
- **Cloud**, **Pages**: a digital twin has a badge wherever its name is shown, and its jobs keep it. Before, one could take it for a chip
  where one chooses what to run on.
- **Pages**: dark mode is grey, with the menu in the same navy as in light mode. Before, all of it had a blue tint.

### Fixed

- **Runner**: a circuit that declares a register twice is told that `'q' is declared already`. Before, it was told of more qubits than
  it has.
- **Cloud**: the bookings of a project are cancelled once it is deleted. Before, they held the chip until whoever made them cancelled them.
- **Cloud**: whoever has left a project no longer gets its files with the data about themselves. Before, they got those that they had
  changed last, and the versions that they had made.
- **Cloud**: a job that ended just before its runner lost its power is shown as ended as soon as the runner is back. Before, it stayed
  pending for up to ten minutes.
- **Pages**: Run is disabled until the editor has the file. Before, a click on it did nothing meanwhile, and did not say so.

## [2027.1.0] - 2027-01-02

The first release. The pages come from tergite-frontend's dashboard, the cloud from its server MSS, and the runner
from tergite-backend.

### Added

- **Cloud**: many chips behind one address, for people who sign in with their organization. It has projects with time on
  the chips, bookings, requests, notices and a documented HTTP API. The runners connect to it, and open no port.
- **Cloud**: administrators add, move and delete chips while it runs. `qrace-cloud new-chip` adds one on the server.
- **Cloud**: circuits that a chip would not run are refused before there is a job of them, with the line and the reason.
- **Cloud**: the members of a project keep circuits as files, in folders, up to `max_project_file_bytes` together. Several may
  write in one file at once. What is uploaded has to be OpenQASM 3, or the line and the reason are told.
- **Cloud**: versions of a file, with who made each and a message. A job names the version that it ran.
- **Cloud**: a folder is downloaded as a `.zip`. All files of a project and their versions go to git and come from it, as a bundle
  at `/projects/{id}/files/bundle`.
- **Cloud**: a job tells its measurements one by one, at `/jobs/{id}/measurements`, with at most 2000 of the shots.
- **Cloud**: jobs are taken only for chips that are online.
- **Cloud**: a booking is moved to another time in one step.
- **Cloud**: a request shows who decided on it, to those who may decide. An administrator can grant another time than
  was asked for.
- **Cloud**: a user asks for more storage for the files of a project, which an administrator grants or gives unasked.
- **Cloud**: administrators list all announcements, also those for later or over, with whom each is for.
- **Cloud**: a new email at the provider is taken over at the next sign-in, unless another user has it.
- **Cloud**: the data that one exports has one's bookings, past ones too, and names the chips that were offline.
- **Cloud**: `qrace-cloud sign-in` prints an address that signs a browser in without a provider, to try the pages on
  one's own computer.
- **Cloud**: a package for Debian and Ubuntu with the program, the pages and the service. An upgrade leaves the
  configuration as it is.
- **Cloud**: documentation of what administrators do.
- **Runner**: jobs on one or more chips, with bookings, a queue, and recalibration on a schedule or by recipe. They come
  from a cloud, or from clients with registered keys.
- **Runner**: settings with which a laboratory keeps its cloud from administering the device, or from sending pulses.
- **Runner**: jobs at `meas_level` 0, 1 and 2, with all that a job measured in a `.npz` file for numpy.
- **Runner**: a circuit includes files of its own, sent with it as `includes`.
- **Runner**: an estimate of when a waiting job starts, from the jobs and bookings before it. The job's page shows it.
- **Runner**: `POST /jobs/check` says what is wrong with circuits, with the line and the column.
- **Runner**: `qrace-runner register` connects it to a cloud, with a token that works once.
- **Runner**: it tells the cloud its version, which the cloud's API gives with each chip. Both log it if their minor
  versions differ.
- **Runner**: its log says when it is linked to its cloud or loses the link, whatever `QRACE_RUNNER_LOG_LEVEL` is.
- **Runner**: `QRACE_RUNNER_PAST_BOOKING_DAYS` deletes bookings that many days after their end. Without it, they are kept
  for good. The privacy policy shows how long the runner keeps jobs and bookings.
- **Runner**: a package for Debian and Ubuntu, with a service for each instance and a `runner.env` that explains every
  setting.
- **Cloud** and **Runner**: an archive with the programs for macOS on Apple silicon, to try them.
- **Pages**: a dashboard with the chips, one's next bookings and one's last jobs.
- **Pages**: the chips, each with its state, waiting jobs, qubits, parameters and next bookings.
- **Pages**: Run is an editor for the files of a project, with folders, tabs, and results below or beside them. Files save
  themselves, and several people see each other write.
- **Pages**: that editor marks a mistake as it is typed, finishes the circuit's own names, shows what a name is under the pointer,
  and formats with Shift+Alt+F. What only the chip can refuse is marked once the circuit is run. It shows the same in Python.
- **Pages**: a file has a history. Ctrl+S saves a version, and so does each run. One is compared with the file side by side, and
  restored.
- **Pages**: circuits are uploaded by a button or by dropping them on the list, and files and folders downloaded. A git repository
  is uploaded too, and all files are downloaded as one.
- **Pages**: a file includes others of its project, by their path from its folder. A mistake in one is told with its name.
- **Pages**: one's jobs, with their counts and files. A job's circuits are saved to files.
- **Pages**: a job shows its raw data: the shots of each qubit in the IQ plane, coloured by their outcome, or the signal over time.
- **Pages**: the bookings of a chip on a calendar, or as a list on a phone, to book and to cancel. What the chip would
  refuse is said before it is asked.
- **Pages**: a calibration as a graph of its steps, while it runs and after it, with the sweep and the fitted curve of
  every qubit and coupler.
- **Pages**: the single shots of a calibration, as the share in each state or in the IQ plane. An administrator sees the calibration
  of the chosen chip on the page Run too.
- **Pages**: projects with the time that they have left. Owners add and remove members, and transfer or delete the
  project. Members can leave.
- **Pages**: requests for time, storage, a new project, access to a project or pulses. Owners and administrators approve or
  reject them, and the menu shows how many are pending.
- **Pages**: tokens for programs, each with an expiry and the lines of Python that use it.
- **Pages**: administrators add, move, disable and delete chips, and calibrate them now or on a schedule. The page gives
  the command for the runner of a new chip, and marks a runner of another minor version than the cloud.
- **Pages**: administrators create, change and delete projects, disable and delete users or make them administrators,
  and publish announcements.
- **Pages**: notifications behind a bell, with the number of unread ones, and announcements above the page.
- **Pages**: settings, to choose what comes by email, leave the statistics, export one's data and delete the account.
- **Pages**: a privacy policy that needs no sign-in, with what is kept about people, for how long, and what the operator
  sets in `[privacy]`. The log names what is not set there.
- **Pages**: signing in and out, in all the ways that the cloud offers. If it fails, the page says why.
- **Pages**: changes in the cloud show without a reload.
- **Pages**: a light and a dark theme, and the version of the cloud.
