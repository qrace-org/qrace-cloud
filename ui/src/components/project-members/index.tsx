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
import { Ellipsis } from "lucide-react";
import { useRef, useState } from "react";
import { IconButton } from "@/components/ui/button";
import { Question } from "@/components/ui/confirm-dialog";
import { CopyableCode } from "@/components/ui/copyable-code";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { ErrorText } from "@/components/ui/error-text";
import {
  updateProject,
  getMembersQuery,
  type Member,
  type Project,
  projectsQuery,
  removeMember,
} from "@/lib/api/projects";
import { NewMemberForm } from "./new-member-form";

/** Lists who is in a project. Its owner adds and removes them here. Whoever may, transfers it to one of them. */
export function ProjectMembers({ project, isEditable, isTransferableTo }: Props) {
  const { data: members, error } = useQuery(getMembersQuery(project.id));
  const invite = `${window.location.origin}/join/${project.id}`;

  return (
    <section className="grid gap-4 border-t pt-6">
      <h3 className="font-medium">Members</h3>
      <ErrorText error={error} />
      <ul className="grid gap-3 text-sm">
        {members?.map((member) => (
          <li
            key={member.user_id}
            className="flex min-h-7 items-center gap-2"
          >
            <span className="mr-auto [overflow-wrap:anywhere]">
              {member.email}
            </span>
            <span className="text-muted-foreground">
              {member.user_id === project.owner_id ? "Owner" : "Member"}
            </span>
            {member.user_id !== project.owner_id && isTransferableTo(member) && (
              <MemberActions
                project={project}
                member={member}
                isRemovable={isEditable}
              />
            )}
          </li>
        ))}
      </ul>
      {isEditable && <NewMemberForm projectId={project.id} />}
      <CopyableCode label="Invite" code={invite} />
    </section>
  );
}

interface Props {
  project: Project;
  /** Whether the one who looks may change who is in it. */
  isEditable: boolean;
  /** Whether they may transfer it to a member. */
  isTransferableTo: (member: Member) => boolean;
}

function MemberActions({ project, member, isRemovable }: MemberActionsProps) {
  const queryClient = useQueryClient();
  const [action, setAction] = useState<"transfer" | "remove">();
  const menuButton = useRef<HTMLButtonElement>(null);
  const close = () => setAction(undefined);

  async function handleTransfer() {
    await updateProject(project.id, { owner_id: member.user_id });
    await queryClient.invalidateQueries(projectsQuery);
  }

  async function handleRemove() {
    await removeMember(project.id, member.user_id);
    await queryClient.invalidateQueries(projectsQuery);
  }

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <IconButton
            ref={menuButton}
            variant="ghost"
            className="h-7 w-7"
            Icon={Ellipsis}
            tooltip="More"
            aria-label={`More for ${member.email}`}
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => setAction("transfer")}>
            Transfer
          </DropdownMenuItem>
          {isRemovable && (
            <DropdownMenuItem
              isDestructive
              onSelect={() => setAction("remove")}
            >
              Remove
            </DropdownMenuItem>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
      <Question
        isOpen={action === "transfer"}
        onOpenChange={close}
        title={`Transfer project “${project.name}” to ${member.email}?`}
        description="They decide who is in it, and only they can transfer it back."
        confirmText="Transfer"
        onConfirm={handleTransfer}
        opener={menuButton}
      />
      <Question
        isOpen={action === "remove"}
        onOpenChange={close}
        title={`Remove ${member.email} from “${project.name}”?`}
        description="Their tokens for this project stop working."
        confirmText="Remove"
        isDestructive
        onConfirm={handleRemove}
        opener={menuButton}
      />
    </>
  );
}

interface MemberActionsProps {
  project: Project;
  member: Member;
  isRemovable: boolean;
}
