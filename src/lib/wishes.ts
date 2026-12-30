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

/** What people can ask for. */
export const WISHES: Record<WishKind, string> = {
  time: "More chip time",
  "new-project": "A new project",
  membership: "A place in a project",
  pulses: "Your own pulses",
};

/** Says what is asked for, as "2.0 h more for Chemistry". */
export function formatWish({ wish, project_name }: Request): string {
  switch (wish.kind) {
    case "time":
      return `${formatSeconds(wish.qpu_seconds)} more for ${project_name}`;
    case "new-project":
      return `New project ${project_name}`;
    case "membership":
      return `A place in ${project_name}`;
    case "pulses":
      return `Your own pulses in ${project_name}`;
  }
}

/** Makes the address of the page that asks for something, with its form open. */
export function makeRequestAddress(kind: WishKind, projectId?: string): string {
  const query = new URLSearchParams({ new: kind });
  if (projectId) query.set("project", projectId);
  return `/requests?${query}`;
}
