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


import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Link } from "react-router-dom";
import { RelativeTime } from "@/components/ui/relative-time";
import { markAsRead, type Notice, noticesQuery } from "@/lib/api/notices";
import { NOTICE_KINDS } from "@/lib/notice-kinds";
import { cn } from "@/lib/utils";

const COLOURS = {
  info: "text-muted-foreground",
  warning: "text-signal",
  critical: "text-destructive",
};

/** A notification in the panel of the bell. A click marks it as read, and leads to the page that it is about. */
export function NoticeItem({ notice, onOpen }: Props) {
  const queryClient = useQueryClient();
  const { mutate } = useMutation({
    mutationFn: () => markAsRead(notice.id),
    onSettled: () => queryClient.invalidateQueries(noticesQuery),
  });
  // a newer cloud may have more kinds
  const { Icon, page } =
    NOTICE_KINDS[notice.kind] ?? NOTICE_KINDS.announcement;
  const className =
    "flex w-full gap-3 px-4 py-3 text-left text-sm hover:bg-accent focus-visible:bg-accent focus-visible:outline-none";
  const content = (
    <>
      <Icon
        className={cn("mt-0.5 h-4 w-4 shrink-0", COLOURS[notice.severity])}
        aria-hidden
      />
      <span className="grid min-w-0 grow gap-1">
        <span className="flex items-start justify-between gap-3">
          <span
            className={cn(
              "[overflow-wrap:anywhere]",
              !notice.is_read && "font-medium",
            )}
          >
            {notice.title}
          </span>
          <span className="flex shrink-0 items-center gap-2 text-xs leading-5 text-muted-foreground">
            <RelativeTime time={notice.starts_at} />
            {!notice.is_read && (
              <span className="h-2 w-2 rounded-full bg-signal">
                <span className="sr-only">Unread</span>
              </span>
            )}
          </span>
        </span>
        <span
          className={cn(
            "text-muted-foreground [overflow-wrap:anywhere]",
            // where a click leads there is all of it
            page ? "line-clamp-3" : "whitespace-pre-line",
          )}
        >
          {notice.body}
        </span>
      </span>
    </>
  );

  function handleClick() {
    if (!notice.is_read) mutate();
    if (page) onOpen();
  }

  return page ? (
    <Link to={page} className={className} onClick={handleClick}>
      {content}
    </Link>
  ) : (
    <button type="button" className={className} onClick={handleClick}>
      {content}
    </button>
  );
}

interface Props {
  notice: Notice;
  /** Called when it leads to a page. */
  onOpen: () => void;
}
