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

/// What the library has, as C sees it.
library;

import 'dart:ffi';

import 'runtime.dart' show library;

final call = library.lookupFunction<
  Int32 Function(Pointer<Void>, Pointer<Char>, Pointer<Char>, Pointer<Pointer<Char>>),
  int Function(Pointer<Void>, Pointer<Char>, Pointer<Char>, Pointer<Pointer<Char>>)
>('qrace_cloud_call');

final clientFree = library.lookupFunction<
  Void Function(Pointer<Void>),
  void Function(Pointer<Void>)
>('qrace_cloud_client_free');

final connect = library.lookupFunction<
  Int32 Function(Pointer<Char>, Pointer<Char>, Pointer<Pointer<Void>>),
  int Function(Pointer<Char>, Pointer<Char>, Pointer<Pointer<Void>>)
>('qrace_cloud_connect');

final createToken = library.lookupFunction<
  Int32 Function(Pointer<Char>, Pointer<Char>, Bool, Uint32, Pointer<Pointer<Char>>),
  int Function(Pointer<Char>, Pointer<Char>, bool, int, Pointer<Pointer<Char>>)
>('qrace_cloud_create_token');

final download = library.lookupFunction<
  Int32 Function(Pointer<Void>, Pointer<Char>, Pointer<Char>, Pointer<Char>),
  int Function(Pointer<Void>, Pointer<Char>, Pointer<Char>, Pointer<Char>)
>('qrace_cloud_download');

final freeString = library.lookupFunction<
  Void Function(Pointer<Char>),
  void Function(Pointer<Char>)
>('qrace_cloud_free_string');

final getVersion = library.lookupFunction<
  Pointer<Char> Function(),
  Pointer<Char> Function()
>('qrace_cloud_get_version');

final lastErrorMessage = library.lookupFunction<
  Pointer<Char> Function(),
  Pointer<Char> Function()
>('qrace_cloud_last_error_message');

final listOperations = library.lookupFunction<
  Int32 Function(Pointer<Pointer<Char>>),
  int Function(Pointer<Pointer<Char>>)
>('qrace_cloud_list_operations');

final serverFree = library.lookupFunction<
  Void Function(Pointer<Void>),
  void Function(Pointer<Void>)
>('qrace_cloud_server_free');

final serverGetUrl = library.lookupFunction<
  Int32 Function(Pointer<Void>, Pointer<Pointer<Char>>),
  int Function(Pointer<Void>, Pointer<Pointer<Char>>)
>('qrace_cloud_server_get_url');

final serverStart = library.lookupFunction<
  Int32 Function(Pointer<Char>, Pointer<Pointer<Void>>),
  int Function(Pointer<Char>, Pointer<Pointer<Void>>)
>('qrace_cloud_server_start');

final serverStop = library.lookupFunction<
  Int32 Function(Pointer<Void>),
  int Function(Pointer<Void>)
>('qrace_cloud_server_stop');

