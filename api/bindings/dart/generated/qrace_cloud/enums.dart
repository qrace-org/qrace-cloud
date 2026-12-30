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

/// What a function did: `QRACE_CLOUD_OK`, or why it failed, which `qrace_cloud_last_error_message` says.
enum Status {
  ok(0),
  /// What was asked makes no sense.
  invalidInput(1),
  /// The token is none that the cloud knows, or it has ended.
  unauthenticated(2),
  /// The user may not do that.
  forbidden(3),
  /// There is no such thing, or none that the user may see.
  notFound(4),
  /// It cannot be done as things are now.
  conflict(5),
  /// Too much was asked in a short time.
  tooManyRequests(6),
  /// The cloud, a device, or the database of a cloud to be started cannot be used now. It may work later.
  unavailable(7),
  /// A file cannot be read or written.
  ioError(8),
  /// A fault in qrace-cloud itself.
  internalError(9);

  const Status(this.value);

  final int value;

  static Status read(int value) {
    return values.firstWhere(
      (item) => item.value == value,
      orElse: () => throw StateError('the library gave $value, which is no Status: it is of another version'),
    );
  }
}

