# Changelog

All notable changes to qrace-cloud are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions are `{year}.{minor}.{patch}`. An entry starts with the part it is about.

## [Unreleased]

The first release, 2027.1.0. The pages come from tergite-frontend's dashboard, the cloud from its server MSS, and the runner from
tergite-backend.

### Added

- **Cloud**: many chips behind one address on the internet, for people who sign in with their organization: with projects, time on
  the chips, bookings, requests and notices, over a documented HTTP API. The runners connect to it, and open no port.
- **Cloud**: administrators add, move and delete chips while it runs. `qrace-cloud new-chip` adds one on the server.
- **Runner**: `qrace-runner register` connects it to a cloud with a token that works once.
- **Cloud**: it says which of one's circuits a chip would not run, in which line and why, before there is a job of them.
- **Cloud**: it takes jobs only for chips that are online, and says of another that it is not available now.
- **Cloud**: `qrace-cloud sign-in` prints an address that signs a browser in without a provider, for trying the pages on one's own
  computer.
- **Cloud**: the file of what a job measured goes to whoever asks for it while it still comes from the runner, so that a large one
  begins at once.
- **Cloud**: a booking can be moved to another time in one step, and an administrator can grant another time than was asked for.
- **Cloud**: someone whose email changes at the provider has the new one from their next sign-in, unless another user has it.
- **Cloud**: a request says who decided on it, to those who may decide.
- **Cloud**: administrators list all announcements, also those for later or over, with whom each is for.
- **Cloud**: what one exports has one's bookings, past ones too, and names the chips that were offline.
- **Cloud**: a package for Debian and Ubuntu with the program, the pages and the service. Its configuration has every setting with
  what it does and its recommended value, and an upgrade leaves it as it is.
- **Runner**: jobs on one or more chips with bookings, a queue and recalibration on a schedule or by recipe, for a cloud or for
  clients with registered keys.
- **Runner**: jobs at `meas_level` 0, 1 and 2, with all that a job measured in a `.npz` file, which numpy opens.
- **Runner**: it says what is wrong with circuits before there is a job of them, at `POST /jobs/check`, with the line and the column.
- **Runner**: a package for Debian and Ubuntu, with a service for each instance. `runner.env` has every setting with what it does
  and its recommended value.
- **Runner**: it tells the cloud its version when it connects, and both log it if their minor versions differ. The cloud's API gives it
  with each chip.
- **Runner**: its log says when it is linked to its cloud or loses the link, whatever `QRACE_RUNNER_LOG_LEVEL` is.
- **Runner**: it deletes bookings `QRACE_RUNNER_PAST_BOOKING_DAYS` days after their end, and keeps them for good without that
  setting. It tells the cloud how long it keeps jobs and bookings, for the privacy policy.
- An archive with the programs for macOS on Apple silicon, to try them.
- **Pages**: the version of the cloud that serves them.
- **Cloud**: a project has the number of its members, which the lists of projects show.
- **Runner**: it estimates when a waiting job starts, from the jobs and bookings before it. The page of the job shows it.
- **Runner**: a job that is cancelled while it runs stops within a second or two, and the chip is free for the next.
- **Runner**: a laboratory can keep its cloud from administering the device, and from sending pulses.
- **Pages**: lists show all their entries, also beyond the 200 that the cloud gives at once.
- **Pages**: signing in and out, with all the ways that the cloud offers. If it fails, the page says why.
- **Pages**: the bars around the pages: the menu, the choice of project and the time it has left, light and dark.
- **Pages**: they show what changes in the cloud without a reload, also what others do and announcements that start or end.
- **Pages**: the chips of the cloud, and a page for each with its state, the jobs that wait, its qubits, its parameters and its next
  bookings.
- **Pages**: administrators add a chip, move it to another computer and delete it. The page shows the command for its runner, and when it
  was run.
- **Pages**: running circuits: an editor for OpenQASM that marks what the chip would not run, the same in Python, and one's jobs with
  their counts and the file of all that they measured.
- **Pages**: tokens for programs, each with an expiry and the lines of Python that use it.
- **Pages**: projects, with the time that they have left. Their owner adds and removes members, transfers the project or deletes it, and
  a member can leave.
- **Pages**: requests for time, a new project, access to a project or pulses, with the status of each.
- **Pages**: approvals, for owners and administrators to approve or reject what others request, with the number that is pending in the menu.
- **Pages**: the bookings of a chip, on a calendar or on a phone as a list, to book it and to cancel. What the chip would refuse is said
  before it is asked.
- **Pages**: a dashboard with the chips, one's next bookings on all of them, and one's last jobs.
- **Pages**: administration: chips are disabled and calibrated, now or on a schedule, projects are created, changed and deleted, users are
  disabled, deleted or made administrators, and announcements are published and deleted. A runner of another minor version than the cloud is marked.
- **Cloud**: a page of the documentation about what administrators do.
- **Pages**: a calibration as a graph of its steps, while it runs and after it. Each step has what it found of every qubit and coupler,
  with the measured sweep and the curve fitted to it. Single shots are shown as the share in each state, or in the IQ plane.
- **Pages**: notifications behind a bell in the top bar, with the number of unread ones, and announcements to everyone above the page.
- **Pages**: settings, to choose what comes by email, to leave the statistics, to export one's data and to delete the account.
- **Pages**: a privacy policy that needs no sign-in, with what is kept about people, for how long, and what the operator says in
  `[privacy]`. The log names what is not set there.
