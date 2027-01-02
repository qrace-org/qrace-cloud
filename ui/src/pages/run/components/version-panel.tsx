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

import { useForm } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { Input } from "@/components/ui/input";
import { Sheet, SheetContent, SheetTitle } from "@/components/ui/sheet";

const MAX_LENGTH = 200;

/** The panel that asks what a new version is about. It may be left empty. */
export function VersionPanel({ onSubmit, isPending, error, onClose }: Props) {
  const form = useForm({ defaultValues: { message: "" } });

  return (
    <Sheet open onOpenChange={onClose}>
      <SheetContent
        aria-describedby={undefined}
        className="w-full space-y-6 overflow-y-auto sm:max-w-md"
      >
        <SheetTitle>Save version</SheetTitle>
        <Form {...form}>
          <form
            onSubmit={form.handleSubmit(({ message }) => onSubmit(message))}
            className="grid gap-6"
          >
            <FormRow control={form.control} name="message" label="Message">
              {(field) => (
                <Input {...field} maxLength={MAX_LENGTH} autoComplete="off" />
              )}
            </FormRow>
            <ErrorText error={error} />
            <Button type="submit" disabled={isPending}>
              Save
            </Button>
          </form>
        </Form>
      </SheetContent>
    </Sheet>
  );
}

interface Props {
  onSubmit: (message: string) => void;
  isPending: boolean;
  error: Error | null;
  onClose: () => void;
}
