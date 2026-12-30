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
//
// Generated from the abi.json of qrace_cloud by qrace-control-bindgen. Do not edit.

/** The version of the library this was generated from. */
export declare const version: string;

/**
 * Something the library keeps. It is freed when it is closed, or when nothing holds it
 * any more; closing it twice is safe, and one that is closed cannot be passed on.
 */
export declare class QraceCloudHandle {
  protected constructor(native: never);
  readonly isClosed: boolean;
  /** Frees it now, or when the calls that are using it have returned. */
  close(): void;
  [Symbol.dispose](): void;
}

/**
 * What a function did: `QRACE_CLOUD_OK`, or why it failed, which `qrace_cloud_last_error_message` says.
 */
export declare const QraceCloudStatus: {
  readonly OK: 0;
  /**
   * What was asked makes no sense.
   */
  readonly INVALID_INPUT: 1;
  /**
   * The token is none that the cloud knows, or it has ended.
   */
  readonly UNAUTHENTICATED: 2;
  /**
   * The user may not do that.
   */
  readonly FORBIDDEN: 3;
  /**
   * There is no such thing, or none that the user may see.
   */
  readonly NOT_FOUND: 4;
  /**
   * It cannot be done as things are now.
   */
  readonly CONFLICT: 5;
  /**
   * Too much was asked in a short time.
   */
  readonly TOO_MANY_REQUESTS: 6;
  /**
   * The cloud, a device, or the database of a cloud to be started cannot be used now. It may work later.
   */
  readonly UNAVAILABLE: 7;
  /**
   * A file cannot be read or written.
   */
  readonly IO_ERROR: 8;
  /**
   * A fault in qrace-cloud itself.
   */
  readonly INTERNAL_ERROR: 9;
};
export type QraceCloudStatus = (typeof QraceCloudStatus)[keyof typeof QraceCloudStatus];

/**
 * A program's way to a cloud, with the token of one user. Several threads may use one.
 */
export declare class QraceCloudClient extends QraceCloudHandle {
  private readonly type: 'QraceCloudClient';
}

/**
 * A cloud that is served on threads of its own until it is stopped.
 */
export declare class QraceCloudServer extends QraceCloudHandle {
  private readonly type: 'QraceCloudServer';
}

/**
 * Asks for an operation by its name, such as `list_devices`, and gives what the cloud answers.
 *
 * `arguments` is a JSON object with the arguments by name, or null for none. `answer` is the text of JSON: `null` if the
 * cloud only says that it is done. Free it with `qrace_cloud_free_string`.
 */
export declare function call(client: QraceCloudClient | null, operation: string | null, arguments_: string | null): Promise<string | null>;

/**
 * Makes ready to ask the cloud at an address, such as `https://cloud.example.com`. Nothing is asked yet.
 *
 * The address may be without `https` on this machine only, as anyone on the way could read the token. `token` may be
 * null: without one, a cloud can be asked little. Free the client with `qrace_cloud_client_free`.
 */
export declare function connect(url: string | null, token: string | null): QraceCloudClient;

/**
 * Makes a token of a user, for whoever runs a cloud and needs no login. The cloud may be running, or not.
 *
 * `config` is the text of the cloud's configuration, `email` that of the user, who is created if there is none, and `days`
 * how long the token lives. The token runs jobs in the project that is the user's alone; if `is_for_everything`, it does
 * all that the user may instead. Free it with `qrace_cloud_free_string`.
 */
export declare function createToken(config: string | null, email: string | null, isForEverything: boolean, days: number): Promise<string | null>;

/**
 * Asks for an operation as `qrace_cloud_call` does, and writes what the cloud gives into a file, such as all that a job
 * measured, with `get_data`. If it fails, no file is left.
 */
export declare function download(client: QraceCloudClient | null, operation: string | null, arguments_: string | null, file: string | null): Promise<void>;

/**
 * The version of the library. The library owns it: do not free it.
 */
export declare function getVersion(): string | null;

/**
 * Lists the operations that a cloud can be asked for, as a JSON array of objects: the `name` of each, what it `does`, the
 * names of the arguments that it `takes`, and whether it `gives` `nothing`, a `value` or a `file`. Free it with
 * `qrace_cloud_free_string`.
 */
export declare function listOperations(): string | null;

/**
 * The address of a cloud, as its configuration has it. The library owns it: do not free it. It is valid until the cloud is
 * freed.
 */
export declare function serverGetUrl(server: QraceCloudServer | null): string | null;

/**
 * Starts a cloud, which is served until `qrace_cloud_server_stop`. Free it with `qrace_cloud_server_free`.
 *
 * `config` is the text of a configuration file, in TOML. See docs/configuration.md. It writes no log: run the program
 * `qrace cloud start` for a cloud that is to stay.
 */
export declare function serverStart(config: string | null): Promise<QraceCloudServer>;

/**
 * Stops a cloud, and returns once it has answered what it has begun, after 10 seconds at most. One that is stopped stays so.
 */
export declare function serverStop(server: QraceCloudServer | null): Promise<void>;
