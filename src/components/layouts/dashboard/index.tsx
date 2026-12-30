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


import { Suspense, useState } from "react";
import { Outlet } from "react-router-dom";
import { TooltipProvider } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";
import { Sidebar } from "./components/sidebar";
import { Topbar } from "./components/topbar";

/** The bars around every page that one signs in for. */
export function Dashboard() {
  const [isExpanded, setIsExpanded] = useState(true);

  return (
    <TooltipProvider>
      <div className="quantum-grid min-h-screen bg-background">
        <Sidebar
          isExpanded={isExpanded}
          onToggle={() => setIsExpanded(!isExpanded)}
        />
        <div
          className={cn(
            "transition-[padding] duration-300",
            isExpanded ? "sm:pl-60" : "sm:pl-20",
          )}
        >
          <Topbar />
          <Suspense>
            <Outlet />
          </Suspense>
        </div>
      </div>
    </TooltipProvider>
  );
}
