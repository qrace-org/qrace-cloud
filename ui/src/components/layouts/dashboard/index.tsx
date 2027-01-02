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


import { useQueryClient } from "@tanstack/react-query";
import { Suspense, useEffect } from "react";
import { Outlet } from "react-router-dom";
import { watchChanges } from "@/lib/api/events";
import { useAppStore } from "@/lib/app-state";
import { cn } from "@/lib/utils";
import { Footer } from "../footer";
import { Announcement } from "./components/announcement";
import { Sidebar } from "./components/sidebar";
import { Topbar } from "./components/topbar";

/** The bars around every page that one signs in for. While they are there, the pages hear of what changes. */
export function Dashboard() {
  const queryClient = useQueryClient();
  const { isMenuExpanded: isExpanded, toggleIsMenuExpanded } = useAppStore();

  useEffect(() => watchChanges(queryClient), [queryClient]);

  return (
    <div className="quantum-grid min-h-screen bg-background">
      <Sidebar
        isExpanded={isExpanded}
        onToggle={toggleIsMenuExpanded}
      />
      <div
        className={cn(
          "flex min-h-screen flex-col transition-[padding] duration-300",
          isExpanded ? "sm:pl-60" : "sm:pl-20",
        )}
      >
        <Topbar />
        <Announcement />
        <Suspense>
          <Outlet />
        </Suspense>
        <div className="mt-auto">
          <Footer />
        </div>
      </div>
    </div>
  );
}
