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

import type { Request, WishKind } from "@/lib/api/requests";
import { formatSeconds } from "@/lib/time";
import { formatBytes } from "@/lib/units";

/** What people can ask for, as a type in a list. */
export const WISHES: Record<WishKind, string> = {
  time: "Time",
  storage: "Storage",
  "new-project": "New project",
  membership: "Project access",
  pulses: "Pulse access",
};

/** What a request for it is called, where it stands alone. */
export const REQUEST_TITLES: Record<WishKind, string> = {
  time: "Time request",
  storage: "Storage request",
  "new-project": "Project creation request",
  membership: "Project access request",
  pulses: "Pulse access request",
};

/** Writes how much chip time or storage is asked for, as "2 h", or nothing if it is about something else. */
export function formatAmount({ wish }: Request): string | undefined {
  if (wish.kind === "storage") return formatBytes(wish.bytes);
  return "qpu_seconds" in wish ? formatSeconds(wish.qpu_seconds) : undefined;
}

/** Makes the address of the page that asks for something, with its form open. */
export function makeRequestAddress(kind: WishKind, projectId?: string): string {
  const query = new URLSearchParams({ new: kind });
  if (projectId) query.set("project", projectId);
  return `/requests?${query}`;
}
