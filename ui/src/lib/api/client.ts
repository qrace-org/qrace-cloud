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

import createClient from "openapi-fetch";
import type { paths } from "./schema";

/** An answer of the cloud that says what is wrong. */
export class CloudError extends Error {
  /**
   * @param status - the answer's HTTP status
   * @param message - what is wrong, for a person to read
   * @param line - the line of the circuit that is wrong, from 1
   */
  constructor(
    readonly status: number,
    message: string,
    readonly line?: number,
  ) {
    super(message);
  }
}

/**
 * Asks the cloud that serves these pages. An answer that says what is wrong is thrown as a `CloudError`, so a call that
 * returns has its `data`.
 */
export const client = createClient<paths>({ baseUrl: "/api/v1" });

client.use({
  async onResponse({ response }) {
    if (!response.ok) throw await parseError(response);
  },
  onError: () => new Error("the cloud does not answer"),
});

/** Whether the cloud answered that nobody is signed in. */
export function isSignedOut(error: unknown): boolean {
  return error instanceof CloudError && error.status === 401;
}

/** Whether the cloud answered that there is no such thing. */
export function isMissing(error: unknown): boolean {
  return error instanceof CloudError && error.status === 404;
}

async function parseError(response: Response): Promise<CloudError> {
  // what stands between a browser and the cloud may answer with a page of its own
  const body = await response.json().catch(() => undefined);
  const message = body?.detail ?? `the cloud answered ${response.status}`;
  return new CloudError(response.status, message, body?.line);
}
