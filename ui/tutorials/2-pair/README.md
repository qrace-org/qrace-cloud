---
level: beginner
---

# Two coins that agree

Throw two coins, and they agree half of the time. Two qubits can be tied together so that they agree, though nobody can say
beforehand on what. This is **entanglement**.

## Two coins with nothing in common

Press **Open**, choose a chip with at least two qubits, and press **Run**:

[two-coins.qasm](two-coins.qasm)

`qubit[2] q;` takes two qubits. We count from 0, so they are `q[0]` and `q[1]`. `bit[2] c;` makes room for two answers.

An outcome now has two digits, one for each qubit. The one on the right is `q[0]`, and the one on the left is `q[1]`. All four
outcomes come up about as often: `00`, `01`, `10` and `11`.

## Tie them together

[pair.qasm](pair.qasm)

One line is different. `cx q[0], q[1];` flips `q[1]` if `q[0]` is 1, and leaves it alone if `q[0]` is 0. It does so without looking. As
`q[0]` is both at once, the two of them end up as "both 0" and "both 1" at once.

Run it. Nearly all shots are `00` or `11`. Each coin alone is still random, and yet they agree.

The few `01` and `10` are mistakes of the chip. Most chips make more of them in a gate on two qubits than in a gate on one.

## More than glue

Two coins that are glued together agree too. So is this only glue? Throw both once more: in `pair.qasm`, put the line `h q;` right above
`c = measure q;`. Without a number, `q` means both qubits.

They still agree. Glued coins, each thrown again, would agree half of the time only.

Einstein called this "spooky". It sends no message, as each qubit alone shows nothing but chance. That nothing was agreed on
beforehand takes more to prove than this: look for "Bell test" when you want to know how.

## Ideas to try

Press **Open** again for each idea, so that you begin with the program as it was.

- Make them always disagree: in `pair.qasm`, put the line `x q[1];` below the `cx` line. Then try other places, and `x q[0];`. Some of
  them change nothing. Can you say why?
- Look too early: put the line `c = measure q;` both below the `cx` line and at the end, with `h q;` between the two. What is left of the
  agreement?
- Run `pair.qasm` on two chips, a few times on each. Which has fewer `01` and `10`?
- If your chip has three qubits, tie a third one to them. Change both `2` to `3`, and put the line `cx q[1], q[2];` below the `cx` line.
