OPENQASM 3.0;
include "stdgates.inc";

const duration wait = 20us;

qubit q;
bit c;

h q;
delay[wait / 2] q;
x q;
delay[wait / 2] q;
h q;
c = measure q;
