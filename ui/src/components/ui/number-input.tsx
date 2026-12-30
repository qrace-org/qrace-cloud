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


import { type ComponentProps, forwardRef } from "react";
import { Input } from "@/components/ui/input";

/** A field of a form for a number, with its unit at the end. */
export const NumberInput = forwardRef<HTMLInputElement, Props>(
  function NumberInput({ unit, ...props }, ref) {
    return (
      <div className="relative">
        <Input ref={ref} type="number" step="any" className="pr-12" {...props} />
        <span
          aria-hidden
          className="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-muted-foreground"
        >
          {unit}
        </span>
      </div>
    );
  },
);

interface Props extends Omit<ComponentProps<typeof Input>, "type"> {
  /** As "min". A screen reader needs it in the `aria-label`. */
  unit: string;
}
