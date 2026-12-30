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

import type { QraceCloudStatus } from '../generated/qrace_cloud/index.js';

/** Why a cloud did not do what it was asked, as a program may want to tell them apart. */
export type ErrorKind =
  | 'invalid input'
  | 'unauthenticated'
  | 'forbidden'
  | 'not found'
  | 'conflict'
  | 'too many requests'
  | 'unavailable'
  | 'io'
  | 'internal error';

/** The kind of each status of the C ABI. A call that is refused has another than `OK`. */
const KINDS: Record<QraceCloudStatus, ErrorKind> = {
  0: 'internal error',
  1: 'invalid input',
  2: 'unauthenticated',
  3: 'forbidden',
  4: 'not found',
  5: 'conflict',
  6: 'too many requests',
  7: 'unavailable',
  8: 'io',
  9: 'internal error',
};

/** A cloud did not do what it was asked. The message is in the words of the cloud, if it answered. */
export class CloudError extends Error {
  readonly kind: ErrorKind;

  constructor(message: string, kind: ErrorKind) {
    super(message);
    this.name = 'CloudError';
    this.kind = kind;
  }
}

/**
 * The error of what the library says of a call it refused. The generated layer calls this with `new`, which gives what a
 * function returns.
 *
 * @internal
 */
export function LibraryError(status: QraceCloudStatus, message: string): CloudError {
  return new CloudError(message, KINDS[status]);
}
