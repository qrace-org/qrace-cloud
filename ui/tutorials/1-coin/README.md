---
level: beginner
---

# A coin in the air

A bit is 0 or 1. A **qubit** can also be in between, a little like a coin that spins in the air. Only when you look does it land
on one side. Here you throw one.

## Throw it

[coin.qasm](coin.qasm)

- Press **Open** above. That makes a file of your own, which you can change as you like.
- Choose a **Chip** at the top of the page. The page Chips marks some as **Simulator**: a simulator is a program that behaves
  like a chip, and it mostly answers sooner. All others are real chips.
- Press **Run**.

These lines do the work, and the two at the top are the same in both programs:

- `qubit q;` takes one qubit of the chip. It starts as 0.
- `bit c;` makes room for the answer.
- `h q;` throws the coin. Such a step is called a **gate**.
- `c = measure q;` looks, and writes what it sees in `c`.

The chip did this 1024 times, as **Shots** says, and **Results** counts what came out. About half are `0` and half are `1`. It is
rarely exactly half, and another run gives other numbers: that is chance.

## Throw it twice

Throw a real coin twice, and it is as random as before. See what a qubit does:

[twice.qasm](twice.qasm)

It is 0 nearly every time! Here the qubit is no longer like a coin. A coin in the air has a side up at every moment, and we only
do not know which. The qubit is in a **superposition**: it has a part that is 0 and a part that is 1, and a part can count as plus or as
minus.

After two `h`, two ways lead to 1. One counts as plus and the other as minus, so they cancel. The two ways to 0 both count as plus,
so 0 is what is left. Quantum programs are built to make the answers that one does not want cancel like this.

A few shots may still say `1`, as chips make small mistakes.

## Ideas to try

Each new line ends with `;`, and has small letters only.

- In `twice.qasm`, put the line `x q;` above the first `h q;`. The gate `x` turns 0 into 1. What do two throws give now?
- In `twice.qasm`, put the line `c = measure q;` between the two `h q;`. Now somebody looks while the coin is in the air, and nothing
  can cancel any more. **Results** counts the last look.
- In `coin.qasm`, put `rx(pi / 3) q;` in place of `h q;`. The gate `rx` turns the qubit a part of the way from 0 to 1, and `pi` is all the
  way. A third of the way gives `1` in a quarter of the shots. Try `pi / 2` and `pi / 1.5`. What gives nine of ten?
- Press **Circuit** above the editor to see your program as a drawing. **Tutorials** brings you back here.
