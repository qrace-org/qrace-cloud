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
  CircleAlert,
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
/** The states of all that has one, as chips, projects and jobs. */
export type Status =
  | "online"
  | "offline"
  | "disabled"
  | "active"
  | "expired"
  | "scheduled"
  | "approved"
  | "rejected"
  | "registered"
  | "skipped"
  | "partly failed"
  | Schemas["JobStatus"];

const GOOD = "text-success";
const NOTABLE = "text-signal";
const BAD = "text-destructive";
const NEUTRAL = "text-muted-foreground";

const LOOKS: Record<Status, [Icon: LucideIcon, color: string]> = {
  online: [Circle, cn(GOOD, "fill-current")],
  offline: [CircleSlash, NOTABLE],
  disabled: [CirclePause, NEUTRAL],
  active: [CircleCheck, GOOD],
  expired: [CircleSlash, NEUTRAL],
  scheduled: [CircleDashed, NEUTRAL],
  pending: [CircleDashed, NEUTRAL],
  executing: [CirclePlay, GOOD],
  successful: [CircleCheck, GOOD],
  failed: [CircleX, BAD],
  "partly failed": [CircleAlert, NOTABLE],
  cancelled: [CircleSlash, NEUTRAL],
  approved: [CircleCheck, GOOD],
  rejected: [CircleX, BAD],
  registered: [CircleCheck, GOOD],
  skipped: [CircleSlash, NEUTRAL],
};

/** The icon of a state, for where a badge has no room. */
export function StatusIcon({ status, className }: IconProps) {
  const [Icon, color] = LOOKS[status];
  return <Icon className={cn(className, color)} aria-hidden />;
}

interface IconProps {
  status: Status;
  className: string;
}

/** Shows the state of something, on every page in the same way. */
export function StatusBadge({ status }: Props) {
  return (
    <span className="inline-flex w-fit items-center gap-1.5 whitespace-nowrap rounded-full border bg-muted px-2.5 py-0.5 text-xs font-medium text-foreground">
      <StatusIcon status={status} className="h-3 w-3" />
      <span className="inline-block first-letter:uppercase">{status}</span>
    </span>
  );
}

interface Props {
  status: Status;
}
