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

/** What people ask for with the form of the requests. */
export type FormWishKind = Exclude<WishKind, "booking">;

/** What people can ask for with the form, as a type in a list. */
export const FORM_WISHES: Record<FormWishKind, string> = {
  time: "Time",
  storage: "Storage",
  "new-project": "New project",
  membership: "Project access",
  pulses: "Pulse access",
  calibration: "Calibration access",
};

/** All that a request can be for, as a type in a list. The cloud asks itself for the approval of a booking. */
export const WISHES: Record<WishKind, string> = {
  ...FORM_WISHES,
  booking: "Booking",
};

/** What a request for it is called, where it stands alone. */
export const REQUEST_TITLES: Record<WishKind, string> = {
  time: "Time request",
  storage: "Storage request",
  "new-project": "Project creation request",
  membership: "Project access request",
  pulses: "Pulse access request",
  calibration: "Calibration access request",
  booking: "Booking request",
};

/** Writes how much chip time or storage is asked for, as "2 h", or nothing if it is about something else. */
export function formatAmount({ wish }: Request): string | undefined {
  if (wish.kind === "storage") return formatBytes(wish.bytes);
  return "qpu_seconds" in wish ? formatSeconds(wish.qpu_seconds) : undefined;
}

/** The chip that a request is about, or nothing if it is about a project alone. */
export function getChip({ wish }: Request): string | undefined {
  return "device" in wish ? wish.device : undefined;
}

/** Makes the address of the page that asks for something, with its form open. */
export function makeRequestAddress(
  kind: FormWishKind,
  projectId?: string,
): string {
  const query = new URLSearchParams({ new: kind });
  if (projectId) query.set("project", projectId);
  return `/requests?${query}`;
}
