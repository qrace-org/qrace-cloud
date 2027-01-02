---
level: expert
---

# Play a qubit by hand

A chip knows no gates. An `x` is a short microwave pulse at the frequency of a qubit, and someone found out how strong it has to be.
Here you find it yourself, in **OpenPulse**, the part of OpenQASM for pulses.

Your project needs pulses. The page **Projects** says whether they are enabled. If not, **Request pulses** asks an administrator, so do it
before you have the time to play.

## Play a pulse

Choose the chip `sim_2q`, if there is one, or any other that takes pulses.

[pulse.qasm](pulse.qasm)

- `defcalgrammar "openpulse";` says that what is in a `cal` block is OpenPulse.
- `q12_drive` is a **frame**: the line to a qubit, with a clock that has the frequency and the phase to play at. `q12` is the name of the
  qubit on the chip.
- `gaussian(0.05, 28ns, 7ns)` is the shape, a bell. 0.05 is its height, as a part of the most that the electronics can play. It is 28 ns
  long, and its sigma is 7 ns.
- `$0` is the first qubit of the chip. On `sim_2q` that is `q12`, and `$1` is `q13`.

On another chip, type `drive` in the editor: it offers the frames of the chip that you chose. Take the one of the qubit that you
measure. With another you play on one qubit and look at the other, and nothing tells you.

Run it. On `sim_2q` about a fifth of the shots say `1`.

## Make it stronger

Change the amplitude from 0 to 0.5 in steps of 0.05, and write down the share of `1` each time. It does not just grow. It rises to
nearly all, falls to nearly none, and rises again: a pulse **turns** the qubit, and twice as strong a pulse turns it twice as far. These
are **Rabi oscillations**.

Go around the first top again, in steps of 0.01. The best amplitude there makes a 0 into a 1: you have calibrated a **π pulse**, which does
what `x` does. Half of it makes a coin in the air.

The chip's own `x` is still another pulse, shorter and stronger. [A gate of your own](../6-gate/README.md) puts yours in its place.

## Ideas to try

- Play the pulse twice, each at half of the amplitude. Is it the same?
- Make it twice as long: `56ns`, with a sigma of `14ns`. Which amplitude is right now?
- Play out of tune: in the `cal` block, put `shift_frequency(q12_drive, 10e6);` before the pulse. The number is in Hz. How far off
  does the share of `1` fall to a half, and how far with the longer pulse? Try below the frequency too: a qubit has more levels than 0
  and 1, so the two sides differ a little.
- Play eleven π pulses: in the `cal` block, write `for int i in [1:11] { … }` with your `play` in place of the dots. Both ends count, so
  these are eleven. They should make a 1 again, but a small error is now eleven times as large. Change the amplitude in steps of 0.002, no
  more than 0.01 away from your top, and find the most `1`.
