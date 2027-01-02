OPENQASM 3.0;
include "stdgates.inc";
defcalgrammar "openpulse";

// Waits for 10 us, with an x in the middle.
defcal rest $0 {
  delay[5us] $0;
  x $0;
  delay[5us] $0;
}

bit c;

h $0;
rest $0;
h $0;
c = measure $0;
