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


import type { ReactElement, ReactNode } from "react";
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
import { InfoTooltip } from "@/components/ui/info-tooltip";

/** One field of a form, with its label above, and below it what is wrong with it. */
export function FormRow<
  Values extends FieldValues,
  Name extends FieldPath<Values>,
  Checked,
>({ control, name, label, info, hint, children }: Props<Values, Name, Checked>) {
  return (
    <FormField
      control={control}
      name={name}
      render={({ field }) => (
        <FormItem>
          <div className="flex items-center gap-1.5">
            <FormLabel>{label}</FormLabel>
            {info && <InfoTooltip label={label}>{info}</InfoTooltip>}
          </div>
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
  /** What someone could not know of it, for a tooltip beside the label. */
  info?: ReactNode;
  hint?: string;
  /** Makes what one types in or chooses from. */
  children: (field: ControllerRenderProps<Values, Name>) => ReactElement;
}
