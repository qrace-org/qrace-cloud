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

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:qrace_cloud/qrace_cloud.dart';

import 'utils/checks.dart';
import 'utils/own_cloud.dart';

/// The example, compiled by scripts/test.sh.
final example = Platform.environment['EXAMPLE']!;

/// Stops the test unless a call throws an exception of a [kind], with these [words] in it.
Future<void> expectRefused(ErrorKind kind, FutureOr<Object?> Function() call, [String words = '']) async {
  final error = await getThrown<CloudException>(call);
  expectSame(error.kind, kind);
  expect(error.message.contains(words), error.message);
}

Future<void> main() async {
  await test('a program asks a cloud', () {
    return withCloud((cloud, own) async {
      final project = await cloud.call('create_project', {'name': 'Notes ♫', 'owner_email': admin});

      final changed = await cloud.call('change_project', {
        'id': project['id'],
        'description': 'On the engine',
      });
      final listed = await cloud.call('list_projects', {'all': true, 'limit': 1});
      final deleted = await cloud.call('delete_project', {'id': project['id']});

      expectSame([changed['name'], changed['description']], ['Notes ♫', 'On the engine']);
      expectSame((listed['data'] as List<dynamic>).length, 1);
      expectSame(deleted, null);
    });
  });

  await test('circuits are checked before there is a job', () {
    return withCloud((cloud, own) async {
      final project = await cloud.call('create_project', {
        'name': 'Bell pairs',
        'owner_email': admin,
        'qpu_seconds': 60,
      });
      final params = {
        'circuits': [
          {'name': 'bell', 'qasm': r'h $0'},
        ],
        'shots': 1,
      };

      await expectRefused(
        ErrorKind.notFound,
        () => cloud.call('check_circuits', {'name': 'loke', 'project_id': project['id'], 'params': params}),
        'there is no device',
      );
    });
  });

  await test('what a cloud gives goes into a file', () {
    return withCloud((cloud, own) async {
      final file = File('${own.folder}/me.json');

      await cloud.download('get_my_data', file.path);

      final data = jsonDecode(await file.readAsString());
      expectSame(data['user']['email'], admin);
    });
  });

  await test('a failure says what and why', () {
    return withCloud((cloud, own) async {
      final missing = '${own.folder}/missing/me.json';

      await expectRefused(
        ErrorKind.notFound,
        () => cloud.call('get_project', {'id': 'none'}),
        'there is no project',
      );
      await expectRefused(ErrorKind.invalidInput, () => cloud.call('get_projcet'), 'no operation');
      await expectRefused(ErrorKind.invalidInput, () => cloud.call('get_project', {'nam': 1}), 'it takes id');
      await expectRefused(
        ErrorKind.invalidInput,
        () => cloud.call('get_data', {'id': 'none'}),
        'download it',
      );
      await expectRefused(ErrorKind.io, () => cloud.download('get_my_data', missing));
    });
  });

  await test('the operations say what they take', () {
    final operation = Cloud.listOperations().singleWhere((operation) => operation.name == 'get_data');

    expectSame(operation.takes, ['id']);
    expectSame(operation.gives, 'file');
    expect(operation.does.isNotEmpty);
  });

  await test('a token is for jobs unless it is for everything', () {
    return withServer((own, server) async {
      final cloud = Cloud(server.url, token: await createToken(own.config, 'ada@example.com', days: 1));

      final jobs = await cloud.call('list_jobs');

      expectSame(jobs['data'], <Object?>[]);
      await expectRefused(ErrorKind.forbidden, () => cloud.call('list_projects'));
      await expectRefused(ErrorKind.unauthenticated, () => Cloud(server.url).call('list_jobs'));
    });
  });

  await test('a cloud is there until it is stopped', () {
    return withServer((own, server) async {
      final cloud = Cloud(server.url);
      final asked = await cloud.call('get_health');
      await expectRefused(ErrorKind.unavailable, () => CloudServer.start(own.config), 'cannot serve on');

      await server.stop();
      await server.stop();

      expectSame(asked['status'], 'ok');
      await expectRefused(ErrorKind.unavailable, () => cloud.call('get_health'));
    });
  });

  await test('a program goes on while its cloud stops', () {
    return withServer((own, server) async {
      var isGoingOn = false;

      final stopped = server.stop();
      Timer.run(() => isGoingOn = true);
      await stopped;

      expect(isGoingOn);
    });
  });

  await test('a configuration that makes no sense is refused', () {
    return expectRefused(ErrorKind.invalidInput, () => CloudServer.start('port = 1'), 'port');
  });

  await test('a client is asked several things at once', () {
    return withCloud((cloud, own) async {
      final answers = await Future.wait([for (var i = 0; i < 8; i++) cloud.call('get_me')]);

      expectSame({for (final answer in answers) answer['email']}, {admin});
    });
  });

  await test('a client that is closed is refused', () async {
    final cloud = Cloud('http://127.0.0.1:1');

    await cloud.close();
    await cloud.close();

    await getThrown<StateError>(() => cloud.call('get_health'));
  });

  await test('the example shares time', () {
    return withOwnCloud((own) async {
      final result = await Process.run(example, [own.folder, '${own.port}']);

      expectSame(result.stderr, '');
      expectSame(result.stdout, 'Bell pairs has 60.0 seconds\nrefused: there is no project\n');
    });
  });
}
