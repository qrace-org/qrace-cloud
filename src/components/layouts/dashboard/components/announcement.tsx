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


import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Megaphone, X } from "lucide-react";
import { IconButton } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { markAsRead, noticesQuery } from "@/lib/api/notices";
import { cn } from "@/lib/utils";

const SEVERITIES = ["critical", "warning", "info"];
const COLOURS = {
  info: "border-primary/25 bg-accent",
  warning: "border-signal/30 bg-signal/10",
  critical: "border-destructive/30 bg-destructive/10",
};

/** What the administrators announce to everyone, in a line above the page: the gravest that one has not closed. */
export function Announcement() {
  const queryClient = useQueryClient();
  const { data: notices = [] } = useQuery(noticesQuery);
  const closing = useMutation({
    mutationFn: markAsRead,
    onSettled: () => queryClient.invalidateQueries(noticesQuery),
  });
  const [notice] = notices
    .filter(
      ({ kind, is_for_everyone, is_read }) =>
        kind === "announcement" && is_for_everyone && !is_read,
    )
    .sort(
      (a, b) =>
        SEVERITIES.indexOf(a.severity) - SEVERITIES.indexOf(b.severity),
    );

  return (
    <section
      aria-label={notice && "Announcement"}
      className={cn(
        notice && "flex items-start gap-3 border-b px-4 py-2 text-sm sm:px-7",
        notice && COLOURS[notice.severity],
      )}
    >
      {notice && (
        <Megaphone className="mt-1.5 h-4 w-4 shrink-0" aria-hidden />
      )}
      <div className="min-w-0 grow">
        {/* always there, as screen readers only tell what changes in what they know */}
        <div role="status">
          {notice && (
            <p
              // for the arrow keys, if it is longer than its place
              tabIndex={0}
              className="max-h-24 overflow-y-auto whitespace-pre-line rounded-sm py-1 [overflow-wrap:anywhere] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              <strong className="mr-2 font-medium">{notice.title}</strong>
              {notice.body}
            </p>
          )}
        </div>
        <ErrorText error={closing.error} />
      </div>
      {notice && (
        <IconButton
          variant="ghost"
          className="h-7 w-7 shrink-0"
          Icon={X}
          tooltip="Close"
          aria-label="Close announcement"
          onClick={() => closing.mutate(notice.id)}
        />
      )}
    </section>
  );
}
