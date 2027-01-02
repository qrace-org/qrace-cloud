// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import { Layers2 } from "lucide-react";

/** Says that a chip is simulated after a real one, so that nobody takes what it measures for that one's. */
export function TwinBadge() {
  return (
    <span className="inline-flex w-fit items-center gap-1.5 whitespace-nowrap rounded-full border bg-muted px-2.5 py-0.5 font-sans text-xs font-medium tracking-normal text-foreground">
      <Layers2 className="h-3 w-3 text-signal" aria-hidden />
      Digital twin
    </span>
  );
}
