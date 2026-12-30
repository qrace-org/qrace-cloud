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

import 'dart:ffi';

import '../../errors.dart' show makeLibraryError;
import 'enums.dart';
import 'handles.dart';
import 'structs.dart';
import 'native.dart' as native;
import 'runtime.dart';

export 'enums.dart';
export 'handles.dart';
export 'structs.dart';

/// The version of the library this was generated from.
const version = '2027.1.0-rc.5';

void check(int status) {
  if (status == 0) {
    return;
  }
  throw makeLibraryError(
    Status.read(status),
    readText(native.lastErrorMessage()) ?? '',
    0,
    0,
    null,
  );
}

String? takeText(Pointer<Char> text) {
  try {
    return readText(text);
  } finally {
    native.freeString(text);
  }
}

/// Asks for an operation by its name, such as `list_devices`, and gives what the cloud answers.
///
/// `arguments` is a JSON object with the arguments by name, or null for none. `answer` is the text of JSON: `null` if the
/// cloud only says that it is done. Free it with `qrace_cloud_free_string`.
Future<String?> call(Client? client, String? operation, String? arguments) async {
  final clientAddress = getAddress(client);
  return await runApart([client], () => _call(clientAddress, operation, arguments));
}

String? _call(int clientAddress, String? operation, String? arguments) {
  final arena = Arena();
  try {
    final clientNative = Pointer<Void>.fromAddress(clientAddress);
    final operationNative = arena.copyText(operation);
    final argumentsNative = arena.copyText(arguments);
    final answerNative = arena<Pointer<Char>>();
    check(native.call(clientNative, operationNative, argumentsNative, answerNative));
    return takeText(answerNative.value);
  } finally {
    arena.freeAll();
  }
}

/// Makes ready to ask the cloud at an address, such as `https://cloud.example.com`. Nothing is asked yet.
///
/// The address may be without `https` on this machine only, as anyone on the way could read the token. `token` may be
/// null: without one, a cloud can be asked little. Free the client with `qrace_cloud_client_free`.
Client connect(String? url, String? token) {
  return Client(runNow([], () => _connect(url, token)));
}

int _connect(String? url, String? token) {
  final arena = Arena();
  try {
    final urlNative = arena.copyText(url);
    final tokenNative = arena.copyText(token);
    final clientNative = arena<Pointer<Void>>();
    check(native.connect(urlNative, tokenNative, clientNative));
    return clientNative.value.address;
  } finally {
    arena.freeAll();
  }
}

/// Makes a token of a user, for whoever runs a cloud and needs no login. The cloud may be running, or not.
///
/// `config` is the text of the cloud's configuration, `email` that of the user, who is created if there is none, and `days`
/// how long the token lives. The token runs jobs in the project that is the user's alone; if `is_for_everything`, it does
/// all that the user may instead. Free it with `qrace_cloud_free_string`.
Future<String?> createToken(String? config, String? email, bool isForEverything, int days) async {
  return await runApart([], () => _createToken(config, email, isForEverything, days));
}

String? _createToken(String? config, String? email, bool isForEverything, int days) {
  final arena = Arena();
  try {
    final configNative = arena.copyText(config);
    final emailNative = arena.copyText(email);
    final isForEverythingNative = isForEverything;
    final daysNative = checkRange(days, 0, 0xFFFFFFFF, 'days');
    final tokenNative = arena<Pointer<Char>>();
    check(native.createToken(configNative, emailNative, isForEverythingNative, daysNative, tokenNative));
    return takeText(tokenNative.value);
  } finally {
    arena.freeAll();
  }
}

/// Asks for an operation as `qrace_cloud_call` does, and writes what the cloud gives into a file, such as all that a job
/// measured, with `get_data`. If it fails, no file is left.
Future<void> download(Client? client, String? operation, String? arguments, String? file) async {
  final clientAddress = getAddress(client);
  return await runApart([client], () => _download(clientAddress, operation, arguments, file));
}

void _download(int clientAddress, String? operation, String? arguments, String? file) {
  final arena = Arena();
  try {
    final clientNative = Pointer<Void>.fromAddress(clientAddress);
    final operationNative = arena.copyText(operation);
    final argumentsNative = arena.copyText(arguments);
    final fileNative = arena.copyText(file);
    check(native.download(clientNative, operationNative, argumentsNative, fileNative));
  } finally {
    arena.freeAll();
  }
}

/// The version of the library. The library owns it: do not free it.
String? getVersion() {
  return runNow([], () => _getVersion());
}

String? _getVersion() {
  return readText(native.getVersion());
}

/// Lists the operations that a cloud can be asked for, as a JSON array of objects: the `name` of each, what it `does`, the
/// names of the arguments that it `takes`, and whether it `gives` `nothing`, a `value` or a `file`. Free it with
/// `qrace_cloud_free_string`.
String? listOperations() {
  return runNow([], () => _listOperations());
}

String? _listOperations() {
  final arena = Arena();
  try {
    final operationsNative = arena<Pointer<Char>>();
    check(native.listOperations(operationsNative));
    return takeText(operationsNative.value);
  } finally {
    arena.freeAll();
  }
}

/// The address of a cloud, as its configuration has it. The library owns it: do not free it. It is valid until the cloud is
/// freed.
String? serverGetUrl(Server? server) {
  final serverAddress = getAddress(server);
  return runNow([server], () => _serverGetUrl(serverAddress));
}

String? _serverGetUrl(int serverAddress) {
  final arena = Arena();
  try {
    final serverNative = Pointer<Void>.fromAddress(serverAddress);
    final urlNative = arena<Pointer<Char>>();
    check(native.serverGetUrl(serverNative, urlNative));
    return readText(urlNative.value);
  } finally {
    arena.freeAll();
  }
}

/// Starts a cloud, which is served until `qrace_cloud_server_stop`. Free it with `qrace_cloud_server_free`.
///
/// `config` is the text of a configuration file, in TOML. See docs/configuration.md. It writes no log: run the program
/// `qrace cloud start` for a cloud that is to stay.
Future<Server> serverStart(String? config) async {
  return Server(await runApart([], () => _serverStart(config)));
}

int _serverStart(String? config) {
  final arena = Arena();
  try {
    final configNative = arena.copyText(config);
    final serverNative = arena<Pointer<Void>>();
    check(native.serverStart(configNative, serverNative));
    return serverNative.value.address;
  } finally {
    arena.freeAll();
  }
}

/// Stops a cloud, and returns once it has answered what it has begun, after 10 seconds at most. One that is stopped stays so.
Future<void> serverStop(Server? server) async {
  final serverAddress = getAddress(server);
  return await runApart([server], () => _serverStop(serverAddress));
}

void _serverStop(int serverAddress) {
  final serverNative = Pointer<Void>.fromAddress(serverAddress);
  check(native.serverStop(serverNative));
}

