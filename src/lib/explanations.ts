// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.


/** What the words mean that someone new to quantum chips may not know. */
export const EXPLANATIONS = {
  pulses:
    "Instead of the gates that a chip offers, your jobs may say themselves which microwave pulses it plays.",
  T1: "About how long a qubit stays 1 before it falls back to 0: the longer, the better.",
  T2: "About how long a qubit keeps a mixture of 0 and 1, a superposition: the longer, the better.",
};
