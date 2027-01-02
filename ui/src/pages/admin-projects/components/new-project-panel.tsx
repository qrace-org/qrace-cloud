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
import { Plus } from "lucide-react";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { NumberInput } from "@/components/ui/number-input";
import {
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@/components/ui/sheet";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { UserEmailInput } from "@/components/ui/user-email-input";
import { meQuery } from "@/lib/api/auth";
import {
  createProject,
  MAX_DESCRIPTION,
  MAX_NAME,
  projectsQuery,
} from "@/lib/api/projects";
import { EXPLANATIONS } from "@/lib/explanations";
import { z } from "@/lib/zod";

const REQUIRED_TEXT = z.string().trim().min(1, "Required");
const SCHEMA = z.object({
  name: REQUIRED_TEXT,
  description: z.string(),
  owner: REQUIRED_TEXT,
  isEncrypted: z.boolean(),
  minutes: z.coerce.number<number>("Required").min(0, "Must be 0 or more"),
});

/** The button to make a project, and the panel that it opens. */
export function NewProjectPanel() {
  const [isOpen, setIsOpen] = useState(false);

  return (
    <Sheet open={isOpen} onOpenChange={setIsOpen}>
      <SheetTrigger asChild>
        <Button>
          <Plus className="mr-2 h-4 w-4" />
          New project
        </Button>
      </SheetTrigger>
      <SheetContent
        aria-describedby={undefined}
        className="overflow-y-auto sm:max-w-md"
      >
        <SheetTitle className="mb-6">New project</SheetTitle>
        <NewProjectForm onCreated={() => setIsOpen(false)} />
      </SheetContent>
    </Sheet>
  );
}

function NewProjectForm({ onCreated }: { onCreated: () => void }) {
  const queryClient = useQueryClient();
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: {
      name: "",
      description: "",
      owner: "",
      isEncrypted: false,
      minutes: 0,
    },
  });
  const { data: me } = useQuery(meQuery);
  // only the owner of a project turns its encryption on
  const isMine = !!me && form.watch("owner").trim() === me.email;
  const { mutate, isPending, error } = useMutation({
    mutationFn: ({ name, description, owner, isEncrypted, minutes }: Values) =>
      createProject({
        name,
        description,
        owner_email: owner,
        qpu_seconds: minutes * 60,
        is_encrypted: isMine && isEncrypted,
      }),
    onSuccess: async () => {
      await queryClient.invalidateQueries(projectsQuery);
      onCreated();
    },
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((values) => mutate(values))}
        className="grid gap-6"
      >
        <FormRow control={form.control} name="name" label="Name">
          {(field) => <Input {...field} maxLength={MAX_NAME} />}
        </FormRow>
        <FormRow control={form.control} name="description" label="Description">
          {(field) => (
            <Textarea
              {...field}
              maxLength={MAX_DESCRIPTION}
              placeholder="Optional"
            />
          )}
        </FormRow>
        <FormRow
          control={form.control}
          name="owner"
          label="Owner"
          info="They must have signed in once"
        >
          {(field) => <UserEmailInput {...field} placeholder="Email" />}
        </FormRow>
        {isMine && (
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
        )}
        <FormRow control={form.control} name="minutes" label="Time">
          {(field) => (
            <NumberInput
              {...field}
              unit="min"
              aria-label="Time in minutes"
              min={0}
            />
          )}
        </FormRow>
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Create
        </Button>
      </form>
    </Form>
  );
}

type Values = z.output<typeof SCHEMA>;
