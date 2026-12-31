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
import { TriangleAlert } from "lucide-react";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { healthQuery } from "@/lib/api/health";

/** The version of a chip's runner, with a warning if it may not work with this cloud. */
export function RunnerVersion({ version }: Props) {
  const { data: cloud } = useSuspenseQuery(healthQuery);
  if (!version) return "–";
  if (getMinorVersion(version) === getMinorVersion(cloud.version)) {
    return version;
  }
  return (
    <span className="inline-flex items-center gap-1.5">
      {version}
      <Tooltip>
        <TooltipTrigger
          type="button"
          aria-label="Other version than the cloud"
          className="rounded-sm text-signal focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <TriangleAlert className="h-4 w-4" />
        </TooltipTrigger>
        <TooltipContent>
          Install {getMinorVersion(cloud.version)}, as the cloud has
        </TooltipContent>
      </Tooltip>
    </span>
  );
}

interface Props {
  /** Nothing if it never said. */
  version?: string | null;
}

/** The first two parts of a version, as "2027.1" of "2027.1.0". */
function getMinorVersion(version: string): string {
  return version.split(".").slice(0, 2).join(".");
}
