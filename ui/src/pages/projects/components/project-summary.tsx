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


import { useQueryClient } from "@tanstack/react-query";
import { LogOut, SquarePen, Trash2 } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { ProjectName } from "@/components/project-name";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { DetailItem } from "@/components/ui/detail-item";
import { RecordTitle } from "@/components/ui/record-title";
import { RelativeTime } from "@/components/ui/relative-time";
import { StatusBadge } from "@/components/ui/status-badge";
import {
  deleteProject,
  getProjectStatus,
  type Project,
  removeMember,
} from "@/lib/api/projects";
import { EXPLANATIONS } from "@/lib/explanations";
import { formatSeconds } from "@/lib/time";
import { makeRequestAddress } from "@/lib/wishes";
import { ProjectLock } from "@/components/project-lock";
import { ProjectMembers } from "@/components/project-members";
import { EditProjectForm } from "./edit-project-form";
import { EncryptionItem } from "./encryption-item";
import { ProjectKey } from "./project-key";

/** Shows a project in the panel at the side, with its members, and what one may do with it. */
export function ProjectSummary({ project, myId }: Props) {
  const queryClient = useQueryClient();
  const [isEditing, setIsEditing] = useState(false);
  const isOwner = project.owner_id === myId;

  async function handleLeave() {
    await removeMember(project.id, myId);
    // tokens and requests go with it
    await queryClient.invalidateQueries();
  }

  async function handleDelete() {
    await deleteProject(project.id);
    await queryClient.invalidateQueries();
  }

  if (isEditing) {
    return (
      <EditProjectForm project={project} onClose={() => setIsEditing(false)} />
    );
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
        <DetailItem label="Time">
          {formatSeconds(project.qpu_seconds)}
          {project.is_active && (
            <RequestLink kind="time" projectId={project.id} />
          )}
        </DetailItem>
        <DetailItem label="Pulses" info={EXPLANATIONS.pulses}>
          {project.is_pulse_allowed ? "Enabled" : "Disabled"}
          {project.is_active && !project.is_pulse_allowed && (
            <RequestLink kind="pulses" projectId={project.id} />
          )}
        </DetailItem>
        <EncryptionItem project={project} isOwner={isOwner} />
        <DetailItem label="Created">
          <RelativeTime time={project.created_at} />
        </DetailItem>
      </dl>
      {!project.is_personal && (
        <>
          <ProjectMembers
            project={project}
            isEditable={isOwner}
            isTransferableTo={() => isOwner}
          />
          {project.is_encrypted && (
            <section className="grid gap-4 border-t pt-6">
              <h3 className="font-medium">Encryption</h3>
              <ProjectLock project={project}>
                <ProjectKey projectId={project.id} />
              </ProjectLock>
            </section>
          )}
          <div className="flex flex-wrap gap-3 border-t pt-6">
            {isOwner && (
              <Button variant="outline" onClick={() => setIsEditing(true)}>
                <SquarePen className="mr-2 h-4 w-4" />
                Edit
              </Button>
            )}
            {isOwner ? (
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
            ) : (
              <ConfirmDialog
                trigger={
                  <Button variant="destructive-outline" aria-label="Leave project">
                    <LogOut className="mr-2 h-4 w-4" />
                    Leave
                  </Button>
                }
                title={`Leave project “${project.name}”?`}
                description="Your tokens for this project stop working."
                confirmText="Leave"
                isDestructive
                onConfirm={handleLeave}
              />
            )}
          </div>
        </>
      )}
    </div>
  );
}

interface Props {
  project: Project;
  myId: string;
}

/** Leads to the form that asks for more of something for a project. */
function RequestLink({ kind, projectId }: RequestLinkProps) {
  return (
    <Link
      to={makeRequestAddress(kind, projectId)}
      aria-label={`Request ${kind}`}
      className="ml-3 text-link underline-offset-4 hover:underline"
    >
      Request
    </Link>
  );
}

interface RequestLinkProps {
  kind: "time" | "pulses";
  projectId: string;
}
