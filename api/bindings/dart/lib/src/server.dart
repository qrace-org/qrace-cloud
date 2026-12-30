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

import 'generated/qrace_cloud/api.dart' as layer;

/// A cloud of one's own, which is served from when it is started until it is stopped.
///
/// It is for tests and trials, and writes no log. One that is to stay is run by the program `qrace cloud start`.
final class CloudServer {
  CloudServer._(this._handle) : url = layer.serverGetUrl(_handle)!;

  /// Starts a cloud with the text of a configuration file, in TOML. Throws a `CloudException` if that makes no sense,
  /// or if the database, the files or the address in it cannot be used.
  static Future<CloudServer> start(String config) async => CloudServer._(await layer.serverStart(config));

  final layer.Server _handle;

  /// The address of the cloud, as its configuration has it.
  final String url;

  /// Stops the cloud, and is done once that has answered what it has begun, after 10 seconds at most. The program goes
  /// on meanwhile. A second time does nothing.
  Future<void> stop() => layer.serverStop(_handle);
}

/// Makes a token of the user with an [email], for whoever runs a cloud and needs no login. The cloud does not keep it.
///
/// [config] is the text of the cloud's configuration. The cloud may be running, or not. The user is created if there is
/// none. The token lives for so many [days], and runs jobs in the project that is the user's alone. If it
/// [isForEverything], it does all that the user may instead.
Future<String> createToken(String config, String email, {int days = 30, bool isForEverything = false}) async {
  return (await layer.createToken(config, email, isForEverything, days))!;
}
