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

import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';

/// Opens a shared library of the package: the one beside a program that is compiled, or else the one for this
/// system in the package.
DynamicLibrary openLibrary(String name) {
  final file = Platform.isMacOS ? 'lib$name.dylib' : 'lib$name.so';
  final besideProgram = File.fromUri(File(Platform.resolvedExecutable).uri.resolve(file));
  if (besideProgram.existsSync()) {
    return DynamicLibrary.open(besideProgram.path);
  }
  final inPackage = _findInPackage(file);
  if (inPackage != null && inPackage.existsSync()) {
    return DynamicLibrary.open(inPackage.path);
  }
  throw UnsupportedError(
    'there is no $file for ${Abi.current()} in qrace-cloud, nor at ${besideProgram.path}',
  );
}

File? _findInPackage(String file) {
  final uri = Uri.parse('package:qrace_cloud/src/native/${Abi.current()}/$file');
  try {
    final resolved = Isolate.resolvePackageUriSync(uri);
    return resolved == null ? null : File.fromUri(resolved);
  } on UnsupportedError {
    // A compiled program does not know where its packages were.
    return null;
  }
}
