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
import { useState } from "react";
import { Question } from "@/components/ui/confirm-dialog";
import { SelectInput } from "@/components/ui/select-input";
import { updateUser, type User } from "@/lib/api/users";

const ROLES = [
  { value: "user", text: "User" },
  { value: "admin", text: "Administrator" },
];

/** Shows whether a user is an administrator, and changes it after a question. */
export function RoleSelect({ user, isMe }: Props) {
  const queryClient = useQueryClient();
  const [isAsking, setIsAsking] = useState(false);

  async function handleChange() {
    await updateUser(user.id, { is_admin: !user.is_admin });
    // what one sees oneself may depend on it
    await queryClient.invalidateQueries();
  }

  return (
    <div className="w-40">
      <SelectInput
        aria-label="Role"
        value={user.is_admin ? "admin" : "user"}
        onChange={() => setIsAsking(true)}
        options={ROLES}
      />
      <Question
        isOpen={isAsking}
        onOpenChange={setIsAsking}
        title={
          user.is_admin
            ? `Make “${user.email}” a user?`
            : `Make “${user.email}” an administrator?`
        }
        description={describeChange(user.is_admin, isMe)}
        confirmText="Change"
        onConfirm={handleChange}
      />
    </div>
  );
}

interface Props {
  user: User;
  /** Whether it is the one who looks. */
  isMe: boolean;
}

function describeChange(isAdmin: boolean, isMe: boolean): string {
  if (!isAdmin) return "They can then change all chips, projects and users.";
  if (isMe) return "Only another administrator can undo it.";
  return "They can then change only what is their own.";
}
