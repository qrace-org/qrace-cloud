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


import type { ReactElement } from "react";
import type {
  Control,
  ControllerRenderProps,
  FieldPath,
  FieldValues,
} from "react-hook-form";
import {
  FormControl,
  FormDescription,
  FormField,
  FormItem,
  FormLabel,
  FormMessage,
} from "@/components/ui/form";

/** One field of a form, with its label above, and below it a hint and what is wrong with it. */
export function FormRow<
  Values extends FieldValues,
  Name extends FieldPath<Values>,
  Checked,
>({ control, name, label, hint, children }: Props<Values, Name, Checked>) {
  return (
    <FormField
      control={control}
      name={name}
      render={({ field }) => (
        <FormItem>
          <FormLabel>{label}</FormLabel>
          <FormControl>{children(field)}</FormControl>
          {hint && <FormDescription>{hint}</FormDescription>}
          <FormMessage />
        </FormItem>
      )}
    />
  );
}

interface Props<
  Values extends FieldValues,
  Name extends FieldPath<Values>,
  Checked,
> {
  control: Control<Values, unknown, Checked>;
  name: Name;
  label: string;
  hint?: string;
  /** Makes what one types in or chooses from. */
  children: (field: ControllerRenderProps<Values, Name>) => ReactElement;
}
