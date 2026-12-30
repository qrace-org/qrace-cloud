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
import { useRef, useState } from "react";
import { useForm } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { DetailItem } from "@/components/ui/detail-item";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { NumberInput } from "@/components/ui/number-input";
import { updateProject, type Project, projectsQuery } from "@/lib/api/projects";
import { formatSeconds } from "@/lib/time";
import { z } from "@/lib/zod";

const SCHEMA = z.object({
  minutes: z.coerce
    .number<number>("Required")
    .refine((minutes) => minutes !== 0, "Must not be 0"),
});

/** The line that says what time a project has left, with a field to add to it. */
export function ProjectTime({ project }: Props) {
  const button = useRef<HTMLButtonElement>(null);
  const [isAdding, setIsAdding] = useState(false);

  function handleClose() {
    setIsAdding(false);
    button.current?.focus();
  }

  return (
    <>
      <DetailItem label="Time">
        {formatSeconds(project.qpu_seconds)}
        <button
          ref={button}
          type="button"
          aria-label="Add time"
          aria-expanded={isAdding}
          className="ml-3 rounded-sm text-primary underline-offset-4 hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          onClick={() => setIsAdding(!isAdding)}
        >
          Add
        </button>
      </DetailItem>
      {isAdding && (
        <div>
          <AddTimeForm projectId={project.id} onClose={handleClose} />
        </div>
      )}
    </>
  );
}

interface Props {
  project: Project;
}

function AddTimeForm({ projectId, onClose }: AddTimeFormProps) {
  const queryClient = useQueryClient();
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: { minutes: 60 },
  });
  const { mutate, isPending, error } = useMutation({
    mutationFn: ({ minutes }: z.output<typeof SCHEMA>) =>
      updateProject(projectId, { added_qpu_seconds: minutes * 60 }),
    onSuccess: async () => {
      await queryClient.invalidateQueries(projectsQuery);
      onClose();
    },
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((values) => mutate(values))}
        className="grid gap-4"
      >
        <FormRow
          control={form.control}
          name="minutes"
          label="Amount"
          info="A negative amount takes time away"
        >
          {(field) => (
            <NumberInput
              {...field}
              unit="min"
              aria-label="Amount in minutes"
              autoFocus
            />
          )}
        </FormRow>
        <ErrorText error={error} />
        <div className="flex gap-3">
          <Button type="submit" size="sm" disabled={isPending}>
            Add
          </Button>
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
        </div>
      </form>
    </Form>
  );
}

interface AddTimeFormProps {
  projectId: string;
  onClose: () => void;
}
