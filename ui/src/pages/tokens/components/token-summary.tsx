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
import { ProjectName } from "@/components/project-name";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DetailItem } from "@/components/ui/detail-item";
import { RecordTitle } from "@/components/ui/record-title";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { deleteToken, getTokenStatus, tokensQuery } from "@/lib/api/tokens";
import { formatDay } from "@/lib/time";
import type { TokenRow } from "./columns";

/** Shows a token in the panel at the side, where it can be deleted. */
export function TokenSummary({ token }: Props) {
  const queryClient = useQueryClient();

  async function handleDelete() {
    await deleteToken(token.id);
    await queryClient.invalidateQueries(tokensQuery);
  }

  return (
    <div className="grid gap-6">
      <RecordTitle kind="Token" name={token.title} />
      <dl className="grid gap-3 text-sm">
        <DetailItem label="Status">
          <StatusBadge status={getTokenStatus(token)} />
        </DetailItem>
        <DetailItem label="Project">
          {token.project ? <ProjectName project={token.project} /> : "None"}
        </DetailItem>
        <DetailItem label="Created">
          <RelativeTime time={token.created_at} />
        </DetailItem>
        <DetailItem label="Expiry">{formatDay(token.expires_at)}</DetailItem>
      </dl>
      <ConfirmDialog
        trigger={
          <Button variant="destructive-outline" className="w-fit">
            <Trash2 className="mr-2 h-4 w-4" />
            Delete
          </Button>
        }
        title={`Delete token “${token.title}”?`}
        description="Programs that use it lose access."
        confirmText="Delete"
        isDestructive
        onConfirm={handleDelete}
      />
    </div>
  );
}

interface Props {
  token: TokenRow;
}
