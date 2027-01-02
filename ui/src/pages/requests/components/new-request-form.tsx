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
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { ChipName } from "@/components/chip-name";
import { ProjectName } from "@/components/project-name";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { NumberInput } from "@/components/ui/number-input";
import { SelectInput } from "@/components/ui/select-input";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { useCurrentProject } from "@/hooks/use-current-project";
import {
  createRequest,
  type NewRequest,
  requestsQuery,
} from "@/lib/api/requests";
import { isMissing } from "@/lib/api/client";
import { calibrationChipsQuery } from "@/lib/api/devices";
import { getProjectNameQuery } from "@/lib/api/projects";
import { MEBIBYTE } from "@/lib/units";
import { EXPLANATIONS } from "@/lib/explanations";
import { FORM_WISHES, type FormWishKind } from "@/lib/wishes";
import { z } from "@/lib/zod";

const MAX_NAME = 100;
const MAX_TEXT = 2000;
const NOT_FOUND = new Error("Project not found");
const KINDS = Object.entries(FORM_WISHES).map(([value, text]) => ({
  value,
  text,
}));
const MINUTES = z.coerce
  .number<number>("Required")
  .positive("Must be more than 0");
const MEBIBYTES = z.coerce
  .number<number>("Required")
  .int("Must be a whole number")
  .positive("Must be more than 0");
const TEXT = z.string().trim().min(1, "Required");
const CHOICE = z.string().min(1, "Required");
const SCHEMA = z.discriminatedUnion("kind", [
  z.object({
    kind: z.literal("time"),
    project: CHOICE,
    minutes: MINUTES,
    reason: TEXT,
  }),
  z.object({
    kind: z.literal("new-project"),
    name: TEXT,
    description: z.string(),
    isEncrypted: z.boolean(),
    minutes: MINUTES,
    reason: TEXT,
  }),
  z.object({
    kind: z.literal("membership"),
    projectId: TEXT,
    reason: TEXT,
  }),
  z.object({
    kind: z.literal("storage"),
    project: CHOICE,
    mebibytes: MEBIBYTES,
    reason: TEXT,
  }),
  z.object({ kind: z.literal("pulses"), project: CHOICE, reason: TEXT }),
  z.object({ kind: z.literal("calibration"), chip: CHOICE, reason: TEXT }),
]);

/** Asks for one of the things that people can ask for, each with the fields that it needs. */
export function NewRequestForm({ kind: firstKind, projectId, onSent }: Props) {
  const queryClient = useQueryClient();
  const { project, projects } = useCurrentProject();
  const { data: chips = [] } = useQuery(calibrationChipsQuery);
  const isMine = projects.some(({ id }) => id === projectId);
  // another project in its place would get what was meant for this one
  const isLost = !!projectId && !isMine && firstKind !== "membership";
  const isInvited = !!projectId && firstKind === "membership";
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: {
      kind: firstKind,
      project: isMine ? projectId : isLost ? "" : (project?.id ?? ""),
      chip: "",
      projectId: isMine && !isInvited ? "" : (projectId ?? ""),
      name: "",
      description: "",
      isEncrypted: false,
      minutes: 60,
      mebibytes: 20,
      reason: "",
    },
  });
  const invite = useQuery({
    ...getProjectNameQuery(projectId ?? ""),
    enabled: isInvited,
  });
  const [kind, chosen] = form.watch(["kind", "project"]);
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
          label="Type"
          info={kind === "pulses" ? EXPLANATIONS.pulses : undefined}
        >
          {(field) => (
            <SelectInput
              {...field}
              options={KINDS.filter(
                ({ value }) => value !== "calibration" || chips.length > 0,
              )}
            />
          )}
        </FormRow>
        {(kind === "time" || kind === "storage" || kind === "pulses") && (
          <div className="grid gap-2">
            <FormRow control={form.control} name="project" label="Project">
              {(field) => (
                <SelectInput
                  {...field}
                  placeholder="Select…"
                  options={projects.map((project) => ({
                    value: project.id,
                    text: <ProjectName project={project} />,
                  }))}
                />
              )}
            </FormRow>
            {isLost && !chosen && <ErrorText error={NOT_FOUND} />}
          </div>
        )}
        {kind === "calibration" && (
          <FormRow control={form.control} name="chip" label="Chip">
            {(field) => (
              <SelectInput
                {...field}
                placeholder="Select…"
                options={chips.map(({ name, twin_of }) => ({
                  value: name,
                  text: <ChipName name={name} twinOf={twin_of} />,
                }))}
              />
            )}
          </FormRow>
        )}
        {kind === "membership" && invite.data && (
          <Label className="grid gap-2">
            Project
            <Input readOnly value={invite.data} />
          </Label>
        )}
        {kind === "membership" && !invite.data && !invite.isLoading && (
          <div className="grid gap-2">
            <FormRow
              control={form.control}
              name="projectId"
              label="Project ID"
              info="The last part of an invite"
            >
              {(field) => <Input {...field} />}
            </FormRow>
            <ErrorText
              error={isMissing(invite.error) ? NOT_FOUND : invite.error}
            />
          </div>
        )}
        {kind === "new-project" && (
          <>
            <FormRow control={form.control} name="name" label="Name">
              {(field) => <Input {...field} maxLength={MAX_NAME} />}
            </FormRow>
            <FormRow
              control={form.control}
              name="description"
              label="Description"
            >
              {(field) => (
                <Textarea
                  {...field}
                  maxLength={MAX_TEXT}
                  placeholder="Optional"
                />
              )}
            </FormRow>
            <FormRow
              control={form.control}
              name="isEncrypted"
              label="Encryption"
              info={EXPLANATIONS.encryption}
            >
              {({ value, onChange, ...field }) => (
                <Switch {...field} checked={value} onCheckedChange={onChange} />
              )}
            </FormRow>
          </>
        )}
        {(kind === "time" || kind === "new-project") && (
          <FormRow control={form.control} name="minutes" label="Amount">
            {(field) => (
              <NumberInput
                {...field}
                unit="min"
                aria-label="Amount in minutes"
                min={0}
              />
            )}
          </FormRow>
        )}
        {kind === "storage" && (
          <FormRow control={form.control} name="mebibytes" label="Amount">
            {(field) => (
              <NumberInput
                {...field}
                unit="MiB"
                aria-label="Amount in MiB"
                min={1}
              />
            )}
          </FormRow>
        )}
        <FormRow control={form.control} name="reason" label="Reason">
          {(field) => <Textarea {...field} maxLength={MAX_TEXT} />}
        </FormRow>
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Submit
        </Button>
      </form>
    </Form>
  );
}

interface Props {
  /** What to ask for at first. */
  kind: FormWishKind;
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
    case "storage": {
      const { project, mebibytes } = values;
      const wish = { kind, project_id: project, bytes: mebibytes * MEBIBYTE };
      return { reason, wish };
    }
    case "new-project": {
      const { name, description, minutes, isEncrypted } = values;
      const wish = {
        kind,
        name,
        description,
        qpu_seconds: minutes * 60,
        is_encrypted: isEncrypted,
      };
      return { reason, wish };
    }
    case "membership":
      return { reason, wish: { kind, project_id: values.projectId } };
    case "pulses":
      return { reason, wish: { kind, project_id: values.project } };
    case "calibration":
      return { reason, wish: { kind, device: values.chip } };
  }
}
