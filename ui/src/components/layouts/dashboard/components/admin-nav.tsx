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

import { useSuspenseQuery } from "@tanstack/react-query";
import { NavItem } from "@/components/ui/nav-item";
import { meQuery } from "@/lib/api/auth";
import { cn } from "@/lib/utils";
import { ADMIN_LINKS } from "./nav-items";

/** The part of a menu that only administrators see. */
export function AdminNav({ isTextShown = true }: Props) {
  const { data: me } = useSuspenseQuery(meQuery);
  if (!me.is_admin) return null;

  return (
    <section className="mt-4 grid gap-1 border-t border-sidebar-highlight/10 pt-4">
      <h2
        className={cn(
          "px-3 pb-1 text-xs text-sidebar-subtle",
          !isTextShown && "sr-only",
        )}
      >
        Administration
      </h2>
      {ADMIN_LINKS.map((link) => (
        <NavItem key={link.to} {...link} isTextShown={isTextShown} />
      ))}
    </section>
  );
}

interface Props {
  isTextShown?: boolean;
}
