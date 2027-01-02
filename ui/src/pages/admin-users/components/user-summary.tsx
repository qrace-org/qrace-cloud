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
  useQuery,
  useQueryClient,
  useSuspenseQuery,
} from "@tanstack/react-query";
import { Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DetailItem } from "@/components/ui/detail-item";
import { EnableButton } from "@/components/ui/enable-button";
import { RecordTitle } from "@/components/ui/record-title";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { meQuery } from "@/lib/api/auth";
import { getLostProjectsQuery, type LostProject } from "@/lib/api/encryption";
import { formatNames } from "@/lib/api/projects";
import {
  updateUser,
  deleteUser,
  getUserStatus,
  type User,
  usersQuery,
} from "@/lib/api/users";
import { CalibrationAccess } from "./calibration-access";
import { RoleSelect } from "./role-select";

const DELETED =
  "Their jobs, tokens, requests, bookings and personal project are deleted, and only records without their name stay.";

/** Shows a user to an administrator in the panel at the side. One deletes one's own account in the settings. */
export function UserSummary({ user }: Props) {
  const queryClient = useQueryClient();
  const { data: me } = useSuspenseQuery(meQuery);
  const lost = useQuery(getLostProjectsQuery(user.id));

  async function setIsActive(is_active: boolean) {
    await updateUser(user.id, { is_active });
    await queryClient.invalidateQueries(usersQuery);
  }

  async function handleDelete() {
    await deleteUser(user.id);
    await queryClient.invalidateQueries();
  }

  return (
    <div className="grid gap-6">
      <RecordTitle kind="User" name={user.email} />
      <dl className="grid gap-3 text-sm">
        <DetailItem label="Status">
          <StatusBadge status={getUserStatus(user)} />
        </DetailItem>
        <DetailItem label="Role">
          <RoleSelect user={user} isMe={user.id === me.id} />
        </DetailItem>
        <DetailItem label="Joined">
          <RelativeTime time={user.created_at} />
        </DetailItem>
        <DetailItem label="Last active">
          <RelativeTime time={user.last_active_at} />
        </DetailItem>
      </dl>
      <CalibrationAccess user={user} />
      {user.id !== me.id && (
        <div className="flex flex-wrap items-center gap-3 border-t pt-6">
          <EnableButton
            isEnabled={user.is_active}
            title={`Disable user “${user.email}”?`}
            description="They are signed out, and their tokens are deleted."
            onChange={setIsActive}
          />
          <ConfirmDialog
            trigger={
              // not before one can be told what is lost
              <Button variant="destructive-outline" disabled={lost.isPending}>
                <Trash2 className="mr-2 h-4 w-4" />
                Delete
              </Button>
            }
            title={`Delete user “${user.email}”?`}
            description={describeDeletion(lost.data)}
            confirmText="Delete"
            isDestructive
            onConfirm={handleDelete}
          />
        </div>
      )}
    </div>
  );
}

/** Says what goes with a user, and which projects nobody can open then, if that is known. */
function describeDeletion(lost?: LostProject[]) {
  if (!lost) {
    return `${DELETED} Which encrypted projects nobody can open then is not known now.`;
  }
  return lost.length > 0
    ? `${DELETED} Nobody else can open ${formatNames(lost)}, so its members lose what is in there.`
    : DELETED;
}

interface Props {
  user: User;
}
