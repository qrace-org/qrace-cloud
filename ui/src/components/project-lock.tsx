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

import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Lock } from "lucide-react";
import type { ReactNode } from "react";
import { useForm } from "react-hook-form";
import { Link } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { CopyableCode } from "@/components/ui/copyable-code";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import {
  acceptKey,
  type Encryption,
  getEncryptionQuery,
} from "@/lib/api/encryption";
import { passphraseQuery, sendPassphrase } from "@/lib/api/passphrase";
import type { Project } from "@/lib/api/projects";
import { z } from "@/lib/zod";

const SCHEMA = z.object({ passphrase: z.string().min(1, "Required") });

/** Shows what is in a project, or if it is encrypted and not open to one yet, what to do about that. */
export function ProjectLock({ project, children }: Props) {
  const { data: encryption, error } = useQuery({
    ...getEncryptionQuery(project.id),
    enabled: project.is_encrypted,
  });

  if (!project.is_encrypted) return children;
  if (!encryption) return <ErrorText error={error} />;
  if (!encryption.obstacle) return children;
  return (
    <section
      aria-label="Encrypted"
      className="mx-auto grid w-full max-w-sm gap-4 py-6"
    >
      <Lock aria-hidden className="mx-auto h-8 w-8 text-muted-foreground" />
      <NextStep projectId={project.id} encryption={encryption} />
    </section>
  );
}

interface Props {
  project: Pick<Project, "id" | "is_encrypted">;
  /** What is in it, for who can open it. */
  children: ReactNode;
}

/** What a member has to do next to open a project. */
function NextStep({ projectId, encryption }: NextStepProps) {
  switch (encryption.obstacle) {
    case "no-passphrase":
      return (
        <Button asChild>
          <Link to="/settings">Set passphrase</Link>
        </Button>
      );
    case "locked":
      return <UnlockForm />;
    case "unaccepted":
      return (
        <ProjectCode projectId={projectId} code={encryption.project_code!} />
      );
    case "unopened":
      return (
        <p className="text-center text-sm text-muted-foreground">
          The owner of the project has to open it first
        </p>
      );
    default:
      return (
        <CopyableCode
          label="Your code"
          info="A member compares it with the one they see, and confirms you"
          code={encryption.own_code ?? ""}
        />
      );
  }
}

interface NextStepProps {
  projectId: string;
  encryption: Encryption;
}

/** Takes one's passphrase, which opens all of one's encrypted projects in this browser. */
function UnlockForm() {
  const queryClient = useQueryClient();
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: { passphrase: "" },
  });
  const { mutate, isPending, error } = useMutation({
    mutationFn: ({ passphrase }: z.infer<typeof SCHEMA>) =>
      sendPassphrase(passphrase),
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: ["encryption"] }),
        // those of encrypted projects have their names and results now
        queryClient.invalidateQueries({ queryKey: ["jobs"] }),
        queryClient.invalidateQueries(passphraseQuery),
      ]),
    // what one has typed is not to stay in memory
    gcTime: 0,
    networkMode: "always",
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((input) => mutate(input))}
        className="grid gap-4"
      >
        <FormRow control={form.control} name="passphrase" label="Passphrase">
          {(field) => (
            <Input {...field} type="password" autoComplete="current-password" />
          )}
        </FormRow>
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Unlock
        </Button>
      </form>
    </Form>
  );
}

/** The code of a project's key, which one accepts once a member sees the same. */
function ProjectCode({ projectId, code }: ProjectCodeProps) {
  const queryClient = useQueryClient();

  async function handleAccept() {
    try {
      await acceptKey(projectId, code);
    } finally {
      // if it is refused, the project has another key now
      await queryClient.invalidateQueries(getEncryptionQuery(projectId));
    }
  }

  return (
    <>
      <CopyableCode
        label="Project code"
        info="A member sees it in the details of the project"
        code={code}
      />
      <ConfirmDialog
        trigger={<Button>Accept</Button>}
        title={`Does a member see “${code}” too?`}
        description="With another code, somebody else could read what you write."
        confirmText="Accept"
        onConfirm={handleAccept}
      />
    </>
  );
}

interface ProjectCodeProps {
  projectId: string;
  code: string;
}
