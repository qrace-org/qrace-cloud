---
level: intermediate
---

# One question instead of two

Somebody hides a prize behind one of four doors, and answers only "yes" or "no" when you ask about a door. You need a bit more than
two questions on average. A quantum program needs one, which is about all four doors at once. This is **Grover's search**.

You should know `h`, `x` and `cx`, and how to read an outcome such as `10`: its right digit is `q[0]`.

## Run it

[search.qasm](search.qasm)

The doors are `00`, `01`, `10` and `11`, and the prize is behind `11`. More than eight shots of ten should say so.

`gate` gives a name to a few lines, here `mark` and `amplify`. In both, `a` stands for `q[0]` and `b` for `q[1]`.

`mark` is the one who hid the prize. We had to write it ourselves, so we know the answer. In a real search it would be a check, such
as "does this key open the lock?", which knows the right key when it sees it and cannot name it.

## How it works

Every outcome has an **amplitude**, here a number that may be negative. Its square says how likely the outcome is. At the start `00` has
1, and the others have 0.

| Step      | 00  | 01  | 10  | 11  |
| --------- | --- | --- | --- | --- |
| `h q;`    | ½   | ½   | ½   | ½   |
| `mark`    | ½   | ½   | ½   | −½  |
| `amplify` | 0   | 0   | 0   | −1  |

- `h q;` makes all four as likely.
- `mark` is the question. Its `cz` turns the sign of `11`. If you measured now you would see nothing of it, as −½ squared is ¼ too.
- `amplify` takes twice the average from each. The average is ¼, so ½ becomes 0, and −½ becomes −1. Its square is 1: the prize.

Why does `amplify` do that? `h` on both qubits gives `00` half the sum of the four, which is twice their average. The `x`, `cz` and `x` turn
the sign of `00` alone. The last two `h` spread this change evenly over all four.

## Why it matters

With four doors, one question is enough. With a million doors you need about 800 in place of 500 000. It is never one for all: each
question makes the prize a little more likely, and the program asks again and again before it measures.

Each of the shots asks anew. On a chip without mistakes a single shot would do here.

## Ideas to try

- Hide the prize behind `00`. In `mark`, put `x a;` and `x b;` both before and after the `cz`. Then find out how to hide it behind `01`
  or `10`.
- Ask twice: write the lines `mark q[0], q[1];` and `amplify q[0], q[1];` a second time before the measurement. It gets worse! Work out
  the next two rows of the table to see why.
- Take the line `amplify q[0], q[1];` out, and check that the sign alone cannot be seen.
- Hide two prizes: put `z a;` in place of the `cz` in `mark`. What is the average now?
