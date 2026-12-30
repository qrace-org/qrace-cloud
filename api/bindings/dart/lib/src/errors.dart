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

import 'generated/qrace_cloud/enums.dart' as layer;

/// What went wrong, as a program may want to tell it apart.
enum ErrorKind {
  /// What was asked makes no sense.
  invalidInput,

  /// The token is none that the cloud knows, or it has ended.
  unauthenticated,

  /// The user may not do that.
  forbidden,

  /// There is no such thing, or none that the user may see.
  notFound,

  /// It cannot be done as things are now.
  conflict,

  /// Too much was asked in a short time.
  tooManyRequests,

  /// The cloud, a device, or the database of a cloud to be started cannot be used now. It may work later.
  unavailable,

  /// A file cannot be read or written.
  io,

  /// A fault of qrace-cloud's own.
  internal,
}

/// A cloud did not do what it was asked.
final class CloudException implements Exception {
  const CloudException(this.kind, this.message);

  final ErrorKind kind;

  /// What went wrong, in the words of the cloud if it answered.
  final String message;

  @override
  String toString() => 'CloudException: $message';
}

/// Makes what the generated layer throws, of what the library says of a call that failed.
CloudException makeLibraryError(layer.Status status, String message, int line, int column, String? detail) {
  final kind = switch (status) {
    layer.Status.invalidInput => ErrorKind.invalidInput,
    layer.Status.unauthenticated => ErrorKind.unauthenticated,
    layer.Status.forbidden => ErrorKind.forbidden,
    layer.Status.notFound => ErrorKind.notFound,
    layer.Status.conflict => ErrorKind.conflict,
    layer.Status.tooManyRequests => ErrorKind.tooManyRequests,
    layer.Status.unavailable => ErrorKind.unavailable,
    layer.Status.ioError => ErrorKind.io,
    layer.Status.internalError || layer.Status.ok => ErrorKind.internal,
  };
  return CloudException(kind, message);
}
