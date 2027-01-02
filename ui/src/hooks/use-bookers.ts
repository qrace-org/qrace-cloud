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
import { useMemo } from "react";
import { useEmails } from "@/hooks/use-emails";
import { meQuery } from "@/lib/api/auth";
import type { Booking } from "@/lib/api/bookings";
import {
  allProjectsQuery,
  type Project,
  projectsQuery,
} from "@/lib/api/projects";

/** Whom a booking is for, as far as one may know. */
export interface Booker {
  /** Who booked it: "You", or for an administrator an email. */
  user?: string;
  /** The project that it is for. */
  project?: Project;
  /** Whether one's own jobs can go first in it. */
  isOwn: boolean;
}

/** Gives what finds whom a booking is for. */
export function useBookers(): (booking: Booking) => Booker {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: own } = useSuspenseQuery(projectsQuery);
  const { data: all } = useQuery({
    ...allProjectsQuery,
    enabled: me.is_admin,
  });
  const emails = useEmails();
  return useMemo(() => {
    const ownProjects = new Map(own.map((project) => [project.id, project]));
    const allProjects = new Map(all?.map((project) => [project.id, project]));
    return ({ user_id, project_id, scope }) => {
      const isMine = user_id === me.id;
      return {
        user: isMine ? "You" : emails.get(user_id ?? ""),
        project:
          ownProjects.get(project_id ?? "") ??
          allProjects.get(project_id ?? ""),
        isOwn: scope === "project" ? ownProjects.has(project_id ?? "") : isMine,
      };
    };
  }, [own, all, emails, me.id]);
}
