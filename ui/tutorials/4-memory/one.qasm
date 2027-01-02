OPENQASM 3.0;
include "stdgates.inc";

const duration wait = 20us;

qubit q;
bit c;

x q;
delay[wait] q;
c = measure q;
