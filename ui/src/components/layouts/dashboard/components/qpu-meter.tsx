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


import { Gauge } from "lucide-react";
import { Link } from "react-router-dom";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useCurrentProject } from "@/hooks/use-current-project";
import { formatSeconds } from "@/lib/time";
import { cn } from "@/lib/utils";
import { makeRequestAddress } from "@/lib/wishes";

/** Shows how much time the current project has left on the chips, and leads to where one asks for more. */
export function QpuMeter({ isExpanded }: Props) {
  const { project } = useCurrentProject();
  if (!project) return null;

  const time = formatSeconds(project.qpu_seconds);
  const address = makeRequestAddress("time", project.id);
  if (!isExpanded) {
    return (
      <Tooltip>
        <TooltipTrigger asChild>
          <Link
            to={address}
            aria-label={`Time left: ${time}. Request time`}
          >
            <Gauge className="h-4 w-4 text-sidebar-muted" />
          </Link>
        </TooltipTrigger>
        <TooltipContent side="right">Time left: {time}</TooltipContent>
      </Tooltip>
    );
  }
  return (
    <div className="grid w-[calc(100%-2rem)] gap-1 rounded-lg border border-sidebar-highlight/10 bg-sidebar-highlight/[0.04] p-3 text-xs">
      <span className="text-sidebar-subtle">Time left</span>
      <span
        className={cn(
          "font-medium",
          project.qpu_seconds > 0
            ? "text-sidebar-strong"
            : "text-sidebar-signal",
        )}
      >
        {time}
      </span>
      <Link
        to={address}
        aria-label="Request time"
        className="w-fit text-sidebar-muted underline underline-offset-2 hover:text-sidebar-highlight"
      >
        Request
      </Link>
    </div>
  );
}

interface Props {
  isExpanded: boolean;
}
