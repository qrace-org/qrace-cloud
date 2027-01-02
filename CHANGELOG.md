# Changelog

All notable changes to qrace-cloud are listed here. The format follows [Keep a
Changelog](https://keepachangelog.com/en/1.1.0/), and versions are `{year}.{minor}.{patch}`, with `-rc.{number}` for a
candidate. An entry starts with the part it is about: the cloud, the runner or the pages.

## [Unreleased]

### Added

- **Cloud**: the members of a project keep circuits as files, in folders, up to `max_project_file_bytes` together. Several may
  write in one file at once. Before, a circuit was kept in its jobs only.
- **Cloud**: a file that is uploaded has to be OpenQASM 3, or the line and the reason are told. A folder is downloaded as a
  `.zip`.
- **Cloud**: versions of a file, with who made each and a message. A job names the version that it ran.
- **Cloud**: the files of a project and their versions go to git and come from it, as a bundle at `/projects/{id}/files/bundle`.
- **Cloud**: a user asks for more storage for the files of a project, which an administrator grants or gives unasked.
- **Cloud**: a job tells its measurements one by one, at `/jobs/{id}/measurements`, with at most 2000 of the shots. Before, one had to
  download the whole `.npz` file.
- **Runner**: a circuit includes files of its own, sent with it as `includes`. Only `stdgates.inc` and `qelib1.inc` could be included.
- **Pages**: Run is an editor for the files of a project, with folders, tabs, and results below or beside them. Files save
  themselves, and several people see each other write. It had one circuit at a time, which was gone with the tab.
- **Pages**: a file has a history. Ctrl+S saves a version, and so does each run. One is compared with the file side by side, and
  restored.
- **Pages**: circuits are uploaded as files, by a button or by dropping them on the list, and files and folders downloaded.
- **Pages**: all files are downloaded as a git repository too, with their history, and one is uploaded.
- **Pages**: a job's circuits are saved to files, also several at once. Before, one circuit could be put into the editor.
- **Pages**: a job shows its raw data: the shots of each qubit in the IQ plane, coloured by their outcome, or the signal over time.
- **Pages**: an administrator sees the calibration of the chosen chip on the page Run too, as it goes.
- **Pages**: a file includes others of its project, by their path from its folder. They are sent with it, and a mistake in one is told
  with its name.
- **Pages**: storage is requested beside what is used of it, and given to a project under Administration.
- **Pages**: the browser remembers whether the menu is collapsed.
- **Pages**: the editor of a circuit marks a mistake as it is typed, finishes the circuit's own names, shows what a name is under
  the pointer, and formats with Shift+Alt+F. It marked mistakes only once the circuit was run.

## [2027.1.0-rc.3] - 2027-01-01

### Changed

- **Runner**: with qrace 2027.1.4, a recipe's `cz_parametrization` takes half to a third of the time on a broad sweep of currents,
  and its `coupler_dc_spectroscopy` finds the curve of more couplers.

### Fixed

- **Cloud**: the NOTICE of the packages names tergite-frontend, tergite-backend and shadcn/ui, whose code qrace-cloud has in it,
  with their authors and licences. It left them out.

## [2027.1.0-rc.2] - 2027-01-01

### Added

- **Cloud**: each project has the number of its members, which the lists of projects show.
- **Runner**: an estimate of when a waiting job starts, from the jobs and bookings before it. The job's page shows it.
- **Runner**: settings with which a laboratory keeps its cloud from administering the device, or from sending pulses.
- **Pages**: the single shots of a calibration, as the share in each state or in the IQ plane.

### Changed

- **Cloud**: the file of what a job measured is passed on while it still comes from the runner. A large one began only
  once all of it had come.
- **Runner**: a job that is cancelled while it runs stops within a second or two. It used to run to its end.

### Fixed

- **Pages**: some lists ended at the first 200 entries, which is as many as the cloud gives at once.

## [2027.1.0-rc.1] - 2027-01-01

The first candidate. The pages come from tergite-frontend's dashboard, the cloud from its server MSS, and the runner
from tergite-backend.

### Added

- **Cloud**: many chips behind one address, for people who sign in with their organization. It has projects with time on
  the chips, bookings, requests, notices and a documented HTTP API. The runners connect to it, and open no port.
- **Cloud**: administrators add, move and delete chips while it runs. `qrace-cloud new-chip` adds one on the server.
- **Cloud**: circuits that a chip would not run are refused before there is a job of them, with the line and the reason.
- **Cloud**: jobs are taken only for chips that are online.
- **Cloud**: a booking is moved to another time in one step.
- **Cloud**: a request shows who decided on it, to those who may decide. An administrator can grant another time than
  was asked for.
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
- **Runner**: jobs at `meas_level` 0, 1 and 2, with all that a job measured in a `.npz` file for numpy.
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
- **Pages**: an editor for OpenQASM that marks what the chip would not run and shows the same in Python, and one's jobs
  with their counts and files.
- **Pages**: the bookings of a chip on a calendar, or as a list on a phone, to book and to cancel. What the chip would
  refuse is said before it is asked.
- **Pages**: a calibration as a graph of its steps, while it runs and after it, with the sweep and the fitted curve of
  every qubit and coupler.
- **Pages**: projects with the time that they have left. Owners add and remove members, and transfer or delete the
  project. Members can leave.
- **Pages**: requests for time, a new project, access to a project or pulses. Owners and administrators approve or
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
