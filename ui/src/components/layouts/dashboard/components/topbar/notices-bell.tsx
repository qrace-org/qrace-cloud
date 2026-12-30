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
import { Bell, CheckCheck } from "lucide-react";
import { useState } from "react";
import { IconButton } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { markAllAsRead, noticesQuery } from "@/lib/api/notices";
import { NoticeItem } from "./notice-item";

const MAX_COUNT = 99;

/** The bell, with the number of notifications that one has not read. It opens a panel with all of them. */
export function NoticesBell() {
  const queryClient = useQueryClient();
  const { data: notices = [], error } = useQuery(noticesQuery);
  const [isOpen, setIsOpen] = useState(false);
  const reading = useMutation({
    mutationFn: markAllAsRead,
    onSettled: () => queryClient.invalidateQueries(noticesQuery),
  });
  const count = notices.filter(({ is_read }) => !is_read).length;

  return (
    <Popover open={isOpen} onOpenChange={setIsOpen}>
      <div className="relative">
        <PopoverTrigger asChild>
          <IconButton
            variant="outline"
            className="rounded-full bg-card"
            Icon={Bell}
            tooltip="Notifications"
            aria-label={count ? `Notifications, ${count} unread` : "Notifications"}
          />
        </PopoverTrigger>
        {count > 0 && (
          <span
            aria-hidden
            className="pointer-events-none absolute -right-1.5 -top-1.5 min-w-5 rounded-full bg-signal px-1.5 text-center text-xs font-semibold leading-5 text-background"
          >
            {count > MAX_COUNT ? `${MAX_COUNT}+` : count}
          </span>
        )}
      </div>
      <PopoverContent
        align="end"
        aria-label="Notifications"
        className="max-h-[28rem] w-[min(24rem,calc(100vw-2rem))] overflow-y-auto p-0"
      >
        <header className="sticky top-0 flex h-12 items-center justify-between border-b bg-popover pl-4 pr-2">
          <h2 className="text-sm font-medium">Notifications</h2>
          {count > 0 && (
            <IconButton
              variant="ghost"
              className="h-8 w-8"
              Icon={CheckCheck}
              aria-label="Mark all as read"
              onClick={() => reading.mutate()}
            />
          )}
        </header>
        {(error || reading.error) && (
          <div className="p-4">
            <ErrorText error={error ?? reading.error} />
          </div>
        )}
        {notices.length === 0 && !error && (
          <p className="px-4 py-8 text-center text-sm text-muted-foreground">
            No notifications
          </p>
        )}
        <ul className="divide-y">
          {notices.map((notice) => (
            <li key={notice.id}>
              <NoticeItem notice={notice} onOpen={() => setIsOpen(false)} />
            </li>
          ))}
        </ul>
      </PopoverContent>
    </Popover>
  );
}
