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

import { useQueryClient } from "@tanstack/react-query";
import { Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DetailItem } from "@/components/ui/detail-item";
import { RecordTitle } from "@/components/ui/record-title";
import { StatusBadge } from "@/components/ui/status-badge";
import {
  deleteAnnouncement,
  getAnnouncementStatus,
  noticesQuery,
} from "@/lib/api/notices";
import { formatDateTime } from "@/lib/time";
import type { AnnouncementRow } from "./columns";
import { SeverityLabel } from "./severity-label";

/** Shows an announcement in the panel at the side, where it can be deleted. */
export function AnnouncementSummary({ announcement }: Props) {
  const queryClient = useQueryClient();
  const { id, title, body, severity, audience, starts_at, ends_at } =
    announcement;

  async function handleDelete() {
    await deleteAnnouncement(id);
    await queryClient.invalidateQueries(noticesQuery);
  }

  return (
    <div className="grid gap-6">
      <header className="grid gap-2">
        <RecordTitle kind="Announcement" name={title} />
        <p className="whitespace-pre-wrap text-sm text-muted-foreground [overflow-wrap:anywhere]">
          {body}
        </p>
      </header>
      <dl className="grid gap-3 text-sm">
        <DetailItem label="Status">
          <StatusBadge status={getAnnouncementStatus(announcement)} />
        </DetailItem>
        <DetailItem label="Severity">
          <SeverityLabel severity={severity} />
        </DetailItem>
        <DetailItem label="Audience">{audience}</DetailItem>
        <DetailItem label="Start">{formatDateTime(starts_at)}</DetailItem>
        <DetailItem label="End">
          {ends_at ? formatDateTime(ends_at) : "–"}
        </DetailItem>
      </dl>
      <ConfirmDialog
        trigger={
          <Button variant="destructive-outline" className="w-fit">
            <Trash2 className="mr-2 h-4 w-4" />
            Delete
          </Button>
        }
        title={`Delete announcement “${title}”?`}
        description="Nobody sees it any longer, but mail that was sent stays."
        confirmText="Delete"
        isDestructive
        onConfirm={handleDelete}
      />
    </div>
  );
}

interface Props {
  announcement: AnnouncementRow;
}
