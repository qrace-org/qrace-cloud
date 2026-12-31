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

import { z } from "@/lib/zod";

/** What the form of a circuit must have before it is sent. */
export const RUN_SCHEMA = z.object({
  chip: z.string().min(1, "Required"),
  name: z.string().trim().min(1, "Required"),
  qasm: z.string().trim().min(1, "Required"),
  shots: z
    .number("Required")
    .int("Must be a whole number")
    .min(1, "Must be at least 1"),
});
