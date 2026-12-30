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


import { Info } from "lucide-react";
import { type ReactNode, useState } from "react";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";

/** An icon beside a label, with a hint on what someone could not know. It opens by mouse, keyboard and touch. */
export function InfoTooltip({ label, side, align, children }: Props) {
  const [isOpen, setIsOpen] = useState(false);

  return (
    <Tooltip open={isOpen} onOpenChange={setIsOpen}>
      <TooltipTrigger
        type="button"
        aria-label={`About ${label}`}
        className="rounded-full align-text-bottom text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        onClick={(event) => {
          // Radix would close it, but a finger has no other way to open it
          event.preventDefault();
          setIsOpen(true);
        }}
      >
        <Info className="h-4 w-4" />
      </TooltipTrigger>
      <TooltipContent side={side} align={align}>
        {children}
      </TooltipContent>
    </Tooltip>
  );
}

interface Props {
  /** What the hint is about, for those who cannot see where the icon is. */
  label: string;
  /** Where it opens, which is above if nothing is said. In a form it is to cover no field. */
  side?: "top" | "right";
  align?: "center" | "end";
  /** The hint. */
  children: ReactNode;
}
