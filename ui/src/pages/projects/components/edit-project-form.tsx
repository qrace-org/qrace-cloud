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
import { useForm } from "react-hook-form";
import { ProjectName } from "@/components/project-name";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { RecordTitle } from "@/components/ui/record-title";
import { Textarea } from "@/components/ui/textarea";
import {
  MAX_DESCRIPTION,
  MAX_NAME,
  updateProject,
  type Project,
  projectsQuery,
} from "@/lib/api/projects";
import { z } from "@/lib/zod";

const SCHEMA = z.object({
  name: z.string().trim().min(1, "Required"),
  description: z.string(),
});

/** Changes the name and the description of a project. */
export function EditProjectForm({ project, onClose }: Props) {
  const queryClient = useQueryClient();
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: { name: project.name, description: project.description },
  });
  const { mutate, isPending, error } = useMutation({
    mutationFn: (values: z.output<typeof SCHEMA>) =>
      updateProject(project.id, values),
    onSuccess: async () => {
      await queryClient.invalidateQueries(projectsQuery);
      onClose();
    },
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((values) => mutate(values))}
        className="grid gap-6"
      >
        <RecordTitle kind="Project" name={<ProjectName project={project} />} />
        <FormRow control={form.control} name="name" label="Name">
          {(field) => <Input {...field} maxLength={MAX_NAME} autoFocus />}
        </FormRow>
        <FormRow control={form.control} name="description" label="Description">
          {(field) => (
            <Textarea
              {...field}
              rows={4}
              maxLength={MAX_DESCRIPTION}
              placeholder="Optional"
            />
          )}
        </FormRow>
        <ErrorText error={error} />
        <div className="flex gap-3">
          <Button type="submit" disabled={isPending}>
            Save
          </Button>
          <Button type="button" variant="outline" onClick={onClose}>
            Cancel
          </Button>
        </div>
      </form>
    </Form>
  );
}

interface Props {
  project: Project;
  onClose: () => void;
}
