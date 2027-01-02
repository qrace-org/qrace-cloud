# Roadmap

What is left to do. The commit that finishes an item deletes it here, and one that finds or leaves a gap adds it.

## Run

- A button **Circuit** beside **Python** splits the editor: the file on the left, its circuit on the right, drawn again as one types, for
  version 2027.2.0. While the file has an error, the last circuit stays, dimmed. Where nothing can be drawn, as of a loop on what is
  measured, the pane says why. The language server, which runs in the browser already, gives the SVG of qrace's `draw_svg`.
- A program of pulses alone has an empty circuit. It is drawn as its pulses over time, with a line for each port.
- Tutorials on OpenQASM 3 and OpenPulse, in the same split: the file on the left, the tutorial on the right, for version 2027.2.0 with
  the first few. A tutorial suggests and never checks or limits what one writes. Its programs are copied or opened as files, and
  run on any chip that one may use. It stays open while one goes on with ideas of one's own.
- Each tutorial is for beginners, intermediates or experts, and is a folder of Markdown and programs, which the tests run. Once there
  are many, they can move to a repository of their own.

## The cloud

- A cloud is one process. Several would share the links of the runners, over the database or a queue.

## Calibration by users

- Users calibrate the chips they have leave for, in bookings made for it, and keep what they find. The steps, in order, are in
  [the plan](./plans/calibration.md), for version 2027.2.0.

## Privacy

- Projects that choose it are encrypted: their files, circuits, calibrations and results can be opened only by their members, at the
  cloud and at the runner. The steps are in [the plan](./plans/encryption.md), for version 2027.2.0.
