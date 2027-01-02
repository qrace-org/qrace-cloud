# Administration

Administrators have four more pages in the menu, under **Administration**: chips, projects, users and announcements. A click on a
name in a list opens it. What they do is noted in the table `audit` of the database.

[`accounts.admins`](configuration.md#signing-in) names the first administrators, and they make others on the page **Users**.

## Chips

The page of a chip is where it is switched off and calibrated.

- **Disable** has it take no new jobs. Those in its queue wait until it is enabled again.
- **Calibration schedule** lists the calibrations that the chip can do: the full one, and the
  [recipes](../runner/configuration.md#recalibration-recipes) of its runner.
  - **Run** starts one once the queue is empty, and new jobs wait until it has finished. If the full one has a schedule, that starts
    again from now. If it has none, it runs once.
  - **Edit** says when the full one starts and how often it comes again. The runner's settings say it of the recipes.
- **Calibration** draws the one that runs, or else the last one, as a graph. Each step is below those that it needs, with how it goes
  and how many of its qubits or couplers it calibrated. A qubit that failed a step is left out of those after it.
  - **A step** that is chosen shows what it found of each qubit or coupler: the values and their errors, what was measured with the
    curve fitted to it, and why it failed. **Sets** names the parameters that it changes. Of a sweep with many lines, the chart has
    the first, the middle and the last. Of single shots, it has the share in each state, or where they are in the IQ plane if the
    step tells the states apart.
- **Calibration history** has all that have begun or wait. The name of one leads to its page, with its graph. **Cancel** takes back
  one that waits, or stops the one that runs before its next step. The chip then keeps the parameters that it had.
- **Details** has the version of the runner. It is marked if its year or month is not the cloud's.

![A calibration, and what one of its steps found of a qubit](../pages/pictures/calibration.png)

[Adding, moving and deleting a chip](configuration.md#devices) is on the page **Chips** that everyone has.

## Projects

- **New project** needs the email of its owner, who must have signed in once. Only the owner lets others into it. Its leave to use
  pulses comes after that, in the project itself.
- **Add** beside **Time** gives it more time than it has. A negative amount takes time away.
- **Add** beside **Extra storage** lets its members keep more files than `max_project_file_bytes`.
- **Pulses** lets its jobs set the pulses themselves.
- **Disable** has its members run no jobs for it until it is enabled again.
- **Delete** ends its tokens too, and the time that it has left is lost.
- **Transfer**, in the menu of a member, makes them the owner. It is there only if the owner is disabled, and only for members
  who are not. Otherwise the owner does it, and only they change the name, the description and the members.

## Approvals

Requests for time, storage, projects, pulses and calibration are under **Approvals**. Owners of projects have that page too, for those
who want to join. An administrator sees there who resolved each, and no request to join somebody else's project.

A **Booking** is there if it is for calibration, with its chip and its time. It holds that time until it starts, and is cancelled if nobody
approved it by then. Once approved, nothing of others runs in it, and none of the chip's own calibrations starts in it. To calibrate
at once, cancel it on the page of the chip's bookings, also if it has begun. The user is told.

## Users

Someone is in the list once they have signed in.

- **Role** makes them an administrator, or takes that back.
- **Calibration access** says which chips they may book for calibration. It is there for chips whose [laboratory](../runner/cloud.md) allows
  that. Each booking still needs an approval. Taking the access back cancels their bookings for calibration, also one that has begun.
- **Disable** signs them out and deletes their tokens, and they cannot sign in until they are enabled again.
- **Delete** deletes their jobs, tokens, requests, bookings and personal project. Only records without their name stay. Other projects
  that they own come first: disable the user, and transfer each to a member who is not disabled, or delete it if there is none.

## What administrators can read

| | They see | They do not see |
| --- | --- | --- |
| A job | Whose it is, its chip, project and times, how it ended, how long it ran, and how many circuits and shots it has | Its name, circuits, results, files and error |
| A project | Its name, description, members, time and storage | Its files, unless they are a member |

They can cancel the job of somebody else, on its page `/run?job=<id>`, but not delete it. Someone who needs help with a job sends them
its error.

Two others can read more, whatever the pages show:

- Whoever runs the server of the cloud can read all that is on it.
- Whoever runs the computer of a chip can read the jobs that run there. Tell your users which computers those are.

## Announcements

An announcement has a title, a message of up to 5000 characters and a severity. It is for everyone, who see it above each page, or
for selected users, who get it by email too unless they have turned that off. It lasts for an hour if nothing else is chosen. Without
an end it stays until it is deleted, which the cloud does itself [`notice_days`](configuration.md#privacy) after its start. One that
starts later is shown when its time comes, also on pages that are open.
