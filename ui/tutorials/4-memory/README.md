---
level: intermediate
---

# How long a qubit remembers

A qubit forgets, usually within some millionths of a second. All of a program has to be done before that, so this is one of the first
things to know of a chip. Here you measure it yourself.

## How long a 1 stays 1

[one.qasm](one.qasm)

`x` makes a 1, `delay` waits for 20 µs, and then you look. Some shots say `0`: the qubit has lost its energy and fallen back.

Run it with `0us`, `20us`, `40us`, `80us` and `160us` for the wait, and write down the share of `1` for each. It falls by the same factor in
the same time, as the amount of a substance does in a reaction of first order. After the time **T1**, 37% of the share at `0us` are left.

For a number with more behind it, plot the shares and fit `exp(-t / T1)`. With 1024 shots a share is right to about 1.5 points. More
shots or another run make it better.

Where T1 was measured when the chip was calibrated, the page of the chip under **Chips** says it. How close do you come?

## How long a superposition lasts

[between.qasm](between.qasm)

Two `h` in a row undo each other, so with a wait of `0us` every shot says `0`. During the wait the qubit is between 0 and 1, and what
holds the two parts together fades. In the end the second `h` finds nothing to undo, and half of the shots say `1`.

The time for this is **T2**. The share of `1` grows as `(1 - exp(-t / T2)) / 2`, so it is about 32% after a wait as long as T2. Take the
same waits as before. T2 is at most twice T1, and often shorter.

The `x` in the middle is an **echo**. What goes wrong slowly and evenly in the first half of the wait runs backwards in the second, and is
undone.

## What the echo hides

Take the line `x q;` out, and go from `0us` to `40us` in steps of `4us`. On a chip whose frequency is known exactly, this changes little. On
`sim_2q` the share of `1` now goes up to nearly 90%, down again, and up again!

The qubit and the clock that plays its pulses are not quite in tune. You have just measured by how much: the frequency between
them is one divided by the time of one up and down. 20 µs are 50 kHz, which is a hundred thousandth of the frequency of the qubit. No
calibration is perfect, and every real chip drifts away from its own.

## Ideas to try

- How many gates can a program have? In `between.qasm`, put `for int i in [1:100] { x q; }` in place of the three lines between the two `h q;`.
  Then try 1000 and 2000. Keep the number even, so that the gates undo each other.
- Do pairs forget faster? Take two qubits. Tie them together with `h q[0];` and `cx q[0], q[1];`, wait as above with `x q;` in the middle, and
  undo it with `cx q[0], q[1];` and `h q[0];`. Without a wait nearly every shot says `00`.
- Measure all qubits of a chip at once: write `qubit[2] q;` and `bit[2] c;`. The right digit of an outcome is `q[0]`, so add up the two outcomes
  that end with `1`.
