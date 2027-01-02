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
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { passphraseQuery, sendPassphrase } from "@/lib/api/passphrase";
import { z } from "@/lib/zod";

const SCHEMA = z.object({ passphrase: z.string().min(1, "Required") });

/** Takes one's passphrase, which opens all of one's encrypted projects in this browser. */
export function UnlockForm() {
  const queryClient = useQueryClient();
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: { passphrase: "" },
  });
  const { mutate, isPending, error } = useMutation({
    mutationFn: ({ passphrase }: z.infer<typeof SCHEMA>) =>
      sendPassphrase(passphrase),
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: ["encryption"] }),
        // those of encrypted projects have their names and results now
        queryClient.invalidateQueries({ queryKey: ["jobs"] }),
        queryClient.invalidateQueries(passphraseQuery),
      ]),
    // what one has typed is not to stay in memory
    gcTime: 0,
    networkMode: "always",
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((input) => mutate(input))}
        className="grid gap-4"
      >
        <FormRow control={form.control} name="passphrase" label="Passphrase">
          {(field) => (
            <Input {...field} type="password" autoComplete="current-password" />
          )}
        </FormRow>
        <ErrorText error={error} />
        <Button type="submit" disabled={isPending}>
          Unlock
        </Button>
      </form>
    </Form>
  );
}
