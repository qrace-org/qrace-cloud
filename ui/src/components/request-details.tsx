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


import { ChipName } from "@/components/chip-name";
import { DetailItem } from "@/components/ui/detail-item";
import { RelativeTime } from "@/components/ui/relative-time";
import { SheetTitle } from "@/components/ui/sheet";
import { StatusBadge } from "@/components/ui/status-badge";
import { getRequestStatus, type Request } from "@/lib/api/requests";
import { EXPLANATIONS } from "@/lib/explanations";
import { formatDateTime } from "@/lib/time";
import { formatAmount, getChip, REQUEST_TITLES } from "@/lib/wishes";

/** Shows in a panel at the side what is asked for and why, and what was answered, as each of its parties sees it. */
export function RequestDetails({ request, isUserShown }: Props) {
  const { wish, email, reason, answer, created_at, decided_at, decided_by } =
    request;
  const amount = formatAmount(request);
  const chip = getChip(request);

  return (
    <>
      <SheetTitle className="pr-6">{REQUEST_TITLES[wish.kind]}</SheetTitle>
      <dl className="grid gap-3 text-sm">
        <DetailItem label="Status">
          <StatusBadge status={getRequestStatus(request)} />
        </DetailItem>
        {chip && (
          <DetailItem label="Chip">
            <span className="[overflow-wrap:anywhere]">
              <ChipName name={chip} twinOf={request.twin_of ?? null} />
            </span>
          </DetailItem>
        )}
        {request.project_name && (
          <DetailItem label={wish.kind === "new-project" ? "Name" : "Project"}>
            <span className="[overflow-wrap:anywhere]">
              {request.project_name}
            </span>
          </DetailItem>
        )}
        {wish.kind === "new-project" && wish.is_encrypted && (
          <DetailItem label="Encryption" info={EXPLANATIONS.encryption}>
            Enabled
          </DetailItem>
        )}
        {wish.kind === "booking" && (
          <>
            <DetailItem label="Start">
              {formatDateTime(wish.starts_at)}
            </DetailItem>
            <DetailItem label="End">{formatDateTime(wish.ends_at)}</DetailItem>
          </>
        )}
        {amount && <DetailItem label="Amount">{amount}</DetailItem>}
        {isUserShown && (
          <DetailItem label="User">
            <span className="[overflow-wrap:anywhere]">{email}</span>
          </DetailItem>
        )}
        <DetailItem label="Created">
          <RelativeTime time={created_at} />
        </DetailItem>
        {decided_at && (
          <DetailItem label="Resolved">
            <RelativeTime time={decided_at} />
          </DetailItem>
        )}
        {decided_by && (
          <DetailItem label="Resolved by">
            <span className="[overflow-wrap:anywhere]">{decided_by}</span>
          </DetailItem>
        )}
      </dl>
      {wish.kind === "new-project" && wish.description && (
        <Paragraph title="Description" text={wish.description} />
      )}
      <Paragraph title="Reason" text={reason} />
      {answer && <Paragraph title="Comment" text={answer} />}
    </>
  );
}

interface Props {
  request: Request;
  isUserShown?: boolean;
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
