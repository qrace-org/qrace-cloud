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


import { CardTitle } from "@/components/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { PARAMETERS, type Parameter } from "./parameter-values";

/** The heading above what shows one parameter, which is also the menu to choose another if there are several. */
export function ParameterTitle({ parameters, value, onValueChange }: Props) {
  if (parameters.length === 1) {
    return <CardTitle>{PARAMETERS[value]}</CardTitle>;
  }
  return (
    <CardTitle aria-label={PARAMETERS[value]}>
      <Select value={value} onValueChange={onValueChange}>
        <SelectTrigger
          aria-label="Parameter"
          className="-mx-2 -my-1.5 h-7 w-fit gap-1.5 border-0 px-2 py-0 text-base shadow-none hover:bg-accent"
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {parameters.map((parameter) => (
            <SelectItem value={parameter} key={parameter}>
              {PARAMETERS[parameter]}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </CardTitle>
  );
}

interface Props {
  parameters: Parameter[];
  value: Parameter;
  onValueChange: (value: Parameter) => void;
}
