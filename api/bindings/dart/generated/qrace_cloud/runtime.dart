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

import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:isolate';

import '../../library.dart';

/// The shared library, which the wrapper over the layer finds. Each isolate opens it for itself.
final DynamicLibrary library = openLibrary('qrace_cloud_ffi');

const int maxSize = 0x7FFFFFFFFFFFFFFF;

final _calloc = DynamicLibrary.process()
    .lookupFunction<Pointer<Void> Function(Size, Size), Pointer<Void> Function(int, int)>('calloc');
final _free = DynamicLibrary.process()
    .lookupFunction<Void Function(Pointer<Void>), void Function(Pointer<Void>)>('free');

/// The memory of one call: what C reads and writes, all of it zero at first, until it is freed.
final class Arena implements Allocator {
  final List<Pointer<Void>> _blocks = [];

  @override
  Pointer<T> allocate<T extends NativeType>(int byteCount, {int? alignment}) {
    final block = _calloc(byteCount == 0 ? 1 : byteCount, 1);
    if (block == nullptr) {
      throw OutOfMemoryError();
    }
    _blocks.add(block);
    return block.cast();
  }

  /// Nothing: a block is freed with all the others.
  @override
  void free(Pointer<NativeType> pointer) {}

  void freeAll() {
    _blocks.forEach(_free);
    _blocks.clear();
  }

  /// A copy of the text, or a null pointer for none.
  Pointer<Char> copyText(String? text) {
    if (text == null) {
      return nullptr;
    }
    final bytes = utf8.encode(text);
    if (bytes.contains(0)) {
      throw ArgumentError('a text has a zero byte in it, which is where C would end it');
    }
    final copy = this<Uint8>(bytes.length + 1);
    copy.asTypedList(bytes.length).setAll(0, bytes);
    return copy.cast();
  }

  Pointer<Pointer<Char>> copyTexts(List<String?> texts) {
    if (texts.isEmpty) {
      return nullptr;
    }
    final copy = this<Pointer<Char>>(texts.length);
    for (final (index, text) in texts.indexed) {
      copy[index] = copyText(text);
    }
    return copy;
  }

  Pointer<Bool> copyBools(List<bool> values) {
    if (values.isEmpty) {
      return nullptr;
    }
    final copy = this<Bool>(values.length);
    for (final (index, value) in values.indexed) {
      copy[index] = value;
    }
    return copy;
  }

  Pointer<Double> copyDoubles(List<double> values) {
    if (values.isEmpty) {
      return nullptr;
    }
    final copy = this<Double>(values.length);
    copy.asTypedList(values.length).setAll(0, values);
    return copy;
  }

  Pointer<Uint8> copyUint8s(List<int> values, String name) {
    if (values.isEmpty) {
      return nullptr;
    }
    final copy = this<Uint8>(values.length);
    for (final (index, value) in values.indexed) {
      copy[index] = checkRange(value, 0, 0xFF, name);
    }
    return copy;
  }

  Pointer<Uint16> copyUint16s(List<int> values, String name) {
    if (values.isEmpty) {
      return nullptr;
    }
    final copy = this<Uint16>(values.length);
    for (final (index, value) in values.indexed) {
      copy[index] = checkRange(value, 0, 0xFFFF, name);
    }
    return copy;
  }

  Pointer<Uint32> copyUint32s(List<int> values, String name) {
    if (values.isEmpty) {
      return nullptr;
    }
    final copy = this<Uint32>(values.length);
    for (final (index, value) in values.indexed) {
      copy[index] = checkRange(value, 0, 0xFFFFFFFF, name);
    }
    return copy;
  }

  Pointer<Int32> copyInt32s(List<int> values, String name) {
    if (values.isEmpty) {
      return nullptr;
    }
    final copy = this<Int32>(values.length);
    for (final (index, value) in values.indexed) {
      copy[index] = checkRange(value, -0x80000000, 0x7FFFFFFF, name);
    }
    return copy;
  }

  Pointer<Int64> copyInt64s(List<int> values) {
    if (values.isEmpty) {
      return nullptr;
    }
    final copy = this<Int64>(values.length);
    copy.asTypedList(values.length).setAll(0, values);
    return copy;
  }

  Pointer<Uint64> copyUint64s(List<int> values) => copyInt64s(values).cast();

  Pointer<Size> copySizes(List<int> values, String name) {
    if (values.isEmpty) {
      return nullptr;
    }
    final copy = this<Size>(values.length);
    for (final (index, value) in values.indexed) {
      copy[index] = checkRange(value, 0, maxSize, name);
    }
    return copy;
  }
}

/// Gives a number back if C has room for it: it would else cut it off without a word.
int checkRange(int value, int least, int most, String name) {
  if (value < least || value > most) {
    throw RangeError.range(value, least, most, name);
  }
  return value;
}

/// The length that arrays share. An empty one is left out, which the library sees as null.
int getLength(String name, List<int> lengths) {
  final given = lengths.where((length) => length != 0).toSet();
  if (given.length > 1) {
    throw ArgumentError('the arrays that `$name` counts differ in length: ${given.join(' and ')}');
  }
  return given.isEmpty ? 0 : given.first;
}

/// Checks that an array that is in place in a struct has room for so many values, or, if [isWhole], that
/// there are as many as it holds.
void checkFits(int length, int size, String name, {required bool isWhole}) {
  if (length > size || (isWhole && length < size)) {
    throw ArgumentError('`$name` takes ${isWhole ? '' : 'at most '}$size values, not $length');
  }
}

String? readText(Pointer<Char> text) {
  if (text == nullptr) {
    return null;
  }
  final bytes = text.cast<Uint8>();
  var length = 0;
  while (bytes[length] != 0) {
    length++;
  }
  return utf8.decode(bytes.asTypedList(length), allowMalformed: true);
}

/// The values C points to, each of which [read] gives by its index. A null pointer is no values, whatever
/// the count.
List<T> readArray<T>(Pointer<NativeType> values, int count, T Function(int index) read) {
  return values == nullptr ? [] : List.generate(count, read);
}

/// What is only known to the library: a pointer to it, which is freed once nothing holds this, or by [close].
///
/// The library changes some through a pointer it takes for the only one, so a handle is used by one call at
/// a time, unless several threads may read it.
abstract base class NativeHandle implements Finalizable {
  NativeHandle(int address, this._finalizer, this._freeNow, {required bool isShared})
    : _pointer = Pointer.fromAddress(address),
      _isShared = isShared {
    if (address != 0) {
      _finalizer.attach(this, _pointer, detach: this);
    }
  }

  final Pointer<Void> _pointer;
  final NativeFinalizer _finalizer;
  final void Function(Pointer<Void>) _freeNow;
  final bool _isShared;

  /// When the handle is freed, once it was asked to close.
  Future<void>? _closing;

  /// When each call that uses the handle now, or waits for it, is done.
  final Set<Future<void>> _calls = {};

  /// Frees what it points to, once the calls made before are done. Closing it twice is safe.
  Future<void> close() => _closing ??= _free();

  Future<void> _free() async {
    if (_calls.isNotEmpty) {
      await Future.wait(_calls);
    }
    if (_pointer != nullptr) {
      _finalizer.detach(this);
      _freeNow(_pointer);
    }
  }
}

/// Where a handle points, which can be sent to another isolate, as the handle cannot. None is 0.
int getAddress(NativeHandle? handle) {
  if (handle == null) {
    return 0;
  }
  if (handle._closing != null) {
    throw StateError('the ${handle.runtimeType} is closed');
  }
  return handle._pointer.address;
}

/// Does a call that is soon done, here. It is refused while a longer one uses one of its handles.
///
/// The caller must have the handles as parameters: Dart frees no `Finalizable` one before the function returns.
Result runNow<Result>(List<NativeHandle?> handles, Result Function() call) {
  for (final handle in handles.nonNulls) {
    if (!handle._isShared && handle._calls.isNotEmpty) {
      throw StateError('the ${handle.runtimeType} is in use by a call that is not done');
    }
  }
  return call();
}

/// Does a call that may take long in an isolate of its own, once the calls before it that use its handles are
/// done. As each call takes its place with all its handles at once, no two wait for each other.
Future<Result> runApart<Result>(List<NativeHandle?> handles, Result Function() call) async {
  final used = handles.nonNulls.toSet();
  final before = [
    for (final handle in used)
      if (!handle._isShared) ...handle._calls,
  ];
  final done = Completer<void>();
  for (final handle in used) {
    handle._calls.add(done.future);
  }
  try {
    await Future.wait(before);
    return await Isolate.run(call);
  } finally {
    for (final handle in used) {
      handle._calls.remove(done.future);
    }
    done.complete();
  }
}
