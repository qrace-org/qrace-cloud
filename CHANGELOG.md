# Changelog

All notable changes to qrace-ui are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- A page that shows the version of the cloud that serves it.
- Signing in and out, with all the ways that the cloud offers. If it fails, the page says why.
- The bars around the pages: the menu, the choice of project and the time it has left, light and dark.
- Pages show what changes in the cloud without a reload.
- The chips of the cloud, and a page for each with its state, the jobs that wait, its qubits, its parameters and its next
  bookings.
- Tokens for programs, each with an expiry and the lines of Python that use it.
- Projects, with the time that they have left. Their owner adds and removes members, transfers the project or deletes it, and
  a member can leave.
- Requests for time, a new project, access to a project or pulses, with the status of each.
- Approvals, for owners and administrators to approve or reject what others request, with the number that is pending in the menu.
- The bookings of a chip, on a calendar or on a phone as a list, to book it and to cancel. What the chip would refuse is said
  before it is asked.
- Notifications behind a bell in the top bar, with the number of unread ones, and announcements to everyone above the page.
- Settings, to choose what comes by email, to leave the statistics, to export one's data and to delete the account.
- A page on privacy that needs no sign-in, with what the cloud's operator says and how long the cloud keeps things.

### Changed

- The pages have the logo and the colours of qrace.
- The pages need the version of qrace that comes after 2027.1.0-rc.5.
- The pages of tergite-frontend's dashboard, from which these come, wait in `old/` until each has moved to `qrace-cloud`'s API.
  The build has none of them.
