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


import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { PROPERTIES, type Property } from "./calibration-values";

/** Chooses what to show of the qubits. */
export function PropSelector({ properties, value, onValueChange }: Props) {
  return (
    <Select value={value} onValueChange={onValueChange}>
      <SelectTrigger aria-label="Property" className="w-fit gap-2">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {properties.map((property) => (
          <SelectItem value={property} key={property}>
            {PROPERTIES[property]}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

interface Props {
  properties: Property[];
  value: Property;
  onValueChange: (value: Property) => void;
}
