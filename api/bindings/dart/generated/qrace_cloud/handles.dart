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

import 'native.dart' as native;
import 'runtime.dart';

/// A program's way to a cloud, with the token of one user. Several threads may use one.
final class Client extends NativeHandle {
  Client(int address) : super(address, _finalizer, native.clientFree, isShared: true);

  static final _finalizer = NativeFinalizer(library.lookup('qrace_cloud_client_free'));
}

/// A cloud that is served on threads of its own until it is stopped.
final class Server extends NativeHandle {
  Server(int address) : super(address, _finalizer, native.serverFree, isShared: true);

  static final _finalizer = NativeFinalizer(library.lookup('qrace_cloud_server_free'));
}

