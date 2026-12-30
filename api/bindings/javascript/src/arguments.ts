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

/**
 * What an argument must be, checked before it reaches the library. Each check gives the value back, or throws a
 * `CloudError` that names the argument.
 */

import { CloudError } from './errors.js';

/** The error of a value that cannot be used. */
export function refuse(message: string): CloudError {
  return new CloudError(message, 'invalid input');
}

/** A text without a zero byte, at which the library would stop reading. */
export function checkText(value: unknown, name: string): string {
  if (typeof value !== 'string') {
    throw refuse(`${name} must be a text, not ${describe(value)}`);
  }
  if (value.includes('\0')) {
    throw refuse(`${name} has a zero byte in it`);
  }
  return value;
}

/** An object written as `{ ... }`, and not a `Map`, an array or another class of object. */
export function checkPlainObject(value: unknown, name: string): Record<string, unknown> {
  if (!isPlainObject(value)) {
    throw refuse(`${name} must be a plain object, not ${describe(value)}`);
  }
  return value;
}

/** A plain object that has no other names than these. */
export function checkOptions(value: unknown, name: string, allowedNames: readonly string[]): void {
  for (const given of Object.keys(checkPlainObject(value, name))) {
    if (!allowedNames.includes(given)) {
      throw refuse(`${name} has no '${given}', only ${allowedNames.join(', ')}`);
    }
  }
}

/** A whole number that 32 bits hold. */
export function checkCount(value: unknown, name: string): number {
  if (typeof value !== 'number' || value >>> 0 !== value) {
    throw refuse(`${name} must be a whole number from 0 to ${2 ** 32 - 1}, not ${describe(value)}`);
  }
  return value;
}

/** A plain object as the text of JSON. */
export function writeJson(value: unknown, name: string): string {
  const checked = checkPlainObject(value, name);
  try {
    return JSON.stringify(checked);
  } catch (error) {
    throw refuse(`${name} cannot be written as JSON: ${error instanceof Error ? error.message : error}`);
  }
}

/** A value as a message names it. */
function describe(value: unknown): string {
  switch (typeof value) {
    case 'string':
      return JSON.stringify(value);
    case 'function':
      return 'a function';
    case 'object':
      return value === null ? 'null' : 'another object';
    default:
      return String(value);
  }
}

/** Whether a value is an object that has no class of its own. */
function isPlainObject(value: unknown): value is Record<string, unknown> {
  if (typeof value !== 'object' || value === null) {
    return false;
  }
  const prototype = Object.getPrototypeOf(value);
  // Only `Object.prototype` has no prototype of its own, in this realm or in another.
  return prototype === null || Object.getPrototypeOf(prototype) === null;
}
