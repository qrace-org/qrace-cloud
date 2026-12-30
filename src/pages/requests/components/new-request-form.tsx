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
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { SelectInput } from "@/components/ui/select-input";
import { Textarea } from "@/components/ui/textarea";
import { useCurrentProject } from "@/hooks/use-current-project";
import {
  createRequest,
  type NewRequest,
  requestsQuery,
  type WishKind,
} from "@/lib/api/requests";
import { EXPLANATIONS } from "@/lib/explanations";
import { formatSeconds } from "@/lib/time";
import { WISHES } from "@/lib/wishes";
import { z } from "@/lib/zod";

const MAX_NAME = 100;
const MAX_TEXT = 2000;
const KINDS = Object.entries(WISHES).map(([value, text]) => ({ value, text }));
const MINUTES = z.coerce
  .number<number>("Give a number of minutes.")
  .positive("Ask for more than none.");
const REASON = z.string().trim().min(1, "Say why.");
const PROJECT = z.string().min(1, "Choose a project.");
const SCHEMA = z.discriminatedUnion("kind", [
  z.object({
    kind: z.literal("time"),
    project: PROJECT,
    minutes: MINUTES,
    reason: REASON,
  }),
  z.object({
    kind: z.literal("new-project"),
    name: z.string().trim().min(1, "Give the project a name."),
    description: z.string(),
    minutes: MINUTES,
    reason: REASON,
  }),
  z.object({
    kind: z.literal("membership"),
    projectId: z.string().trim().min(1, "Give the id of the project."),
    reason: REASON,
  }),
  z.object({ kind: z.literal("pulses"), project: PROJECT, reason: REASON }),
]);

/** Asks for one of the things that people can ask for, each with the fields that it needs. */
export function NewRequestForm({ kind: firstKind, projectId, onSent }: Props) {
  const queryClient = useQueryClient();
  const { project, projects } = useCurrentProject();
  const isMine = projects.some(({ id }) => id === projectId);
  // another project in its place would get what was meant for this one
  const isLost = !!projectId && !isMine && firstKind !== "membership";
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: {
      kind: firstKind,
      project: isMine ? projectId : isLost ? "" : (project?.id ?? ""),
      projectId: isMine ? "" : (projectId ?? ""),
      name: "",
      description: "",
      minutes: 60,
      reason: "",
    },
  });
  const [kind, minutes] = form.watch(["kind", "minutes"]);
  const { mutate, isPending, error } = useMutation({
    mutationFn: (values: Values) => createRequest(makeRequest(values)),
    onSuccess: async () => {
      await queryClient.invalidateQueries(requestsQuery);
      onSent();
    },
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((values) => mutate(values))}
        className="grid gap-6"
      >
        <FormRow
          control={form.control}
          name="kind"
          label="What do you need?"
          hint={kind === "pulses" ? EXPLANATIONS.pulses : undefined}
        >
          {(field) => <SelectInput {...field} options={KINDS} />}
        </FormRow>
        {(kind === "time" || kind === "pulses") && (
          <FormRow
            control={form.control}
            name="project"
            label="Project"
            hint={
              isLost
                ? "The one that this link is for is not active, or you are not in it."
                : undefined
            }
          >
            {(field) => (
              <SelectInput
                {...field}
                placeholder="Choose a project"
                options={projects.map(({ id, name }) => ({
                  value: id,
                  text: name,
                }))}
              />
            )}
          </FormRow>
        )}
        {kind === "membership" && (
          <FormRow
            control={form.control}
            name="projectId"
            label="Id of the project"
            hint={
              projectId
                ? "It is from the link. If you do not know which project it is, ask whoever sent you the link."
                : "Someone in the project can send you a link that has it."
            }
          >
            {(field) => <Input {...field} />}
          </FormRow>
        )}
        {kind === "new-project" && (
          <>
            <FormRow control={form.control} name="name" label="Name">
              {(field) => <Input {...field} maxLength={MAX_NAME} />}
            </FormRow>
            <FormRow
              control={form.control}
              name="description"
              label="What it is about"
            >
              {(field) => <Textarea {...field} maxLength={MAX_TEXT} />}
            </FormRow>
          </>
        )}
        {(kind === "time" || kind === "new-project") && (
          <FormRow
            control={form.control}
            name="minutes"
            label="Minutes on the chips"
            hint={
              minutes >= 60 ? `That is ${formatSeconds(minutes * 60)}.` : undefined
            }
          >
            {(field) => <Input {...field} type="number" min={0} step="any" />}
          </FormRow>
        )}
        <FormRow
          control={form.control}
          name="reason"
          label="Why?"
          hint={
            kind === "membership"
              ? "The owner of the project reads this and decides."
              : "An administrator reads this and decides."
          }
        >
          {(field) => <Textarea {...field} maxLength={MAX_TEXT} />}
        </FormRow>
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Send request
        </Button>
      </form>
    </Form>
  );
}

interface Props {
  /** What to ask for at first. */
  kind: WishKind;
  /** The project to ask it for, or to ask for a place in. */
  projectId?: string;
  onSent: () => void;
}

type Values = z.output<typeof SCHEMA>;

function makeRequest(values: Values): NewRequest {
  const { kind, reason } = values;
  switch (kind) {
    case "time": {
      const { project, minutes } = values;
      const wish = { kind, project_id: project, qpu_seconds: minutes * 60 };
      return { reason, wish };
    }
    case "new-project": {
      const { name, description, minutes } = values;
      const wish = { kind, name, description, qpu_seconds: minutes * 60 };
      return { reason, wish };
    }
    case "membership":
      return { reason, wish: { kind, project_id: values.projectId } };
    case "pulses":
      return { reason, wish: { kind, project_id: values.project } };
  }
}
