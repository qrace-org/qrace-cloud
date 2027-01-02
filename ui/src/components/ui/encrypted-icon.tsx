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

import { Lock } from "lucide-react";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";

/** A lock behind the name of what only the members of its project can open. */
export function EncryptedIcon() {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          role="img"
          aria-label="Encrypted"
          className="ml-1.5 inline-block shrink-0 align-[-0.125em] text-muted-foreground"
        >
          <Lock className="h-3.5 w-3.5" />
        </span>
      </TooltipTrigger>
      <TooltipContent>Encrypted</TooltipContent>
    </Tooltip>
  );
}
