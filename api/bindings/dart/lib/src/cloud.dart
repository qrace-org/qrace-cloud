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

import 'dart:convert';

import 'generated/qrace_cloud/api.dart' as layer;

/// What a cloud can be asked: its name, what it does, the names of the arguments that it takes, and whether it gives
/// `nothing`, a `value` or a `file`.
typedef Operation = ({String name, String does, List<String> takes, String gives});

/// A cloud at an address, asked with the token of one user.
///
/// It waits for the cloud off the event loop, and may be asked several things at once.
final class Cloud {
  /// Makes ready to ask the cloud at [url], such as `https://cloud.example.com`. Nothing is asked yet.
  ///
  /// The address may be without `https` on this machine only, as anyone on the way could read the [token]. Without
  /// a token, a cloud can be asked little.
  Cloud(String url, {String? token}) : _handle = layer.connect(url, token);

  final layer.Client _handle;

  /// Lists what a cloud can be asked.
  static List<Operation> listOperations() {
    final operations = jsonDecode(layer.listOperations()!) as List<dynamic>;
    return [for (final operation in operations.cast<Map<String, dynamic>>()) _readOperation(operation)];
  }

  /// Asks for an [operation] by its name, one of those that [listOperations] has, with what it takes as values that
  /// JSON has: `call('get_device', {'name': 'loke'})`. Gives what the cloud answers, as `jsonDecode` does, or null if
  /// it only says that it is done.
  ///
  /// Throws a `CloudException` if there is no such operation, or if the cloud does not do it.
  Future<dynamic> call(String operation, [Map<String, Object?> arguments = const {}]) async {
    return jsonDecode((await layer.call(_handle, operation, jsonEncode(arguments)))!);
  }

  /// Asks as [call] does, and writes what the cloud gives into a [file]: `download('get_data', 'job.npz', {'id': id})`
  /// gets all that a job measured. If it fails, no file is left.
  Future<void> download(String operation, String file, [Map<String, Object?> arguments = const {}]) {
    return layer.download(_handle, operation, jsonEncode(arguments), file);
  }

  /// Gives the memory of the client back once the calls before it are done, and not once nothing holds it. A call
  /// after it is a [StateError].
  Future<void> close() => _handle.close();
}

/// Reads an operation from what JSON has of it.
Operation _readOperation(Map<String, dynamic> operation) => (
  name: operation['name'] as String,
  does: operation['does'] as String,
  takes: (operation['takes'] as List<dynamic>).cast<String>(),
  gives: operation['gives'] as String,
);
