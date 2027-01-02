OPENQASM 3.0;
include "stdgates.inc";
defcalgrammar "openpulse";

// An x in two halves.
defcal x $0 {
  play(q12_drive, gaussian(0.092, 28ns, 7ns));
  play(q12_drive, gaussian(0.092, 28ns, 7ns));
}

bit c;

x $0;
c = measure $0;
