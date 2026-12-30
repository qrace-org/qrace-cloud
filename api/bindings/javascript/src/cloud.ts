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

import type { QraceCloudClient } from '../generated/qrace_cloud/index.js';
import { checkText, writeJson } from './arguments.js';
import { native } from './native.js';

/** What an operation takes, by name: values that JSON has. */
export type Arguments = Readonly<Record<string, unknown>>;

/** Something that a cloud can be asked. */
export interface Operation {
  readonly name: string;
  /** What it does, in words. */
  readonly does: string;
  /** The names of its arguments. */
  readonly takes: readonly string[];
  /** What it gives. One that gives a file is asked with `download`. */
  readonly gives: 'nothing' | 'value' | 'file';
}

/** A cloud at an address, asked with the token of one user. It can be asked for several things at once. */
export class Cloud {
  readonly #client: QraceCloudClient;

  /**
   * Makes ready to ask a cloud. Nothing is asked yet.
   *
   * The address, such as `https://cloud.example.com`, may be without `https` on this machine only, as anyone on the way
   * could read the token. Without a token, a cloud can be asked little.
   */
  constructor(url: string, token?: string) {
    this.#client = native.connect(checkText(url, 'url'), token === undefined ? null : checkText(token, 'token'));
  }

  /**
   * Asks for an operation by its name, such as `call('get_device', { name: 'loke' })`. `listOperations` lists them.
   *
   * It gives what the cloud answers, as `JSON.parse` reads it, or `null` if the cloud only says that it is done.
   */
  async call(operation: string, arguments_: Arguments = {}): Promise<any> {
    const written = writeJson(arguments_, 'arguments');
    return JSON.parse((await native.call(this.#client, checkText(operation, 'operation'), written))!);
  }

  /**
   * Asks as `call` does, and writes what the cloud gives into a file.
   *
   * `download('get_data', 'job.npz', { id })` gets all that a job measured. If it fails, no file is left.
   */
  async download(operation: string, file: string, arguments_: Arguments = {}): Promise<void> {
    const written = writeJson(arguments_, 'arguments');
    await native.download(this.#client, checkText(operation, 'operation'), written, checkText(file, 'file'));
  }
}

/** Lists what a cloud can be asked. */
export function listOperations(): Operation[] {
  return JSON.parse(native.listOperations()!);
}
