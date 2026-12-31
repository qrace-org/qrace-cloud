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

import { useQuery, useSuspenseQuery } from "@tanstack/react-query";
import {
  ClipboardCheck,
  Cpu,
  FolderOpen,
  KeyRound,
  LayoutDashboard,
  type LucideIcon,
  MailQuestion,
  Megaphone,
  Play,
  Users,
} from "lucide-react";
import { meQuery } from "@/lib/api/auth";
import { projectsQuery } from "@/lib/api/projects";
import { pendingRequestsQuery } from "@/lib/api/requests";

const DECIDE = "/approvals";

/** All pages that a menu may have. */
export const NAV_LINKS: NavLink[] = [
  { to: "/", text: "Dashboard", Icon: LayoutDashboard },
  { to: "/chips", text: "Chips", Icon: Cpu },
  { to: "/run", text: "Run", Icon: Play },
  { to: "/projects", text: "Projects", Icon: FolderOpen },
  { to: "/requests", text: "Requests", Icon: MailQuestion },
  { to: DECIDE, text: "Approvals", Icon: ClipboardCheck },
  { to: "/tokens", text: "Tokens", Icon: KeyRound },
];

/** The pages that only administrators have. */
export const ADMIN_LINKS: NavLink[] = [
  { to: "/admin/chips", text: "Chips", Icon: Cpu },
  { to: "/admin/projects", text: "Projects", Icon: FolderOpen },
  { to: "/admin/users", text: "Users", Icon: Users },
  { to: "/admin/announcements", text: "Announcements", Icon: Megaphone },
];

/** Finds the pages that the menu has for the one who is signed in, with how much waits for them on each. */
export function useNavLinks(): NavLink[] {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: projects } = useSuspenseQuery(projectsQuery);
  const isDecider =
    me.is_admin ||
    projects.some(
      (project) => !project.is_personal && project.owner_id === me.id,
    );
  const { data: pending } = useQuery({
    ...pendingRequestsQuery,
    enabled: isDecider,
  });

  if (!isDecider) return NAV_LINKS.filter(({ to }) => to !== DECIDE);
  return NAV_LINKS.map((link) =>
    link.to === DECIDE ? { ...link, count: pending?.length } : link,
  );
}

interface NavLink {
  to: string;
  text: string;
  Icon: LucideIcon;
  /** How much waits for one there. */
  count?: number;
}
