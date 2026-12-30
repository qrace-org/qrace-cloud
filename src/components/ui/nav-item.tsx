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
import { cn } from "@/lib/utils";

/** A link of the menu, which shows whether one is there. Without its text it is named by a hint. */
export function NavItem({ to, text, Icon, isTextShown = true }: Props) {
  return (
    <NavLink
      to={to}
      title={isTextShown ? undefined : text}
      className={({ isActive }) =>
        cn(
          "flex h-10 items-center gap-2 rounded-lg px-3 text-sm transition-all hover:bg-sidebar-highlight/[0.06] hover:text-sidebar-highlight",
          isActive
            ? "bg-sidebar-highlight/[0.1] text-sidebar-highlight shadow-nav-active"
            : "text-sidebar-muted",
        )
      }
    >
      <Icon className="h-4 w-4 shrink-0" />
      <span className={cn(!isTextShown && "sr-only")}>{text}</span>
    </NavLink>
  );
}

interface Props {
  to: string;
  text: string;
  Icon: LucideIcon;
  isTextShown?: boolean;
}
