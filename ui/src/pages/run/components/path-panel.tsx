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
import { Sheet, SheetContent, SheetTitle } from "@/components/ui/sheet";
import { z } from "@/lib/zod";

const SCHEMA = z.object({ path: z.string().trim().min(1, "Required") });
// that of the cloud
const MAX_LENGTH = 200;

/** The panel that asks for the path of a file or a folder. */
export function PathPanel({
  title,
  confirmText,
  start,
  onSubmit,
  isPending,
  error,
  onClose,
}: Props) {
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: { path: start },
  });

  return (
    <Sheet open onOpenChange={onClose}>
      <SheetContent
        aria-describedby={undefined}
        className="w-full space-y-6 overflow-y-auto sm:max-w-md"
      >
        <SheetTitle className="leading-snug [overflow-wrap:anywhere]">
          {title}
        </SheetTitle>
        <Form {...form}>
          <form
            onSubmit={form.handleSubmit(({ path }) => onSubmit(path))}
            className="grid gap-6"
          >
            <FormRow
              control={form.control}
              name="path"
              label="Name"
              info="A / puts it into a folder, as in pairs/bell"
            >
              {(field) => (
                <Input {...field} maxLength={MAX_LENGTH} autoComplete="off" />
              )}
            </FormRow>
            <ErrorText error={error} />
            <Button type="submit" disabled={isPending}>
              {confirmText}
            </Button>
          </form>
        </Form>
      </SheetContent>
    </Sheet>
  );
}

interface Props {
  title: string;
  confirmText: string;
  /** What is there to begin with. */
  start: string;
  onSubmit: (path: string) => void;
  isPending: boolean;
  error: Error | null;
  onClose: () => void;
}
