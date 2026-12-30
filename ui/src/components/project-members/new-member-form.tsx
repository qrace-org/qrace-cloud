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


import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { UserEmailInput } from "@/components/ui/user-email-input";
import { addMember, projectsQuery } from "@/lib/api/projects";
import { z } from "@/lib/zod";

const SCHEMA = z.object({
  email: z.string().trim().min(1, "Required"),
});

/** The button to add somebody to a project, which opens the field for their email. */
export function NewMemberForm({ projectId }: Props) {
  const [isOpen, setIsOpen] = useState(false);
  const queryClient = useQueryClient();
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: { email: "" },
  });
  const { mutate, isPending, error } = useMutation({
    mutationFn: ({ email }: z.output<typeof SCHEMA>) =>
      addMember(projectId, email),
    onSuccess: async () => {
      await queryClient.invalidateQueries(projectsQuery);
      form.reset();
      setIsOpen(false);
    },
  });

  if (!isOpen) {
    return (
      <Button
        variant="outline"
        size="sm"
        className="w-fit"
        aria-label="Add member"
        onClick={() => setIsOpen(true)}
      >
        <Plus className="mr-1.5 h-4 w-4" />
        Add
      </Button>
    );
  }
  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((values) => mutate(values))}
        className="grid gap-4"
      >
        <FormRow
          control={form.control}
          name="email"
          label="Email"
          info="They must have signed in once"
        >
          {(field) => <UserEmailInput {...field} autoFocus />}
        </FormRow>
        <ErrorText error={error} />
        <div className="flex gap-3">
          <Button type="submit" size="sm" disabled={isPending}>
            Add
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setIsOpen(false)}
          >
            Cancel
          </Button>
        </div>
      </form>
    </Form>
  );
}

interface Props {
  projectId: string;
}
