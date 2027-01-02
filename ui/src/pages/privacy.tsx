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
import type { PropsWithChildren, ReactNode } from "react";
import { Link } from "react-router-dom";
import { DarkToggleBtn } from "@/components/ui/dark-toggle-btn";
import { Logo } from "@/components/ui/logo";
import { PageHeader } from "@/components/ui/page-header";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { type PrivacyInfo, privacyQuery } from "@/lib/api/privacy";

const LINK = "text-link underline-offset-4 hover:underline";

/**
 * Shows the privacy policy, or where the operator has one of their own. Nobody has to sign in for it.
 *
 * It is a document, and the one page with sentences. It says what the cloud and the chips' runners do, and leaves out what
 * only the operator can say and has not set.
 */
export function PrivacyPage() {
  const { data } = useSuspenseQuery(privacyQuery);

  return (
    <div className="min-h-screen bg-background">
      <header className="flex h-[70px] items-center justify-between border-b px-4 sm:px-7">
        <Link to="/">
          <Logo />
        </Link>
        <DarkToggleBtn />
      </header>
      <main className="mx-auto grid max-w-3xl grid-cols-1 gap-8 p-4 text-sm leading-6 [overflow-wrap:anywhere] sm:p-7">
        <PageHeader title="Privacy policy" />
        {data.policy_url ? (
          <p>
            You can read it at{" "}
            <a href={data.policy_url} className={LINK}>
              {data.policy_url}
            </a>
            .
          </p>
        ) : (
          <Policy info={data} />
        )}
      </main>
    </div>
  );
}

/** The policy itself, below its title. */
function Policy({ info }: { info: PrivacyInfo }) {
  const { controller, contact, recipients, transfers, authority } = info;
  return (
    <>
      <p>
        This policy says how your personal data is handled when you use this
        service.
      </p>
      {(controller || contact) && (
        <Section title="Controller">
          {controller && (
            <p>{controller} is responsible for your personal data.</p>
          )}
          {contact && (
            <p>
              Questions and requests: <Contact text={contact} />
            </p>
          )}
        </Section>
      )}
      <Collected />
      <Purposes basis={info.legal_basis} />
      <Retention info={info} />
      <Section title="Recipients">
        <p>
          Administrators see your email, projects and bookings. Of a job they
          see who ran it, for which project and on which chip, when, for how
          long, how it ended, and how many circuits and shots it had, but not
          its circuits, results or errors. Members of your projects see your
          email, and so does whoever may decide on your requests, or on those
          that you decide on. Members also see the files of the project, and
          where you write in them. A git repository that a member downloads
          names you by the part of your email before the @.
        </p>
        <p>
          Whoever runs the server of this service can read everything that is
          kept on it, but not the files and jobs of encrypted projects. To read
          those too, they would have to change its program or read its memory
          while a member uses them.
        </p>
        <p>
          The computers that run the chips receive your jobs and bookings with
          your user ID, but not your email. Whoever runs such a computer can
          read the jobs that run there. For those of encrypted projects, they
          would have to change its program or read its memory. Administrators
          can tell you which computers those are.
        </p>
        {recipients && <p>{recipients}</p>}
      </Section>
      {transfers && (
        <Section title="Transfers outside the EU and the EEA">
          <p>{transfers}</p>
        </Section>
      )}
      <Section title="Cookies">
        <p>
          We use only cookies that the service needs: one while you sign in, and
          one that keeps you signed in. Your browser also stores your theme, how
          you left the page Run with the IDs of the files that were open, and
          your user ID with the project that you chose. There is no tracking.
        </p>
      </Section>
      <Section title="Your rights">
        <p>
          You have the right to see, correct, export and delete your data, to
          restrict its use, and to object to it. You can export your data and
          delete your account in Settings. The export names the chips that were
          offline, as your bookings on them are missing in it. It has no files
          of projects that you have left.
        </p>
        {contact && (
          <p>
            For anything else, contact <Contact text={contact} />.
          </p>
        )}
        {authority && <p>You can also complain to {authority}.</p>}
      </Section>
    </>
  );
}

/** What the cloud holds about somebody. */
function Collected() {
  return (
    <Section title="Data we collect">
      <ul className="grid list-disc gap-1 pl-5">
        <li>
          <b>Account:</b> your email and your account at the provider that you
          sign in with, both of which the provider gives us, your user ID, when
          your account was made, and when you were last active. An email that
          changes at the provider changes here when you next sign in, unless
          another user has it.
        </li>
        <li>
          <b>Use:</b> your projects, tokens and bookings, and your requests with
          the reasons that you give.
        </li>
        <li>
          <b>Jobs:</b> your circuits, their results, and when and on which chip
          they ran.
        </li>
        <li>
          <b>Files:</b> the circuits that you keep in projects, their earlier
          versions with your messages, and who made or changed each last.
        </li>
        <li>
          <b>Keys:</b> if you set a passphrase, when you chose it, your public
          key, and your private key, encrypted. For each encrypted project that
          you are in, the key that opens it, encrypted for you and for your
          tokens. We store neither the passphrase nor the recovery code.
        </li>
        <li>
          <b>Notifications:</b> what we told you, what you have read of it, and
          what you want no email about.
        </li>
        <li>
          <b>Record of changes:</b> what you changed in projects, tokens,
          requests, chips or for other users, and when.
        </li>
        <li>
          <b>Logs:</b> the IP address, time and page of each request, and the
          IDs of users and jobs that had a fault.
        </li>
      </ul>
      <p>
        The files and jobs of an encrypted project are stored so that only its
        members can open them. Its name and members, and the times and sizes of
        its files and jobs, are not encrypted.
      </p>
    </Section>
  );
}

/** What the data is for, with what of the law allows it where the operator says so. */
function Purposes({ basis }: { basis: PrivacyInfo["legal_basis"] }) {
  const purposes = [
    [
      "Run your jobs, manage accounts, projects, bookings and time on the chips, and notify you",
      basis.service,
    ],
    ["Keep the service secure, and find faults", basis.security],
    ["Statistics on the use of the chips", basis.statistics],
  ];
  const isBasisSet = purposes.some(([, law]) => law);
  return (
    <Section title={isBasisSet ? "Purposes and legal basis" : "Purposes"}>
      <Facts
        columns={isBasisSet ? ["Purpose", "Legal basis"] : ["Purpose"]}
        rows={purposes.map(([purpose, law]) =>
          isBasisSet ? [purpose, law ?? "Not stated"] : [purpose],
        )}
      />
      <p>
        Statistics show neither your name nor your circuits. You can object to
        being told apart in them, in Settings.
      </p>
    </Section>
  );
}

/** How long everything is kept, and what stays of somebody who deletes their account. */
function Retention({ info }: { info: PrivacyInfo }) {
  const { retention, device_retention, log_days } = info;
  const { unused_account_days, warning_days } = retention;
  const rows = [
    [
      "Account",
      formatEnd("you delete it", unused_account_days, "you were last active"),
    ],
    ["Projects, files and tokens", "Until they are deleted"],
    [
      "Keys",
      "Until you delete your passphrase or your account. Those of a token, until it is deleted",
    ],
    [
      "Bookings",
      formatEnd(
        "you cancel them or delete your account",
        device_retention.past_booking_days,
        "they end",
      ),
    ],
    ["Jobs", formatEnd("you delete them", retention.job_days, "they end")],
    [
      "Requests",
      formatEnd(
        "you delete your account",
        retention.request_days,
        "they are decided",
      ),
    ],
    [
      "Notifications",
      formatEnd(
        "you delete your account",
        retention.notice_days,
        "you got them",
      ),
    ],
    ["Record of changes", formatDays(retention.audit_days)],
    ...(log_days ? [["Logs", formatDays(log_days)]] : []),
  ];
  return (
    <Section title="Retention">
      <Facts columns={["Data", "Kept"]} rows={rows} />
      {unused_account_days && (
        <p>
          We email you {formatDays(warning_days)} before we delete an account
          that is not used. It stays if that email could not be sent, if it is
          disabled or an administrator's, or if it owns a project besides the
          personal one.
        </p>
      )}
      <p>
        Your browser opens encrypted projects until you sign out there, or
        change or recover your passphrase in another one. If you leave such a
        project, your key to it is deleted at once. Who was given the key is in
        an encrypted list, which has your user ID and your public key until a
        member next opens the project.
      </p>
      <p>
        If you delete your account, your personal project with its files, your
        tokens, jobs, requests and notifications go with it. What you wrote in
        the files of other projects stays, without your name. Other projects
        that you own need another owner first, or have to be deleted. If your
        account is disabled, an administrator can make another member the owner.
        The record of changes and the logs keep your user ID for their time,
        without your email.
      </p>
      <p>
        The computers that run the chips keep copies of your jobs{" "}
        {isSet(device_retention.job_days)
          ? `for up to ${formatDays(device_retention.job_days)} after they end`
          : "for a time of their own"}
        . If you delete your account, they delete your bookings to come, and
        remove your user ID from past bookings and from those copies. When a
        chip moves to another computer or is deleted, we delete its data from
        the computer that ran it.
      </p>
    </Section>
  );
}

/** A part of the policy, with its heading. */
function Section({ title, children }: PropsWithChildren<{ title: string }>) {
  return (
    <section className="grid grid-cols-1 gap-3">
      <h2 className="text-xl font-semibold tracking-tight">{title}</h2>
      {children}
    </section>
  );
}

/** A table of short facts. */
function Facts({ columns, rows }: { columns: string[]; rows: ReactNode[][] }) {
  return (
    <Table className="[overflow-wrap:break-word]">
      <TableHeader>
        <TableRow>
          {columns.map((column) => (
            <TableHead key={column}>{column}</TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {rows.map((cells, index) => (
          <TableRow key={index}>
            {cells.map((cell, index) => (
              <TableCell key={index} className="align-top">
                {cell}
              </TableCell>
            ))}
          </TableRow>
        ))}
      </TableBody>
    </Table>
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

/** Writes until when something is kept: what one does to end it, or some days after an event if there is a number of them. */
function formatEnd(
  deed: string,
  days: number | null | undefined,
  event: string,
): string {
  return days
    ? `Until ${deed}, or ${formatDays(days)} after ${event}`
    : `Until ${deed}`;
}

/** Whether there is a number of days. */
function isSet(days?: number | null): days is number {
  return days !== undefined && days !== null;
}

/** Writes a number of days, which is without limit if there is none. */
function formatDays(days?: number | null): string {
  if (!isSet(days)) return "Without limit";
  return days === 1 ? "1 day" : `${days} days`;
}
