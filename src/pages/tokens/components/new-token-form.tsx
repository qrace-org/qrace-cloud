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
  title: z.string().trim().min(1, "Say what the token is for."),
  project: z.string(),
  days: z.coerce
    .number<number>("Give a number of days.")
    .int("Give whole days.")
    .min(1, "A token is valid for at least a day."),
});

/** Asks what a token is for, and how long it is to be valid. */
export function NewTokenForm({ onSubmit, isPending, error }: Props) {
  const { project, projects } = useCurrentProject();
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: {
      title: "",
      project: project?.id ?? NO_PROJECT,
      days: DEFAULT_DAYS,
    },
  });
  const [chosen, days] = form.watch(["project", "days"]);
  const options = projects.map(({ id, name }) => ({ value: id, text: name }));

  function handleSubmit({ title, project, days }: z.output<typeof SCHEMA>) {
    const project_id = project === NO_PROJECT ? null : project;
    onSubmit({ title, project_id, days });
  }

  return (
    <Form {...form}>
      <form onSubmit={form.handleSubmit(handleSubmit)} className="grid gap-6">
        <FormRow control={form.control} name="title" label="What is it for?">
          {(field) => (
            <Input {...field} placeholder="My laptop" maxLength={100} />
          )}
        </FormRow>
        <FormRow
          control={form.control}
          name="project"
          label="Project"
          hint={
            chosen === NO_PROJECT
              ? "It does all that you may do yourself, but runs no jobs."
              : "Its jobs take their time from this project."
          }
        >
          {(field) => (
            <SelectInput
              {...field}
              options={[...options, { value: NO_PROJECT, text: "No project" }]}
            />
          )}
        </FormRow>
        <FormRow
          control={form.control}
          name="days"
          label="Days that it is valid"
          hint={formatEnd(days)}
        >
          {(field) => <Input {...field} type="number" min={1} />}
        </FormRow>
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Make token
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

function formatEnd(days: number): string | undefined {
  const end = DateTime.now().plus({ days: Number(days) });
  if (!end.isValid) return undefined;
  return `Until ${end.toLocaleString(DateTime.DATE_MED)}.`;
}
