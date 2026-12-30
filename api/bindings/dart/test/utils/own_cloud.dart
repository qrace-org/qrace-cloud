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

import 'dart:io';

import 'package:qrace_cloud/qrace_cloud.dart';

const admin = 'root@example.com';

/// A cloud for a test, on a port that was free a moment ago.
final class OwnCloud {
  OwnCloud._(this.folder, this.port);

  /// The folder of its files, which is gone after the test.
  final String folder;
  final int port;

  /// The text of its configuration.
  String get config =>
      '''
server = { url = "http://127.0.0.1:$port", address = "127.0.0.1:$port", folder = "$folder" }
database.url = "sqlite://$folder/cloud.db"
accounts.admins = ["$admin"]
''';
}

/// Runs a test with a cloud that is not started yet.
Future<void> withOwnCloud(Future<void> Function(OwnCloud own) run) async {
  final folder = await Directory.systemTemp.createTemp('qrace-cloud');
  try {
    await run(OwnCloud._(folder.path, await _findFreePort()));
  } finally {
    await folder.delete(recursive: true);
  }
}

/// Runs a test with a cloud that is served, and its server.
Future<void> withServer(Future<void> Function(OwnCloud own, CloudServer server) run) {
  return withOwnCloud((own) async {
    final server = await CloudServer.start(own.config);
    try {
      await run(own, server);
    } finally {
      await server.stop();
    }
  });
}

/// Runs a test with a client of the administrator of a cloud that is served, and the cloud.
Future<void> withCloud(Future<void> Function(Cloud cloud, OwnCloud own) run) {
  return withServer((own, server) async {
    final token = await createToken(own.config, admin, isForEverything: true);
    await run(Cloud(server.url, token: token), own);
  });
}

/// Finds a port that nothing listens on.
Future<int> _findFreePort() async {
  final socket = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
  final port = socket.port;
  await socket.close();
  return port;
}
