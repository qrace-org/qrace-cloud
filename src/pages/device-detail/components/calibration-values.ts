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


import type { Device, Measurement, Qubit } from "@/lib/api/devices";

const MAX_DIGITS = 4;
/** The units that are easier to read than those that a chip gives, and what a value is multiplied by. */
const UNITS: Record<string, [unit: string, factor: number]> = {
  Hz: ["GHz", 1e-9],
  s: ["µs", 1e6],
};

/** What the pages show of a qubit, by the names that a calibration has for it. */
export const PROPERTIES = {
  t1_decoherence: "T1",
  t2_decoherence: "T2",
  frequency: "Frequency",
  anharmonicity: "Anharmonicity",
  readout_assignment_error: "Readout error",
};

export type Property = keyof typeof PROPERTIES;

/** What was measured of one qubit. */
export interface Point {
  /** As circuits count the qubits. */
  index: number;
  /** As the chip names it. */
  name: string;
  value?: number;
  unit: string;
  date?: string | null;
}

/**
 * Puts what a calibration found of the qubits in the order in which circuits count them. It may have another order, and
 * qubits that the chip does not offer.
 */
export function orderQubits(
  { number_of_qubits, qubit_ids = [] }: Device,
  qubits: Qubit[],
): Qubit[] {
  return Array.from({ length: number_of_qubits }, (_, index) => {
    const name = qubit_ids[index];
    const measured = name && qubits.find((qubit) => qubit.name === name);
    return measured || { name: name ?? "" };
  });
}

/** Finds what was measured of each qubit, in the units to show. */
export function getPoints(qubits: Qubit[], property: Property): Point[] {
  return qubits.map((qubit, index) => {
    const measurement = qubit[property] as Measurement | null | undefined;
    const point = { index, name: String(qubit.name ?? ""), unit: "" };
    if (typeof measurement?.value !== "number") return point;

    const { value, date } = measurement;
    const [unit, factor] = UNITS[measurement.unit] ?? [measurement.unit, 1];
    return { ...point, value: value * factor, unit, date };
  });
}

/** Finds the properties that were measured of at least one qubit. */
export function getMeasuredProperties(qubits: Qubit[]): Property[] {
  const properties = Object.keys(PROPERTIES) as Property[];
  return properties.filter((property) => getValues(qubits, property).length);
}

/** Calculates the median of what was measured, with its unit, or nothing if it was not. */
export function calculateMedian(
  qubits: Qubit[],
  property: Property,
): Pick<Point, "value" | "unit"> | undefined {
  const measured = getPoints(qubits, property).find(
    ({ value }) => value !== undefined,
  );
  if (!measured) return undefined;
  const values = getValues(qubits, property).sort((a, b) => a - b);

  const middle = values.length / 2;
  const value =
    (values[Math.ceil(middle) - 1] + values[Math.floor(middle)]) / 2;
  return { value, unit: measured.unit };
}

/** Writes a value with its unit, as "4.512 GHz". */
export function formatValue({ value, unit }: Pick<Point, "value" | "unit">) {
  if (value === undefined) return "Not measured";
  return `${formatNumber(value)} ${unit}`.trimEnd();
}

export function formatNumber(value: number): string {
  return value.toLocaleString("en", { maximumSignificantDigits: MAX_DIGITS });
}

function getValues(qubits: Qubit[], property: Property): number[] {
  return getPoints(qubits, property).flatMap(({ value }) => value ?? []);
}
