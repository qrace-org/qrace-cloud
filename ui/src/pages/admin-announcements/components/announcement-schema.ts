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

import { DateTime } from "luxon";
import type { NewAnnouncement, Severity } from "@/lib/api/notices";
import { z } from "@/lib/zod";

const REQUIRED_TEXT = z.string().trim().min(1, "Required");

/** What the form for an announcement asks for. */
export const ANNOUNCEMENT_SCHEMA = z
  .object({
    title: REQUIRED_TEXT,
    message: REQUIRED_TEXT,
    severity: z.custom<Severity>(),
    audience: z.enum(["everyone", "selected"]),
    /** Only for selected users. */
    emails: z.array(z.object({ email: z.string().trim() })),
    start: z.string().min(1, "Required"),
    end: z.string(),
  })
  .superRefine(({ audience, emails, start, end }, context) => {
    if (end && end <= start) {
      const message = "Must be after the start";
      context.addIssue({ code: "custom", path: ["end"], message });
    }
    if (audience === "everyone") return;
    for (const [index, { email }] of emails.entries()) {
      const path = ["emails", index, "email"];
      if (!email)
        context.addIssue({ code: "custom", path, message: "Required" });
    }
  });

export type AnnouncementInput = z.input<typeof ANNOUNCEMENT_SCHEMA>;
export type AnnouncementValues = z.output<typeof ANNOUNCEMENT_SCHEMA>;

export function makeAnnouncement(values: AnnouncementValues): NewAnnouncement {
  const { title, message, severity, audience, emails, start, end } = values;
  return {
    title,
    body: message,
    severity,
    emails: audience === "selected" ? emails.map(({ email }) => email) : [],
    starts_at: DateTime.fromISO(start).toISO(),
    ends_at: end ? DateTime.fromISO(end).toISO() : null,
  };
}
