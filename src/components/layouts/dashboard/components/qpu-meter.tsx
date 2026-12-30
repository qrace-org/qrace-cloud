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
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useCurrentProject } from "@/hooks/use-current-project";
import { cn } from "@/lib/utils";

/** Shows how much time the current project has left on the devices. */
export function QpuMeter({ isExpanded }: Props) {
  const { project } = useCurrentProject();
  if (!project) return null;

  const time = formatSeconds(project.qpu_seconds);
  if (!isExpanded) {
    return (
      <Tooltip>
        <TooltipTrigger aria-label={`Chip time left: ${time}`}>
          <Gauge className="h-4 w-4 text-sidebar-muted" />
        </TooltipTrigger>
        <TooltipContent side="right">Chip time left: {time}</TooltipContent>
      </Tooltip>
    );
  }
  return (
    <div className="grid w-[calc(100%-2rem)] gap-1 rounded-lg border border-sidebar-highlight/10 bg-sidebar-highlight/[0.04] p-3 text-xs">
      <span className="text-sidebar-subtle">Chip time left</span>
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
    </div>
  );
}

interface Props {
  isExpanded: boolean;
}

/** Writes a time in the largest unit of which there is at least one. */
function formatSeconds(seconds: number): string {
  if (seconds <= 0) return "None";
  if (seconds >= 3600) return `${(seconds / 3600).toFixed(1)} h`;
  if (seconds >= 60) return `${(seconds / 60).toFixed(1)} min`;
  return `${seconds.toFixed(1)} s`;
}
