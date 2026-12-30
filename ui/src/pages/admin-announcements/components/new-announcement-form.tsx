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
import { DateTime } from "luxon";
import { useForm } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { SelectInput } from "@/components/ui/select-input";
import { Textarea } from "@/components/ui/textarea";
import { createAnnouncement, noticesQuery } from "@/lib/api/notices";
import { formatInputTime } from "@/lib/time";
import {
  ANNOUNCEMENT_SCHEMA,
  type AnnouncementInput,
  type AnnouncementValues,
  makeAnnouncement,
} from "./announcement-schema";
import { EmailRows } from "./email-rows";
import { SEVERITIES } from "./severities";

const MAX_TITLE = 200;
const MAX_MESSAGE = 5000;
const DEFAULT_HOURS = 1;
const SEVERITY_OPTIONS = Object.entries(SEVERITIES).map(
  ([value, { text }]) => ({
    value,
    text,
  }),
);
const AUDIENCE_OPTIONS = [
  { value: "everyone", text: "Everyone" },
  { value: "selected", text: "Selected users" },
];

/** Asks for what to announce, to whom and for how long. */
export function NewAnnouncementForm({ onPublished }: Props) {
  const queryClient = useQueryClient();
  const now = DateTime.now();
  const form = useForm<AnnouncementInput, unknown, AnnouncementValues>({
    resolver: zodResolver(ANNOUNCEMENT_SCHEMA),
    defaultValues: {
      title: "",
      message: "",
      severity: "info",
      audience: "everyone",
      emails: [{ email: "" }],
      start: formatInputTime(now),
      end: formatInputTime(now.plus({ hours: DEFAULT_HOURS })),
    },
  });
  const { mutate, isPending, error } = useMutation({
    mutationFn: (values: AnnouncementValues) =>
      createAnnouncement(makeAnnouncement(values)),
    onSuccess: async () => {
      await queryClient.invalidateQueries(noticesQuery);
      onPublished();
    },
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((values) => mutate(values))}
        className="grid gap-6"
      >
        <FormRow control={form.control} name="title" label="Title">
          {(field) => <Input {...field} maxLength={MAX_TITLE} />}
        </FormRow>
        <FormRow control={form.control} name="message" label="Message">
          {(field) => <Textarea {...field} rows={4} maxLength={MAX_MESSAGE} />}
        </FormRow>
        <FormRow control={form.control} name="severity" label="Severity">
          {(field) => <SelectInput {...field} options={SEVERITY_OPTIONS} />}
        </FormRow>
        <FormRow
          control={form.control}
          name="audience"
          label="Audience"
          info="Selected users get it by email too"
        >
          {(field) => <SelectInput {...field} options={AUDIENCE_OPTIONS} />}
        </FormRow>
        {form.watch("audience") === "selected" && (
          <EmailRows control={form.control} />
        )}
        <FormRow control={form.control} name="start" label="Start">
          {(field) => <Input {...field} type="datetime-local" />}
        </FormRow>
        <FormRow
          control={form.control}
          name="end"
          label="End"
          info="Without one, it stays until it is deleted"
        >
          {(field) => <Input {...field} type="datetime-local" />}
        </FormRow>
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Publish
        </Button>
      </form>
    </Form>
  );
}

interface Props {
  onPublished: () => void;
}
