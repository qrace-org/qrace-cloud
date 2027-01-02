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
import { useMutation } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useForm } from "react-hook-form";
import { Button } from "@/components/ui/button";
import { DetailItem } from "@/components/ui/detail-item";
import { ErrorText } from "@/components/ui/error-text";
import { Form } from "@/components/ui/form";
import { FormRow } from "@/components/ui/form-row";
import { NumberInput } from "@/components/ui/number-input";
import { z } from "@/lib/zod";

const SCHEMA = z.object({
  amount: z.coerce
    .number<number>("Required")
    .refine((amount) => amount !== 0, "Must not be 0"),
});

/** The line that says how much of something a project has, with a field to add to it. */
export function AmountItem({ label, text, ...form }: Props) {
  const button = useRef<HTMLButtonElement>(null);
  const [isAdding, setIsAdding] = useState(false);

  function handleClose() {
    setIsAdding(false);
    button.current?.focus();
  }

  return (
    <>
      <DetailItem label={label}>
        {text}
        <button
          ref={button}
          type="button"
          aria-label={`Add ${label.toLowerCase()}`}
          aria-expanded={isAdding}
          className="ml-3 rounded-sm text-primary underline-offset-4 hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          onClick={() => setIsAdding(!isAdding)}
        >
          Add
        </button>
      </DetailItem>
      {isAdding && (
        <div>
          <AddForm {...form} onClose={handleClose} />
        </div>
      )}
    </>
  );
}

interface Props extends Omit<AddFormProps, "onClose"> {
  label: string;
  /** How much there is. */
  text: string;
}

function AddForm({ unit, unitName, start, onAdd, onClose }: AddFormProps) {
  const form = useForm({
    resolver: zodResolver(SCHEMA),
    defaultValues: { amount: start },
  });
  const { mutate, isPending, error } = useMutation({
    mutationFn: ({ amount }: z.output<typeof SCHEMA>) => onAdd(amount),
    onSuccess: onClose,
  });

  return (
    <Form {...form}>
      <form
        onSubmit={form.handleSubmit((values) => mutate(values))}
        className="grid gap-4"
      >
        <FormRow
          control={form.control}
          name="amount"
          label="Amount"
          info="A negative amount is taken away"
        >
          {(field) => (
            <NumberInput
              {...field}
              unit={unit}
              aria-label={`Amount in ${unitName}`}
              autoFocus
            />
          )}
        </FormRow>
        <ErrorText error={error} />
        <div className="flex gap-3">
          <Button type="submit" size="sm" disabled={isPending}>
            Add
          </Button>
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
        </div>
      </form>
    </Form>
  );
}

interface AddFormProps {
  /** As it is written beside the field, and in full. */
  unit: string;
  unitName: string;
  /** What is in the field at first. */
  start: number;
  onAdd: (amount: number) => Promise<void>;
  onClose: () => void;
}
