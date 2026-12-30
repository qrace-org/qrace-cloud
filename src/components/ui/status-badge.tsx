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


import {
  Circle,
  CircleCheck,
  CircleDashed,
  CirclePause,
  CirclePlay,
  CircleSlash,
  CircleX,
  type LucideIcon,
} from "lucide-react";
import type { components } from "@/lib/api/schema";
import { cn } from "@/lib/utils";

type Schemas = components["schemas"];
/** The states of chips, of projects, of tokens, of jobs and of requests. */
export type Status =
  | "online"
  | "offline"
  | "switched off"
  | "active"
  | "inactive"
  | "valid"
  | "expired"
  | Schemas["JobStatus"]
  | Schemas["RequestStatus"];

const GOOD = "text-success";
const NOTABLE = "text-signal";
const BAD = "text-destructive";
const NEUTRAL = "text-muted-foreground";

const LOOKS: Record<Status, [Icon: LucideIcon, color: string]> = {
  online: [Circle, cn(GOOD, "fill-current")],
  offline: [CircleSlash, NOTABLE],
  "switched off": [CirclePause, NEUTRAL],
  active: [CircleCheck, GOOD],
  inactive: [CirclePause, NEUTRAL],
  valid: [CircleCheck, GOOD],
  expired: [CircleSlash, NEUTRAL],
  pending: [CircleDashed, NEUTRAL],
  executing: [CirclePlay, GOOD],
  successful: [CircleCheck, GOOD],
  failed: [CircleX, BAD],
  cancelled: [CircleSlash, NEUTRAL],
  granted: [CircleCheck, GOOD],
  declined: [CircleX, BAD],
  withdrawn: [CircleSlash, NEUTRAL],
};

/** Shows the state of something, on every page in the same way. */
export function StatusBadge({ status }: Props) {
  const [Icon, color] = LOOKS[status];

  return (
    <span className="inline-flex w-fit items-center gap-1.5 whitespace-nowrap rounded-full border bg-muted px-2.5 py-0.5 text-xs font-medium text-foreground">
      <Icon className={cn("h-3 w-3", color)} aria-hidden />
      <span className="inline-block first-letter:uppercase">{status}</span>
    </span>
  );
}

interface Props {
  status: Status;
}
