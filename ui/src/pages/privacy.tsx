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


import { useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "react-router-dom";
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { DarkToggleBtn } from "@/components/ui/dark-toggle-btn";
import { DetailItem } from "@/components/ui/detail-item";
import { Logo } from "@/components/ui/logo";
import { PageHeader } from "@/components/ui/page-header";
import { privacyQuery } from "@/lib/api/privacy";

const LINK = "text-primary underline-offset-4 hover:underline";

/** Shows what the cloud's operator says of its privacy, and how long the cloud keeps things. Nobody has to sign in for it. */
export function PrivacyPage() {
  const { data } = useSuspenseQuery(privacyQuery);
  const { controller, contact, policy_url, retention } = data;

  return (
    <div className="min-h-screen bg-background">
      <header className="flex h-[70px] items-center justify-between border-b px-4 sm:px-7">
        <Link to="/">
          <Logo />
        </Link>
        <DarkToggleBtn />
      </header>
      <main className="mx-auto grid max-w-3xl grid-cols-1 gap-6 p-4 sm:p-7">
        <PageHeader title="Privacy" />
        {(controller || contact || policy_url) && (
          <Card>
            <CardHeader>
              <CardTitle>Operator</CardTitle>
            </CardHeader>
            <CardContent>
              <dl className="grid gap-3 text-sm [overflow-wrap:anywhere]">
                {controller && (
                  <DetailItem label="Name">{controller}</DetailItem>
                )}
                {contact && (
                  <DetailItem label="Contact">
                    <Contact text={contact} />
                  </DetailItem>
                )}
                {policy_url && (
                  <DetailItem label="Policy">
                    <a href={policy_url} className={LINK}>
                      {policy_url}
                    </a>
                  </DetailItem>
                )}
              </dl>
            </CardContent>
          </Card>
        )}
        <Card>
          <CardHeader>
            <CardTitle>Retention</CardTitle>
          </CardHeader>
          <CardContent>
            <dl className="grid gap-3 text-sm">
              <DetailItem label="Jobs" info="After they have ended">
                {formatDays(retention.job_days)}
              </DetailItem>
              <DetailItem label="Requests" info="After they are resolved">
                {formatDays(retention.request_days)}
              </DetailItem>
              <DetailItem label="Notifications">
                {formatDays(retention.notice_days)}
              </DetailItem>
              <DetailItem label="Audit log" info="Who changed what">
                {formatDays(retention.audit_days)}
              </DetailItem>
              <DetailItem
                label="Unused accounts"
                info={
                  retention.unused_account_days
                    ? `With a warning ${formatDays(retention.warning_days)} before`
                    : undefined
                }
              >
                {formatDays(retention.unused_account_days)}
              </DetailItem>
            </dl>
          </CardContent>
        </Card>
      </main>
    </div>
  );
}

/** Whom to ask, as the operator wrote it, with a link if it is an email. */
function Contact({ text }: { text: string }) {
  if (!/^\S+@\S+$/.test(text)) return text;
  return (
    <a href={`mailto:${text}`} className={LINK}>
      {text}
    </a>
  );
}

/** Writes how long something is kept, which is until somebody deletes it if there is no number. */
function formatDays(days?: number | null): string {
  if (days === undefined || days === null) return "Until deleted";
  return days === 1 ? "1 day" : `${days} days`;
}
