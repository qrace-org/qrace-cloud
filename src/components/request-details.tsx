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


import { DetailItem } from "@/components/ui/detail-item";
import { RelativeTime } from "@/components/ui/relative-time";
import { SheetTitle } from "@/components/ui/sheet";
import { StatusBadge } from "@/components/ui/status-badge";
import type { Request } from "@/lib/api/requests";
import { formatSeconds } from "@/lib/time";
import { formatWish } from "@/lib/wishes";

/** Shows in a panel at the side what is asked for and why, and what was answered, as each of its parties sees it. */
export function RequestDetails({ request, isAskerShown }: Props) {
  const { wish, status, email, reason, answer, created_at, decided_at } =
    request;

  return (
    <>
      <SheetTitle className="pr-6 [overflow-wrap:anywhere]">
        {formatWish(request)}
      </SheetTitle>
      <dl className="grid gap-3 text-sm">
        <DetailItem label="State">
          <StatusBadge status={status} />
        </DetailItem>
        {isAskerShown && (
          <DetailItem label="From">
            <span className="[overflow-wrap:anywhere]">{email}</span>
          </DetailItem>
        )}
        <DetailItem label="Asked">
          <RelativeTime time={created_at} />
        </DetailItem>
        {decided_at && (
          <DetailItem label={status === "withdrawn" ? "Taken back" : "Decided"}>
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
      <Paragraph title="Why" text={reason} />
      {answer && <Paragraph title="The answer" text={answer} />}
    </>
  );
}

interface Props {
  request: Request;
  isAskerShown?: boolean;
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
