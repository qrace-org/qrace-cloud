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

const PREFIXES: [prefix: string, factor: number][] = [
  ["G", 1e9],
  ["M", 1e6],
  ["k", 1e3],
  ["", 1],
  ["m", 1e-3],
  ["µ", 1e-6],
  ["n", 1e-9],
];
/** The bytes in a mebibyte, the unit in which storage is asked for. */
export const MEBIBYTE = 1024 ** 2;
const BYTE_UNITS = ["B", "KiB", "MiB", "GiB"];
const DEGREES = "°";
// a smaller number has its power of ten, as 7.8E-10
const SMALLEST_PLAIN = 1e-5;
const DEFAULT_DIGITS = 4;
const MAX_DIGITS = 9;
// a frequency is known to about a kilohertz
const FREQUENCY_DIGITS = 7;

/**
 * Writes a value with the prefix of its unit that suits it, as "4.512 GHz". One without a unit has no prefix.
 *
 * @param minDigits - how many digits it has at least, where zeros at its end say how certain it is
 */
export function formatQuantity(
  value: number,
  unit: string,
  digits = DEFAULT_DIGITS,
  minDigits = 1,
): string {
  const [prefix, factor] = choosePrefix(value, unit);
  const number = value / factor;
  const isTiny = number !== 0 && Math.abs(number) < SMALLEST_PLAIN;
  const text = number.toLocaleString("en", {
    notation: isTiny ? "scientific" : "standard",
    minimumSignificantDigits: minDigits,
    maximumSignificantDigits: digits,
  });
  return unit === DEGREES ? `${text}°` : `${text} ${prefix}${unit}`.trimEnd();
}

/** Writes how much room something takes, as "1.5 MiB". */
export function formatBytes(bytes: number): string {
  const size = Math.max(Math.abs(bytes), 1);
  const power = Math.floor(Math.log2(size) / 10);
  const place = Math.min(power, BYTE_UNITS.length - 1);
  const number = (bytes / 1024 ** place).toLocaleString("en", {
    maximumSignificantDigits: 3,
  });
  return `${number} ${BYTE_UNITS[place]}`;
}

/** Writes a value to the digits that its error leaves certain, and the error, as "4.51235 GHz ± 12 kHz". */
export function formatMeasured(
  value: number,
  error: number | null | undefined,
  unit: string,
): string {
  if (!error || !value) {
    const digits = unit === "Hz" ? FREQUENCY_DIGITS : DEFAULT_DIGITS;
    return formatQuantity(value, unit, digits);
  }
  const certain = Math.ceil(Math.log10(Math.abs(value) / error)) + 1;
  const digits = Math.min(Math.max(certain, 2), MAX_DIGITS);
  return `${formatQuantity(value, unit, digits, digits)} ± ${formatQuantity(error, unit, 2)}`;
}

/** The prefix with which a value is at least one, and what it stands for. */
export function choosePrefix(
  value: number,
  unit: string,
): [prefix: string, factor: number] {
  const size = Math.abs(value);
  if (!unit || unit === DEGREES || size === 0) return ["", 1];
  return (
    PREFIXES.find(([, factor]) => size >= factor * 0.9999) ??
    PREFIXES[PREFIXES.length - 1]
  );
}
