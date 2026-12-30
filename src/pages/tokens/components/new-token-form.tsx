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
import { DateTime } from "luxon";
import { useForm } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { SelectInput } from "@/components/ui/select-input";
import { useCurrentProject } from "@/hooks/use-current-project";
import type { NewToken } from "@/lib/api/tokens";
import { z } from "@/lib/zod";

const DEFAULT_DAYS = 30;
const NO_PROJECT = "none";
const SCHEMA = z.object({
  title: z.string().trim().min(1, "Required"),
  project: z.string(),
  expiry: z.string().transform((day, context) => {
    const days = countDaysUntil(day);
    if (days >= 1) return days;
    const message = day ? "Must be in the future" : "Required";
    context.addIssue({ code: "custom", message });
    return z.NEVER;
  }),
});

/** Asks for the name of a token, its project and the day until which it is valid. */
export function NewTokenForm({ onSubmit, isPending, error }: Props) {
  const { project, projects } = useCurrentProject();
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: {
      title: "",
      project: project?.id ?? NO_PROJECT,
      expiry: DateTime.now().plus({ days: DEFAULT_DAYS }).toISODate(),
    },
  });
  const options = projects.map(({ id, name }) => ({ value: id, text: name }));

  function handleSubmit({ title, project, expiry }: z.output<typeof SCHEMA>) {
    const project_id = project === NO_PROJECT ? null : project;
    onSubmit({ title, project_id, days: expiry });
  }

  return (
    <Form {...form}>
      <form onSubmit={form.handleSubmit(handleSubmit)} className="grid gap-6">
        <FormRow control={form.control} name="title" label="Name">
          {(field) => <Input {...field} maxLength={100} />}
        </FormRow>
        <FormRow
          control={form.control}
          name="project"
          label="Project"
          info="Its jobs use the time of this project. Without one, it cannot run jobs."
        >
          {(field) => (
            <SelectInput
              {...field}
              options={[...options, { value: NO_PROJECT, text: "None" }]}
            />
          )}
        </FormRow>
        <FormRow control={form.control} name="expiry" label="Expiry">
          {(field) => <Input {...field} type="date" />}
        </FormRow>
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Create
        </Button>
      </form>
    </Form>
  );
}

interface Props {
  onSubmit: (token: NewToken) => void;
  isPending: boolean;
  /** Why the last try failed. */
  error: Error | null;
}

/** Counts the days from today to another, given as "2027-01-29". */
function countDaysUntil(day: string): number {
  return DateTime.fromISO(day).diff(DateTime.now().startOf("day"), "days").days;
}
