# Changelog

All notable changes to qrace-ui are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- A page that shows the version of the cloud that serves it.
- Signing in and out, with all the ways that the cloud offers.
- The bars around the pages: the menu, the choice of project and the time it has left, light and dark.
- Pages show what changes in the cloud without a reload.
- The chips of the cloud, and a page for each with its state, its qubits, its parameters and its next bookings.
- Tokens for programs, with the days that they are valid and the lines of Python that use them.
- Projects, with the time that they have left. Their owner adds and removes members, gives the project away or deletes it, and
  a member can leave.
- Requests for chip time, a new project, a place in a project or your own pulses, with the answer to each.
- A page for owners and administrators to grant or decline what others ask for, and to look up what was decided. The menu says how
  many requests wait.
- The bookings of a chip, on a calendar or on a phone as a list, to book it and to cancel. What the chip would refuse is said
  before it is asked.

### Changed

- The pages have the logo and the colours of qrace.
- The pages of tergite-frontend's dashboard, from which these come, wait in `old/` until each has moved to `qrace-cloud`'s API.
  The build has none of them.
