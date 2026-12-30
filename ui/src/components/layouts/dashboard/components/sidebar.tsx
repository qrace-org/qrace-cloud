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
import { PanelLeftClose, PanelLeftOpen } from "lucide-react";
import { Link } from "react-router-dom";
import { IconButton } from "@/components/ui/button";
import { Logo } from "@/components/ui/logo";
import { NavItem } from "@/components/ui/nav-item";
import { healthQuery } from "@/lib/api/health";
import { cn } from "@/lib/utils";
import { AdminNav } from "./admin-nav";
import { useNavLinks } from "./nav-items";
import { QpuMeter } from "./qpu-meter";

/** The menu at the side, with the version of the cloud and the time one has left. It can be made narrow. */
export function Sidebar({ isExpanded, onToggle }: Props) {
  const { data: health } = useSuspenseQuery(healthQuery);
  const links = useNavLinks();

  return (
    <aside
      className={cn(
        "[--ring:var(--sidebar-primary)] fixed inset-y-0 left-0 z-40 hidden flex-col border-r border-sidebar-highlight/10 bg-sidebar text-sidebar-foreground shadow-sidebar transition-[width] duration-300 sm:flex",
        isExpanded ? "w-60" : "w-20",
      )}
    >
      <Link
        to="/"
        className="flex h-[70px] shrink-0 items-center border-b border-sidebar-highlight/10 px-5 text-sidebar-highlight"
      >
        <Logo isNameShown={isExpanded} />
      </Link>
      <nav className="flex flex-col gap-1 overflow-y-auto px-4 py-6">
        {links.map((link) => (
          <NavItem key={link.to} {...link} isTextShown={isExpanded} />
        ))}
        <AdminNav isTextShown={isExpanded} />
      </nav>

      <div className="mt-auto grid justify-items-center gap-4 py-5">
        {isExpanded && (
          <p className="w-full px-7 text-xs text-sidebar-subtle">
            Version {health.version}
          </p>
        )}
        <QpuMeter isExpanded={isExpanded} />
        <IconButton
          variant="ghost"
          className="text-sidebar-muted hover:bg-sidebar-highlight/10 hover:text-sidebar-highlight"
          Icon={isExpanded ? PanelLeftClose : PanelLeftOpen}
          tooltip={isExpanded ? "Collapse" : "Expand"}
          aria-label={isExpanded ? "Collapse menu" : "Expand menu"}
          onClick={onToggle}
        />
      </div>
    </aside>
  );
}

interface Props {
  isExpanded: boolean;
  onToggle: () => void;
}
