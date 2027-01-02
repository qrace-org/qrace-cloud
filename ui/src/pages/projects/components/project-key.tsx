// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import { useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { CopyableCode } from "@/components/ui/copyable-code";
import {
  confirmMember,
  getEncryptionQuery,
  type WaitingMember,
} from "@/lib/api/encryption";

/** Shows the code of an encrypted project that one can open, and the members who wait until one confirms them. */
export function ProjectKey({ projectId }: Props) {
  const { data: encryption } = useSuspenseQuery(getEncryptionQuery(projectId));

  return (
    <>
      <CopyableCode
        label="Project code"
        info="New members compare it with the one they see"
        code={encryption.project_code ?? ""}
      />
      {encryption.waiting.length > 0 && (
        <ul aria-label="Waiting" className="grid gap-3 text-sm">
          {encryption.waiting.map((member) => (
            <li key={member.user_id} className="flex items-center gap-2">
              <span className="mr-auto [overflow-wrap:anywhere]">
                {member.email}
              </span>
              {member.code ? (
                <ConfirmButton
                  projectId={projectId}
                  member={member}
                  code={member.code}
                />
              ) : (
                <span className="text-muted-foreground">No passphrase</span>
              )}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

interface Props {
  projectId: string;
}

/** Asks whether a member sees the same code, and gives them what opens the project. */
function ConfirmButton({ projectId, member, code }: ConfirmButtonProps) {
  const queryClient = useQueryClient();

  async function handleConfirm() {
    try {
      await confirmMember(projectId, member.user_id, code);
    } finally {
      // if it is refused, they have another key now
      await queryClient.invalidateQueries(getEncryptionQuery(projectId));
    }
  }

  return (
    <ConfirmDialog
      trigger={
        <Button
          variant="outline"
          size="sm"
          aria-label={`Confirm ${member.email}`}
        >
          Confirm
        </Button>
      }
      title={`Does ${member.email} see “${code}” too?`}
      description="With another code, somebody else would get what opens the project."
      confirmText="Confirm"
      onConfirm={handleConfirm}
    />
  );
}

interface ConfirmButtonProps {
  projectId: string;
  member: WaitingMember;
  code: string;
}
