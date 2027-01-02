// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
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

const MIN_LENGTH = 15;
const MAX_LENGTH = 1000;

/** Asks for a new passphrase, twice, for what proves that one may have it, or for both. */
export function PassphraseForm({
  proof,
  isNewAsked,
  submitText,
  onSubmit,
  isPending,
  error,
}: Props) {
  const schema = z
    .object({
      proof: proof ? z.string().min(1, "Required") : z.string(),
      passphrase: isNewAsked
        ? z.string().min(MIN_LENGTH, `Min ${MIN_LENGTH} characters`)
        : z.string(),
      repeated: z.string(),
    })
    .refine(({ passphrase, repeated }) => passphrase === repeated, {
      path: ["repeated"],
      message: "Not the same",
    });
  const form = useForm({
    resolver: zodResolver(schema),
    defaultValues: { proof: "", passphrase: "", repeated: "" },
  });

  return (
    <Form {...form}>
      <form onSubmit={form.handleSubmit(onSubmit)} className="grid gap-6">
        {proof && (
          <FormRow control={form.control} name="proof" label={proof}>
            {(field) =>
              proof === "Recovery code" ? (
                <Input {...field} autoComplete="off" spellCheck={false} />
              ) : (
                <Input
                  {...field}
                  type="password"
                  autoComplete="current-password"
                />
              )
            }
          </FormRow>
        )}
        {isNewAsked && (
          <>
            <FormRow
              control={form.control}
              name="passphrase"
              label="New passphrase"
              info="A few words that nobody guesses"
            >
              {(field) => (
                <Input
                  {...field}
                  type="password"
                  autoComplete="new-password"
                  maxLength={MAX_LENGTH}
                />
              )}
            </FormRow>
            <FormRow control={form.control} name="repeated" label="Repeat">
              {(field) => (
                <Input
                  {...field}
                  type="password"
                  autoComplete="new-password"
                  maxLength={MAX_LENGTH}
                />
              )}
            </FormRow>
          </>
        )}
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          {submitText}
        </Button>
      </form>
    </Form>
  );
}

/** What one has typed in. What was not asked for is empty. */
export interface PassphraseInput {
  proof: string;
  passphrase: string;
}

interface Props {
  /** What one proves it with, if that is asked for. */
  proof?: "Passphrase" | "Current passphrase" | "Recovery code";
  /** Whether it asks for a new passphrase. */
  isNewAsked: boolean;
  submitText: string;
  onSubmit: (input: PassphraseInput) => void;
  isPending: boolean;
  /** Why the last try failed. */
  error: Error | null;
}
