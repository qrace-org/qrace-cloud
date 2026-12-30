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

import type { QraceCloudServer } from '../generated/qrace_cloud/index.js';
import { checkCount, checkOptions, checkText, refuse } from './arguments.js';
import { native } from './native.js';

/** The names `TokenOptions` has. */
const OPTION_NAMES = ['days', 'isForEverything'];
const DEFAULT_DAYS = 30;

/** What a token is for. */
export interface TokenOptions {
  /** How long it lives: 30 days if left out. */
  days?: number;
  /** Whether it does all that the user may, in place of running jobs in the project that is theirs alone. */
  isForEverything?: boolean;
}

/**
 * A cloud of one's own, served from `CloudServer.start` until `stop`, or until the end of the block it is declared in
 * with `await using`. It is for tests and trials, and writes no log. One that is to stay is run by `qrace cloud start`.
 */
export class CloudServer implements AsyncDisposable {
  readonly #handle: QraceCloudServer;
  /** The address of the cloud, as its configuration has it. */
  readonly url: string;

  private constructor(handle: QraceCloudServer) {
    if (!(handle instanceof native.QraceCloudServer)) {
      throw refuse('a CloudServer is not made with new: CloudServer.start gives one');
    }
    this.#handle = handle;
    this.url = native.serverGetUrl(handle)!;
  }

  /** Starts a cloud with the text of a configuration file, in TOML. */
  static async start(config: string): Promise<CloudServer> {
    return new CloudServer(await native.serverStart(checkText(config, 'config')));
  }

  /**
   * Stops the cloud, and waits until it has answered what it has begun, for at most 10 seconds. One that is stopped
   * stays so.
   */
  async stop(): Promise<void> {
    await native.serverStop(this.#handle);
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.stop();
  }
}

/**
 * Makes a token of a user, for whoever runs a cloud and needs no login. The user is created if there is none with the
 * email. The cloud of the configuration may be running, or not, and does not keep the token.
 */
export async function createToken(config: string, email: string, options: TokenOptions = {}): Promise<string> {
  checkOptions(options, 'options', OPTION_NAMES);
  const { days = DEFAULT_DAYS, isForEverything = false } = options;
  if (typeof isForEverything !== 'boolean') {
    throw refuse('isForEverything must be true or false');
  }
  const token = await native.createToken(
    checkText(config, 'config'),
    checkText(email, 'email'),
    isForEverything,
    checkCount(days, 'days'),
  );
  return token!;
}
