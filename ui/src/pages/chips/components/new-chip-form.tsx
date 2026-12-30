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
import { useForm } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { z } from "@/lib/zod";

const SCHEMA = z.object({
  name: z
    .string()
    .trim()
    .min(1, "Required")
    .regex(/^[\w-]*$/, "Only A-Z, a-z, 0-9, - and _"),
});

/** Asks for the name of a chip. */
export function NewChipForm({ onSubmit, isPending, error }: Props) {
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: { name: "" },
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit(({ name }) => onSubmit(name))}
        className="grid gap-6"
      >
        <FormRow
          control={form.control}
          name="name"
          label="Name"
          info="It cannot be changed later"
        >
          {(field) => <Input {...field} maxLength={64} />}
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
  onSubmit: (name: string) => void;
  isPending: boolean;
  /** Why the last try failed. */
  error: Error | null;
}
