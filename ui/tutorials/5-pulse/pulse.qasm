OPENQASM 3.0;
defcalgrammar "openpulse";

bit c;

cal {
  play(q12_drive, gaussian(0.05, 28ns, 7ns));
}
c = measure $0;
