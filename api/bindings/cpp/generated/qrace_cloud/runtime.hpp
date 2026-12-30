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

// What the rest of the layer is written with: how each kind of value crosses to C and back.
#pragma once

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <initializer_list>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

namespace qrace_cloud::generated {

/// Keeps the copies a call points C to until the call has returned.
class Arena {
public:
    template <typename T>
    T* allocate(std::size_t count) {
        std::shared_ptr<T[]> block(new T[count]());
        blocks.push_back(block);
        return block.get();
    }

private:
    std::vector<std::shared_ptr<void>> blocks;
};

/// How a value crosses to C and back. A number crosses as it is, and each enum and struct has
/// a `Convert` of its own.
template <typename T>
struct Convert {
    using Native = T;

    static T to_native(T value, Arena&) {
        return value;
    }

    static T from_native(T value) {
        return value;
    }
};

/// Text, or none: a null pointer in C.
template <>
struct Convert<std::optional<std::string>> {
    using Native = const char*;

    static const char* to_native(const std::optional<std::string>& text, Arena&) {
        if (!text) {
            return nullptr;
        }
        if (text->find('\0') != std::string::npos) {
            throw std::invalid_argument("a text has a zero byte in it, which is where C would end it");
        }
        return text->c_str();
    }

    static std::optional<std::string> from_native(const char* text) {
        if (text == nullptr) {
            return std::nullopt;
        }
        return std::string(text);
    }
};

template <typename T>
using Native = typename Convert<T>::Native;

template <typename T>
Native<T> to_native(const T& value, Arena& arena) {
    return Convert<T>::to_native(value, arena);
}

template <typename T>
T from_native(const Native<T>& native) {
    return Convert<T>::from_native(native);
}

/// A copy of the value for C to read. It points into the value, which must outlive it.
template <typename T>
const Native<T>* copy_value(const T& value, Arena& arena) {
    auto* copy = arena.allocate<Native<T>>(1);
    *copy = to_native(value, arena);
    return copy;
}

/// As `copy_value`, or a null pointer for none.
template <typename T>
const Native<T>* copy_optional(const std::optional<T>& value, Arena& arena) {
    return value ? copy_value(*value, arena) : nullptr;
}

/// The value C points to, or none for a null pointer.
template <typename T>
std::optional<T> read_optional(const Native<T>* native) {
    if (native == nullptr) {
        return std::nullopt;
    }
    return from_native<T>(*native);
}

/// A copy of the values for C to read, or a null pointer for none.
template <typename T>
const Native<T>* copy_array(const std::vector<T>& values, Arena& arena) {
    if (values.empty()) {
        return nullptr;
    }
    auto* copy = arena.allocate<Native<T>>(values.size());
    for (std::size_t i = 0; i < values.size(); i++) {
        copy[i] = to_native<T>(values[i], arena);
    }
    return copy;
}

/// The values C points to. A null pointer is no values, whatever the count.
template <typename T>
std::vector<T> read_array(const Native<T>* natives, std::size_t count) {
    std::vector<T> values;
    if (natives == nullptr) {
        return values;
    }
    values.reserve(count);
    for (std::size_t i = 0; i < count; i++) {
        values.push_back(from_native<T>(natives[i]));
    }
    return values;
}

/// Copies the values into an array that is in a struct of C.
template <typename T, std::size_t size>
void copy_in_place(const std::array<T, size>& values, Native<T> (&natives)[size], Arena& arena) {
    for (std::size_t i = 0; i < size; i++) {
        natives[i] = to_native<T>(values[i], arena);
    }
}

/// Copies the values to the start of an array that is in a struct of C.
template <typename T, std::size_t size>
void copy_in_place(const std::vector<T>& values, Native<T> (&natives)[size], Arena& arena) {
    if (values.size() > size) {
        throw std::invalid_argument(
            "an array holds " + std::to_string(values.size()) + " values, and takes at most " + std::to_string(size));
    }
    for (std::size_t i = 0; i < values.size(); i++) {
        natives[i] = to_native<T>(values[i], arena);
    }
}

/// The values of an array that is in a struct of C.
template <typename T, std::size_t size>
std::array<T, size> read_in_place(const Native<T> (&natives)[size]) {
    std::array<T, size> values;
    for (std::size_t i = 0; i < size; i++) {
        values[i] = from_native<T>(natives[i]);
    }
    return values;
}

/// The length that arrays share, each of which is that long or empty.
inline std::size_t get_length(const char* name, std::initializer_list<std::size_t> lengths) {
    std::size_t shared = 0;
    for (const std::size_t length : lengths) {
        if (length != 0 && shared != 0 && length != shared) {
            throw std::invalid_argument(
                std::string("the arrays that '") + name + "' counts differ in length: " + std::to_string(shared)
                + " and " + std::to_string(length));
        }
        shared = std::max(shared, length);
    }
    return shared;
}

}  // namespace qrace_cloud::generated
