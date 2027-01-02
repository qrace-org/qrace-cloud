---
level: expert
---

# A gate of your own

A chip comes with its own `x`. You can give a program another one, and wherever the program says `x` it then plays your pulses. This is
how new gates are tried out.

You should know frames and amplitudes, as in [Play a qubit by hand](../5-pulse/README.md). Your project needs pulses, as there.

## Replace a gate

[own-x.qasm](own-x.qasm)

`defcal x $0 { … }` says what `x` is on the first qubit: two pulses, each of which turns the qubit by 90°. The program below it knows
nothing of pulses. It has one `x`, and nearly all shots say `1`.

Your `x` counts for `$0` and for what comes after it in the program. Every other gate stays the chip's, also those that do the same or a
part of it: `rx(pi)`, `sx`, `y` and `h`.

`$0` is the first qubit of the chip, and `q12_drive` the frame of that qubit on the chip `sim_2q`. On another chip, put in the frame that the
editor offers for `drive`, and the amplitude that turns your qubit by 90°.

## Is it a good one?

Once shows little. Do it 21 times: put `for int i in [1:21] { x $0; }` in place of the `x $0;` below the `defcal`. An error of the angle adds
up 21 times, and the shots say `1` less often. Change 0.092 to 0.09 to see it: one `x` hides the difference, and 21 do not.

Now take the `defcal` out, so that the chip's own `x` runs. Which is better?

## Invent one

A `defcal` need not replace anything. This one is for a gate that no chip has:

[echo.qasm](echo.qasm)

`rest` waits for 10 µs, with an `x` in the middle, so that what went wrong slowly in the first half is undone in the second. The `x` in it is
the chip's own, unless you define yours above it.

The program throws a coin, rests, and catches it: without errors every shot says `0`. Now put `delay[10us] $0;` in place of `rest $0;` below
the `defcal`. On `sim_2q` the shots turn over, and about nine of ten say `1`! The frequency of its pulses is about 50 kHz beside that of
the qubit, and in 10 µs that makes half a turn. Your gate takes it out.

## Ideas to try

- `rest` with one `x` also flips the qubit. Make one that only rests, with two `x`, at a quarter and at three quarters of the time.
- Put `shift_phase(q12_drive, pi);` between the two pulses of your `x`, and `shift_phase(q12_drive, -pi);` after them, as a shift stays until it
  is taken back. The second pulse now turns the qubit back. What does `pi / 2` do?
- Make your `x` faster: two times `gaussian(0.322, 8ns, 2ns)`, 21 times over. It is worse, as a short and strong pulse also reaches the
  level above 1. Then play `drag(0.322, 8ns, 2ns, -3.7e-10)` in its place. Its last number, in seconds, shapes the pulse against that. Try
  others, and the other sign.
- Play a shape of your own: `play` takes a list of samples too, as in `waveform w = {0.1, 0.2, 0.1};`. Each chip has its limits, and says so if you
  go beyond them.
