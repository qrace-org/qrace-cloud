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
  useMutation,
  useQueryClient,
  useSuspenseQuery,
} from "@tanstack/react-query";
import { Trash2 } from "lucide-react";
import { ProjectMembers } from "@/components/project-members";
import { ProjectName } from "@/components/project-name";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DetailItem } from "@/components/ui/detail-item";
import { EnableButton } from "@/components/ui/enable-button";
import { ErrorText } from "@/components/ui/error-text";
import { RecordTitle } from "@/components/ui/record-title";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import { Switch } from "@/components/ui/switch";
import {
  updateProject,
  deleteProject,
  getProjectStatus,
  type ProjectPatch,
  projectsQuery,
} from "@/lib/api/projects";
import { usersQuery } from "@/lib/api/users";
import { EXPLANATIONS } from "@/lib/explanations";
import { formatSeconds } from "@/lib/time";
import { formatBytes, MEBIBYTE } from "@/lib/units";
import { AmountItem } from "./amount-item";
import type { ProjectRow } from "./columns";
import { ProjectOwner } from "./project-owner";

/** Shows a project to an administrator in the panel at the side, where all can be changed that is not for its owner alone. */
export function ProjectSummary({ project, myId }: Props) {
  const queryClient = useQueryClient();
  const { data: users } = useSuspenseQuery(usersQuery);
  const isOwner = project.owner_id === myId;
  const isActive = (userId: string) =>
    users.some(({ id, is_active }) => id === userId && is_active);
  const { mutate, isPending, error } = useMutation({ mutationFn: update });

  async function update(patch: ProjectPatch) {
    await updateProject(project.id, patch);
    await queryClient.invalidateQueries(projectsQuery);
  }

  async function handleDelete() {
    await deleteProject(project.id);
    await queryClient.invalidateQueries();
  }

  return (
    <div className="grid gap-6">
      <header className="grid gap-2">
        <RecordTitle kind="Project" name={<ProjectName project={project} />} />
        {project.description && (
          <p className="whitespace-pre-wrap text-sm text-muted-foreground [overflow-wrap:anywhere]">
            {project.description}
          </p>
        )}
      </header>
      <dl className="grid gap-3 text-sm">
        <DetailItem label="Status">
          <StatusBadge status={getProjectStatus(project)} />
        </DetailItem>
        <DetailItem
          label="Owner"
          info="An administrator can choose another member if the owner is disabled"
        >
          <ProjectOwner project={project} />
        </DetailItem>
        <AmountItem
          label="Time"
          text={formatSeconds(project.qpu_seconds)}
          unit="min"
          unitName="minutes"
          start={60}
          onAdd={(minutes) => update({ added_qpu_seconds: minutes * 60 })}
        />
        <AmountItem
          label="Extra storage"
          text={formatBytes(project.extra_file_bytes)}
          unit="MiB"
          unitName="MiB"
          start={20}
          onAdd={(mebibytes) =>
            update({ added_file_bytes: Math.round(mebibytes * MEBIBYTE) })
          }
        />
        <DetailItem label="Pulses" info={EXPLANATIONS.pulses}>
          <Switch
            aria-label="Pulses"
            checked={project.is_pulse_allowed}
            disabled={isPending}
            onCheckedChange={(is_pulse_allowed) => mutate({ is_pulse_allowed })}
          />
        </DetailItem>
        <DetailItem label="Created">
          <RelativeTime time={project.created_at} />
        </DetailItem>
      </dl>
      <ErrorText error={error} />
      {!project.is_personal && (
        <ProjectMembers
          project={project}
          isEditable={isOwner}
          isTransferableTo={({ user_id }) =>
            isOwner || (project.isOwnerDisabled && isActive(user_id))
          }
        />
      )}
      <div className="flex flex-wrap gap-3 border-t pt-6">
        <EnableButton
          isEnabled={project.is_active}
          title={`Disable project “${project.name}”?`}
          description="Its members can run no jobs for it until it is enabled again."
          onChange={(is_active) => update({ is_active })}
        />
        {!project.is_personal && (
          <ConfirmDialog
            trigger={
              <Button variant="destructive-outline" aria-label="Delete project">
                <Trash2 className="mr-2 h-4 w-4" />
                Delete
              </Button>
            }
            title={`Delete project “${project.name}”?`}
            description="Its tokens stop working, and the time that it has left is lost."
            confirmText="Delete"
            isDestructive
            onConfirm={handleDelete}
          />
        )}
      </div>
    </div>
  );
}

interface Props {
  project: ProjectRow;
  myId: string;
}
