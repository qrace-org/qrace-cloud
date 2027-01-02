# Roadmap

What is left to do. The commit that finishes an item deletes it here, and one that finds or leaves a gap adds it.

## Run

- A button **Circuit** beside **Python** draws the file in front, next to the editor, and again as one types. The language server, which
  runs in the browser already, gives the SVG of qrace's `draw_svg`, light or dark. Where there is nothing to draw, as in a file with
  errors or a loop on what is measured, the button is disabled and its tooltip says why.
- A program of pulses alone has an empty circuit. It is drawn as its pulses over time, with a line for each port.
- Tutorials on OpenQASM 3 and OpenPulse, beside the editor: a lesson on one side and its program on the other, with a check of each step
  and one's progress. They run on a simulated chip. Each lesson is a folder of Markdown and programs that the tests run, so that lessons
  can move to a repository of their own once there are many.

## The cloud

- A cloud is one process. Several would share the links of the runners, over the database or a queue.

## Calibration by users

- Users calibrate the chips they have leave for, in bookings made for it, and keep what they find. The steps, in order, are in
  [the plan](./plans/calibration.md), for version 2027.2.0.

## Privacy

- Projects that choose it are encrypted: their files, circuits, calibrations and results can be opened only by their members, at the
  cloud and at the runner. The steps are in [the plan](./plans/encryption.md), for version 2027.2.0.
