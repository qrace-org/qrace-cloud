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

#pragma once

#include <cstdint>
#include <optional>
#include <stdexcept>
#include <string>

namespace qrace::cloud {

/// Why a cloud did not do what it was asked, as a program may want to tell them apart.
enum class ErrorKind {
    /// What was asked makes no sense.
    invalid_input,
    /// The token is none that the cloud knows, or it has ended.
    unauthenticated,
    /// The user may not do that.
    forbidden,
    /// There is no such thing, or none that the user may see.
    not_found,
    /// It cannot be done as things are now.
    conflict,
    /// Too much was asked in a short time.
    too_many_requests,
    /// The cloud, a device or a database cannot be used now. It may work later.
    unavailable,
    /// A file could not be read or written.
    io,
    /// A fault of qrace-cloud's own.
    internal_error,
};

/// A cloud did not do what it was asked. `what()` says why, in the words of the cloud if it answered.
class Error : public std::runtime_error {
public:
    Error(const std::string& message, ErrorKind kind) : std::runtime_error(message), kind_(kind) {}

    /// Gives what kind of failure it is.
    ErrorKind kind() const {
        return kind_;
    }

private:
    ErrorKind kind_;
};

namespace detail {

/// The kind that a status of the C ABI stands for.
inline ErrorKind get_error_kind(std::int32_t status) {
    switch (status) {
    case 1: return ErrorKind::invalid_input;
    case 2: return ErrorKind::unauthenticated;
    case 3: return ErrorKind::forbidden;
    case 4: return ErrorKind::not_found;
    case 5: return ErrorKind::conflict;
    case 6: return ErrorKind::too_many_requests;
    case 7: return ErrorKind::unavailable;
    case 8: return ErrorKind::io;
    default: return ErrorKind::internal_error;
    }
}

/// The error of a status of the C ABI, which the generated layer throws.
class LibraryError : public Error {
public:
    LibraryError(
        std::int32_t status,
        const std::string& message,
        std::uint32_t /* line */,
        std::uint32_t /* column */,
        const std::optional<std::string>& /* detail */)
        : Error(message, get_error_kind(status)) {}
};

}  // namespace detail

}  // namespace qrace::cloud
