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
import 'dart:io';

/// Runs a test, and says its name once it has passed.
Future<void> test(String name, FutureOr<void> Function() body) async {
  // Dart ends a program that waits for what never comes as if all were well.
  exitCode = 1;
  await body();
  exitCode = 0;
  print('  ok: $name');
}

/// Stops the test unless the condition holds. [what] is what an error says of it.
void expect(bool condition, [Object? what]) {
  if (!condition) {
    throw StateError('the test failed: ${what ?? 'see the trace'}');
  }
}

/// Gives what a call throws, which must be a [Thrown].
Future<Thrown> getThrown<Thrown extends Object>(FutureOr<Object?> Function() call) async {
  try {
    await call();
  } on Thrown catch (error) {
    return error;
  }
  throw StateError('the test failed: nothing was thrown');
}

/// Stops the test unless two values are the same: lists and maps by what is in them, and a map in its order.
void expectSame(Object? actual, Object? expected) =>
    expect('$actual' == '$expected', 'expected $expected, and it is $actual');
