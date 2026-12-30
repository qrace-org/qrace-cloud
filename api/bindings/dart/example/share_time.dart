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

import 'package:qrace_cloud/qrace_cloud.dart';

/// Starts a cloud on this machine, and shares time on its devices as an administrator. It is given a folder for its
/// files, and a port.
Future<void> main(List<String> arguments) async {
  final config = writeConfig(arguments[0], arguments[1]);
  final server = await CloudServer.start(config);
  // She does all that she may from here, as if she had signed in.
  final token = await createToken(config, 'ada@example.com', isForEverything: true);
  await shareTime(Cloud(server.url, token: token));
  await server.stop();
}

/// Writes the configuration of a cloud on a port of this machine, with its files in a folder.
String writeConfig(String folder, String port) =>
    '''
server = { url = "http://127.0.0.1:$port", address = "127.0.0.1:$port", folder = "$folder/files" }
database.url = "sqlite://$folder/cloud.db"
accounts.admins = ["ada@example.com"]
''';

/// Makes a project in a cloud, and prints it and what the cloud says of one that is not there.
Future<void> shareTime(Cloud cloud) async {
  final project = await cloud.call('create_project', {
    'name': 'Bell pairs',
    'owner_email': 'ada@example.com',
    'qpu_seconds': 60,
  });
  print('${project['name']} has ${project['qpu_seconds']} seconds');
  try {
    await cloud.call('get_project', {'id': 'none'});
  } on CloudException catch (error) {
    if (error.kind != ErrorKind.notFound) {
      rethrow;
    }
    print('refused: ${error.message}');
  }
}
