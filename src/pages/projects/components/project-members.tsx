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


import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { CopyableCode } from "@/components/ui/copyable-code";
import { ErrorText } from "@/components/ui/error-text";
import {
  getMembersQuery,
  type Member,
  type Project,
  projectsQuery,
  removeMember,
  setOwner,
} from "@/lib/api/projects";
import { makeRequestAddress } from "@/lib/wishes";
import { NewMemberForm } from "./new-member-form";

/** Lists who is in a project. Its owner adds and removes them here, and gives it to one of them. */
export function ProjectMembers({ project, isOwner }: Props) {
  const { data: members, error } = useQuery(getMembersQuery(project.id));
  const address = makeRequestAddress("membership", project.id);

  return (
    <section className="grid gap-4 border-t pt-6">
      <h3 className="font-medium">Members</h3>
      <ErrorText error={error} />
      <ul className="grid gap-3 text-sm">
        {members?.map((member) => (
          <li
            key={member.user_id}
            className="flex flex-wrap items-center justify-between gap-2"
          >
            <span className="[overflow-wrap:anywhere]">{member.email}</span>
            {member.user_id === project.owner_id ? (
              <span className="text-muted-foreground">Owner</span>
            ) : (
              isOwner && <MemberActions project={project} member={member} />
            )}
          </li>
        ))}
      </ul>
      {isOwner && <NewMemberForm projectId={project.id} />}
      <div className="grid gap-2">
        <CopyableCode
          label="Link to join"
          code={window.location.origin + address}
        />
        <p className="text-sm text-muted-foreground">
          Whoever opens it can ask to join.{" "}
          {isOwner ? "You decide." : "The owner decides."}
        </p>
      </div>
    </section>
  );
}

interface Props {
  project: Project;
  isOwner: boolean;
}

function MemberActions({ project, member }: MemberActionsProps) {
  const queryClient = useQueryClient();

  async function handleGive() {
    await setOwner(project.id, member.user_id);
    await queryClient.invalidateQueries(projectsQuery);
  }

  async function handleRemove() {
    await removeMember(project.id, member.user_id);
    await queryClient.invalidateQueries(projectsQuery);
  }

  return (
    <div className="flex gap-2">
      <ConfirmDialog
        trigger={
          <Button variant="outline" size="sm">
            Make owner
          </Button>
        }
        title={`Give “${project.name}” to ${member.email}?`}
        description="They decide on its members from then on, and you stay in it as a member."
        confirmText="Give"
        onConfirm={handleGive}
      />
      <ConfirmDialog
        trigger={
          <Button variant="outline" size="sm">
            Remove
          </Button>
        }
        title={`Remove ${member.email} from “${project.name}”?`}
        description="They can run no more jobs for it, and their tokens for it end at once."
        confirmText="Remove"
        onConfirm={handleRemove}
      />
    </div>
  );
}

interface MemberActionsProps {
  project: Project;
  member: Member;
}
