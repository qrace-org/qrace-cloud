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


import {
  ClipboardCheck,
  Clock,
  FolderOpen,
  type LucideIcon,
  MailQuestion,
  Megaphone,
  UserRound,
} from "lucide-react";
import type { NoticeKind } from "@/lib/api/notices";

/** What the pages call each kind of notice, its icon, and the page where there is more of it. */
export const NOTICE_KINDS: Record<NoticeKind, NoticeKindInfo> = {
  request: { text: "Approvals", Icon: ClipboardCheck, page: "/approvals" },
  decision: { text: "Requests", Icon: MailQuestion, page: "/requests" },
  membership: { text: "Projects", Icon: FolderOpen, page: "/projects" },
  time: { text: "Time", Icon: Clock, page: "/projects" },
  account: { text: "Account", Icon: UserRound, page: "/settings" },
  announcement: { text: "Announcements", Icon: Megaphone },
};

interface NoticeKindInfo {
  text: string;
  Icon: LucideIcon;
  page?: string;
}
