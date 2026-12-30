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


import type { LucideIcon } from "lucide-react";
import { NavLink } from "react-router-dom";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

/** A link of the menu, which shows whether one is there. Without its text it has a tooltip. */
export function NavItem({ to, text, Icon, count, isTextShown = true }: Props) {
  const link = (
    <NavLink
      to={to}
      // NavLink's own function for a class name does not get through a tooltip
      className="relative flex h-10 items-center gap-2 rounded-lg px-3 text-sm text-sidebar-muted transition-all hover:bg-sidebar-highlight/[0.06] hover:text-sidebar-highlight aria-[current=page]:bg-sidebar-highlight/[0.1] aria-[current=page]:text-sidebar-highlight aria-[current=page]:shadow-nav-active"
    >
      <Icon className="h-4 w-4 shrink-0" />
      <span className={cn(!isTextShown && "sr-only")}>{text}</span>
      {!!count && (
        <span
          className={cn(
            "min-w-5 rounded-full bg-sidebar-signal px-1.5 text-center text-xs font-semibold leading-5 text-sidebar",
            isTextShown ? "ml-auto" : "absolute right-0 top-0",
          )}
        >
          {count}
          <span className="sr-only"> pending</span>
        </span>
      )}
    </NavLink>
  );
  if (isTextShown) return link;
  return (
    <Tooltip>
      <TooltipTrigger asChild>{link}</TooltipTrigger>
      <TooltipContent side="right">{text}</TooltipContent>
    </Tooltip>
  );
}

interface Props {
  to: string;
  text: string;
  Icon: LucideIcon;
  /** How much waits for one there. */
  count?: number;
  isTextShown?: boolean;
}
