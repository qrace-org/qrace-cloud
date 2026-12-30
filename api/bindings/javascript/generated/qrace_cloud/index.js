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

'use strict';

const { join } = require('node:path');

/** The version of the library this was generated from. */
const version = '2027.1.0-rc.5';

/**
 * The addon: the file the environment variable QRACE_CLOUD_ADDON names, or else
 * qrace_cloud.node beside this file.
 */
function loadAddon() {
  const path = process.env.QRACE_CLOUD_ADDON ?? join(__dirname, 'qrace_cloud.node');
  const loaded = { exports: {} };
  process.dlopen(loaded, path);
  return loaded.exports;
}

const addon = loadAddon();

/** What the message of a failure of the library starts with; the rest is JSON. */
const ERROR_MARK = 'qrace_cloud-error:';

/** Where a handle keeps what the addon gave for it. */
const NATIVE = Symbol('native');

/** The error to throw for one the addon threw: the library's own, if it is one. */
function convert(error) {
  if (error instanceof Error && error.message.startsWith(ERROR_MARK)) {
    const fields = JSON.parse(error.message.slice(ERROR_MARK.length));
    return new WrapperError(fields.kind, fields.message, fields.line, fields.column, fields.detail);
  }
  return error;
}

/**
 * Something the library keeps. It is freed when it is closed, or when nothing holds it any
 * more; closing it twice is safe, and one that is closed cannot be passed on.
 */
class QraceCloudHandle {
  constructor(native) {
    if (!(native instanceof addon.NativeHandle)) {
      throw new TypeError(`a ${new.target.name} is made by a function of the library`);
    }
    this[NATIVE] = native;
  }

  get isClosed() {
    return this[NATIVE].isClosed;
  }

  /** Frees it now, or when the calls that are using it have returned. */
  close() {
    this[NATIVE].close();
  }

  [Symbol.dispose]() {
    this.close();
  }
}

/** What the addon takes for a handle: null for none, and nothing but a handle of the type. */
function unwrap(handle, type, name) {
  if (handle === null || handle === undefined) {
    return null;
  }
  if (!(handle instanceof type)) {
    throw new TypeError(`${name} is not a ${type.name}`);
  }
  return handle[NATIVE];
}

const { LibraryError: WrapperError } = require('../../dist/errors.js');

const QraceCloudStatus = Object.freeze({
  OK: 0,
  INVALID_INPUT: 1,
  UNAUTHENTICATED: 2,
  FORBIDDEN: 3,
  NOT_FOUND: 4,
  CONFLICT: 5,
  TOO_MANY_REQUESTS: 6,
  UNAVAILABLE: 7,
  IO_ERROR: 8,
  INTERNAL_ERROR: 9,
});

class QraceCloudClient extends QraceCloudHandle {}

class QraceCloudServer extends QraceCloudHandle {}

async function call(client, operation, arguments_) {
  try {
    return await addon.qraceCloudCall(unwrap(client, QraceCloudClient, 'client'), operation, arguments_);
  } catch (error) {
    throw convert(error);
  }
}

function connect(url, token) {
  try {
    return new QraceCloudClient(addon.qraceCloudConnect(url, token));
  } catch (error) {
    throw convert(error);
  }
}

async function createToken(config, email, isForEverything, days) {
  try {
    return await addon.qraceCloudCreateToken(config, email, isForEverything, days);
  } catch (error) {
    throw convert(error);
  }
}

async function download(client, operation, arguments_, file) {
  try {
    return await addon.qraceCloudDownload(unwrap(client, QraceCloudClient, 'client'), operation, arguments_, file);
  } catch (error) {
    throw convert(error);
  }
}

function getVersion() {
  try {
    return addon.qraceCloudGetVersion();
  } catch (error) {
    throw convert(error);
  }
}

function listOperations() {
  try {
    return addon.qraceCloudListOperations();
  } catch (error) {
    throw convert(error);
  }
}

function serverGetUrl(server) {
  try {
    return addon.qraceCloudServerGetUrl(unwrap(server, QraceCloudServer, 'server'));
  } catch (error) {
    throw convert(error);
  }
}

async function serverStart(config) {
  try {
    return new QraceCloudServer(await addon.qraceCloudServerStart(config));
  } catch (error) {
    throw convert(error);
  }
}

async function serverStop(server) {
  try {
    return await addon.qraceCloudServerStop(unwrap(server, QraceCloudServer, 'server'));
  } catch (error) {
    throw convert(error);
  }
}

module.exports = {
  version,
  QraceCloudHandle,
  QraceCloudStatus,
  QraceCloudClient,
  QraceCloudServer,
  call,
  connect,
  createToken,
  download,
  getVersion,
  listOperations,
  serverGetUrl,
  serverStart,
  serverStop,
};
