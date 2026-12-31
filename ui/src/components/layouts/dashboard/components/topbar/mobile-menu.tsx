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

import { PanelLeft } from "lucide-react";
import { useState } from "react";
import { IconButton } from "@/components/ui/button";
import { Logo } from "@/components/ui/logo";
import { NavItem } from "@/components/ui/nav-item";
import {
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";
import { AdminNav } from "../admin-nav";
import { useNavLinks } from "../nav-items";
import { QpuMeter } from "../qpu-meter";

/** The menu on a small screen, which has no room for the sidebar. */
export function MobileMenu() {
  const [isOpen, setIsOpen] = useState(false);
  const links = useNavLinks();

  return (
    <Sheet open={isOpen} onOpenChange={setIsOpen}>
      <SheetTrigger asChild>
        <IconButton
          variant="outline"
          className="sm:hidden"
          Icon={PanelLeft}
          aria-label="Menu"
        />
      </SheetTrigger>
      <SheetContent
        side="left"
        aria-describedby={undefined}
        className="[--ring:var(--sidebar-primary)] flex flex-col border-sidebar-highlight/10 bg-sidebar p-0 text-sidebar-foreground"
      >
        <SheetTitle className="sr-only">Menu</SheetTitle>
        <div className="flex h-[70px] shrink-0 items-center border-b border-sidebar-highlight/10 px-5 text-sidebar-highlight">
          <Logo />
        </div>
        <nav
          className="grid gap-1 overflow-y-auto px-4 py-6"
          onClick={() => setIsOpen(false)}
        >
          {links.map((link) => (
            <NavItem key={link.to} {...link} />
          ))}
          <AdminNav />
        </nav>
        <div
          className="mt-auto grid justify-items-center py-5"
          onClick={() => setIsOpen(false)}
        >
          <QpuMeter isExpanded />
        </div>
      </SheetContent>
    </Sheet>
  );
}
