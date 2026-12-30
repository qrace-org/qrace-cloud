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
import { Button } from "@/components/ui/button";
import { DetailItem } from "@/components/ui/detail-item";
import { ErrorText } from "@/components/ui/error-text";
import { RelativeTime } from "@/components/ui/relative-time";
import { SheetTitle } from "@/components/ui/sheet";
import { StatusBadge } from "@/components/ui/status-badge";
import {
  type Request,
  requestsQuery,
  withdrawRequest,
} from "@/lib/api/requests";
import { formatSeconds } from "@/lib/time";
import { formatWish } from "@/lib/wishes";

/** Shows a request in the panel at the side: why one asked, and what was answered. */
export function RequestSummary({ request }: Props) {
  const { wish, status, reason, answer, created_at, decided_at } = request;
  const queryClient = useQueryClient();
  const withdrawal = useMutation({
    mutationFn: () => withdrawRequest(request.id),
    // it may have been decided meanwhile, so also if that fails
    onSettled: () => queryClient.invalidateQueries(requestsQuery),
  });

  return (
    <div className="grid gap-6">
      <SheetTitle className="pr-6 [overflow-wrap:anywhere]">
        {formatWish(request)}
      </SheetTitle>
      <dl className="grid gap-3 text-sm">
        <DetailItem label="State">
          <StatusBadge status={status} />
        </DetailItem>
        <DetailItem label="Asked">
          <RelativeTime time={created_at} />
        </DetailItem>
        {decided_at && (
          <DetailItem label="Decided">
            <RelativeTime time={decided_at} />
          </DetailItem>
        )}
        {wish.kind === "new-project" && (
          <DetailItem label="Chip time">
            {formatSeconds(wish.qpu_seconds)}
          </DetailItem>
        )}
      </dl>
      {wish.kind === "new-project" && wish.description && (
        <Paragraph title="What it is about" text={wish.description} />
      )}
      <Paragraph title="Why you asked" text={reason} />
      {answer && <Paragraph title="The answer" text={answer} />}
      <ErrorText error={withdrawal.error} />
      {status === "pending" && (
        <Button
          variant="outline"
          disabled={withdrawal.isPending}
          onClick={() => withdrawal.mutate()}
        >
          Take back
        </Button>
      )}
    </div>
  );
}

interface Props {
  request: Request;
}

function Paragraph({ title, text }: { title: string; text: string }) {
  return (
    <section className="grid gap-1 text-sm">
      <h3 className="font-medium">{title}</h3>
      <p className="whitespace-pre-wrap text-muted-foreground [overflow-wrap:anywhere]">
        {text}
      </p>
    </section>
  );
}
