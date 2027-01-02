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


import { useSuspenseQuery } from "@tanstack/react-query";
import { Trash2 } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { deleteMe, meQuery } from "@/lib/api/auth";
import { lostProjectsQuery } from "@/lib/api/encryption";
import { projectsQuery } from "@/lib/api/projects";

const DELETED =
  "Your jobs, tokens, requests, bookings and personal project are deleted, and only records without your name stay.";

/** Says who one is here, and deletes the account. */
export function AccountCard() {
  const { data: me } = useSuspenseQuery(meQuery);

  return (
    <Card>
      <CardHeader>
        <CardTitle>Account</CardTitle>
      </CardHeader>
      <CardContent className="grid gap-4 text-sm">
        <div className="flex flex-wrap items-center justify-between gap-x-4">
          Email
          <span className="text-muted-foreground [overflow-wrap:anywhere]">
            {me.email}
          </span>
        </div>
        <div className="flex items-center justify-between">
          Delete account
          <DeleteAccount userId={me.id} />
        </div>
      </CardContent>
    </Card>
  );
}

/** The button to delete one's account. Whoever owns a project that others may need is sent to give it away first. */
function DeleteAccount({ userId }: DeleteAccountProps) {
  const navigate = useNavigate();
  const { data: projects } = useSuspenseQuery(projectsQuery);
  const { data: lost } = useSuspenseQuery(lostProjectsQuery);
  const owned = projects.filter(
    ({ is_personal, owner_id }) => !is_personal && owner_id === userId,
  );
  const trigger = (
    <Button variant="destructive-outline" aria-label="Delete account">
      <Trash2 className="mr-2 h-4 w-4" />
      Delete
    </Button>
  );

  async function handleDelete() {
    await deleteMe();
    // a page that is loaded anew has forgotten all that it knew of the person
    window.location.assign("/login");
  }

  if (owned.length > 0) {
    return (
      <ConfirmDialog
        trigger={trigger}
        title="Transfer projects"
        description={`Transfer or delete ${listNames(owned)} first.`}
        confirmText="View"
        onConfirm={async () => navigate("/projects")}
      />
    );
  }
  return (
    <ConfirmDialog
      trigger={trigger}
      title="Delete account?"
      description={lost.length > 0 ? `${DELETED} ${describeLoss(lost)}` : DELETED}
      confirmText="Delete"
      isDestructive
      onConfirm={handleDelete}
    />
  );
}

/** Says which projects nobody can open once the account is gone. */
function describeLoss(projects: { name: string }[]) {
  return `You are the last one who can open ${listNames(projects)}: confirm another member there first, or nobody can open what is in it again.`;
}

function listNames(projects: { name: string }[]) {
  return projects.map(({ name }) => `“${name}”`).join(", ");
}

interface DeleteAccountProps {
  userId: string;
}
