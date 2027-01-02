OPENQASM 3.0;
include "stdgates.inc";

// Turns the sign of 11, and leaves the other three as they are.
gate mark a, b {
  cz a, b;
}

// Takes twice the average from each of the four.
gate amplify a, b {
  h a;
  h b;
  x a;
  x b;
  cz a, b;
  x a;
  x b;
  h a;
  h b;
}

qubit[2] q;
bit[2] c;

h q;
mark q[0], q[1];
amplify q[0], q[1];
c = measure q;
