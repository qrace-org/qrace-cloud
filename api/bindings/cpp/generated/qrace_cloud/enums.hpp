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

#pragma once

#include <stdexcept>

#include <qrace_cloud.h>

#include "runtime.hpp"

namespace qrace_cloud::generated {

/// What a function did: `QRACE_CLOUD_OK`, or why it failed, which `qrace_cloud_last_error_message` says.
enum class Status {
    ok = 0,
    /// What was asked makes no sense.
    invalid_input = 1,
    /// The token is none that the cloud knows, or it has ended.
    unauthenticated = 2,
    /// The user may not do that.
    forbidden = 3,
    /// There is no such thing, or none that the user may see.
    not_found = 4,
    /// It cannot be done as things are now.
    conflict = 5,
    /// Too much was asked in a short time.
    too_many_requests = 6,
    /// The cloud, a device, or the database of a cloud to be started cannot be used now. It may work later.
    unavailable = 7,
    /// A file cannot be read or written.
    io_error = 8,
    /// A fault in qrace-cloud itself.
    internal_error = 9,
};

template <>
struct Convert<Status> {
    using Native = ::QraceCloudStatus;

    static ::QraceCloudStatus to_native(Status value, Arena&) {
        switch (value) {
        case Status::ok:
            return ::QRACE_CLOUD_OK;
        case Status::invalid_input:
            return ::QRACE_CLOUD_INVALID_INPUT;
        case Status::unauthenticated:
            return ::QRACE_CLOUD_UNAUTHENTICATED;
        case Status::forbidden:
            return ::QRACE_CLOUD_FORBIDDEN;
        case Status::not_found:
            return ::QRACE_CLOUD_NOT_FOUND;
        case Status::conflict:
            return ::QRACE_CLOUD_CONFLICT;
        case Status::too_many_requests:
            return ::QRACE_CLOUD_TOO_MANY_REQUESTS;
        case Status::unavailable:
            return ::QRACE_CLOUD_UNAVAILABLE;
        case Status::io_error:
            return ::QRACE_CLOUD_IO_ERROR;
        case Status::internal_error:
            return ::QRACE_CLOUD_INTERNAL_ERROR;
        }
        throw std::invalid_argument("no value of Status is " + std::to_string(static_cast<int>(value)));
    }

    static Status from_native(::QraceCloudStatus native) {
        return static_cast<Status>(native);
    }
};

}  // namespace qrace_cloud::generated
