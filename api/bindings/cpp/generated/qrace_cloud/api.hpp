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

#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include <qrace_cloud.h>
#include <qrace_cloud/error.hpp>

#include "enums.hpp"
#include "handles.hpp"
#include "runtime.hpp"
#include "structs.hpp"

namespace qrace_cloud::generated {

/// The version of the library this was generated from.
inline constexpr const char* version = "2027.1.0-rc.5";

inline void check(::QraceCloudStatus status) {
    if (status == 0) {
        return;
    }
    const std::string message = from_native<std::optional<std::string>>(::qrace_cloud_last_error_message()).value_or("");
    throw ::qrace::cloud::detail::LibraryError(
        static_cast<std::int32_t>(status),
        message,
        0,
        0,
        std::nullopt
    );
}

inline std::optional<std::string> take_text(char* text) {
    const std::unique_ptr<char, void (*)(char*)> owner(text, ::qrace_cloud_free_string);
    return from_native<std::optional<std::string>>(text);
}

/// Asks for an operation by its name, such as `list_devices`, and gives what the cloud answers.
///
/// `arguments` is a JSON object with the arguments by name, or null for none. `answer` is the text of JSON: `null` if the
/// cloud only says that it is done. Free it with `qrace_cloud_free_string`.
inline std::optional<std::string> call(
    const Client& client,
    const std::optional<std::string>& operation,
    const std::optional<std::string>& arguments
) {
    Arena arena;
    auto* client_native = client.get();
    const auto operation_native = to_native(operation, arena);
    const auto arguments_native = to_native(arguments, arena);
    char* answer_native = nullptr;
    check(::qrace_cloud_call(client_native, operation_native, arguments_native, &answer_native));
    return take_text(answer_native);
}

/// Makes ready to ask the cloud at an address, such as `https://cloud.example.com`. Nothing is asked yet.
///
/// The address may be without `https` on this machine only, as anyone on the way could read the token. `token` may be
/// null: without one, a cloud can be asked little. Free the client with `qrace_cloud_client_free`.
inline Client connect(const std::optional<std::string>& url, const std::optional<std::string>& token) {
    Arena arena;
    const auto url_native = to_native(url, arena);
    const auto token_native = to_native(token, arena);
    ::QraceCloudClient* client_native = nullptr;
    check(::qrace_cloud_connect(url_native, token_native, &client_native));
    return Client(client_native);
}

/// Makes a token of a user, for whoever runs a cloud and needs no login. The cloud may be running, or not.
///
/// `config` is the text of the cloud's configuration, `email` that of the user, who is created if there is none, and `days`
/// how long the token lives. The token runs jobs in the project that is the user's alone; if `is_for_everything`, it does
/// all that the user may instead. Free it with `qrace_cloud_free_string`.
inline std::optional<std::string> create_token(
    const std::optional<std::string>& config,
    const std::optional<std::string>& email,
    bool is_for_everything,
    std::uint32_t days
) {
    Arena arena;
    const auto config_native = to_native(config, arena);
    const auto email_native = to_native(email, arena);
    const auto is_for_everything_native = to_native(is_for_everything, arena);
    const auto days_native = to_native(days, arena);
    char* token_native = nullptr;
    check(::qrace_cloud_create_token(config_native, email_native, is_for_everything_native, days_native, &token_native));
    return take_text(token_native);
}

/// Asks for an operation as `qrace_cloud_call` does, and writes what the cloud gives into a file, such as all that a job
/// measured, with `get_data`. If it fails, no file is left.
inline void download(
    const Client& client,
    const std::optional<std::string>& operation,
    const std::optional<std::string>& arguments,
    const std::optional<std::string>& file
) {
    Arena arena;
    auto* client_native = client.get();
    const auto operation_native = to_native(operation, arena);
    const auto arguments_native = to_native(arguments, arena);
    const auto file_native = to_native(file, arena);
    check(::qrace_cloud_download(client_native, operation_native, arguments_native, file_native));
}

/// The version of the library. The library owns it: do not free it.
inline std::optional<std::string> get_version() {
    const auto returned = ::qrace_cloud_get_version();
    return from_native<std::optional<std::string>>(returned);
}

/// Lists the operations that a cloud can be asked for, as a JSON array of objects: the `name` of each, what it `does`, the
/// names of the arguments that it `takes`, and whether it `gives` `nothing`, a `value` or a `file`. Free it with
/// `qrace_cloud_free_string`.
inline std::optional<std::string> list_operations() {
    char* operations_native = nullptr;
    check(::qrace_cloud_list_operations(&operations_native));
    return take_text(operations_native);
}

/// The address of a cloud, as its configuration has it. The library owns it: do not free it. It is valid until the cloud is
/// freed.
inline std::optional<std::string> server_get_url(const Server& server) {
    auto* server_native = server.get();
    Native<std::optional<std::string>> url_native{};
    check(::qrace_cloud_server_get_url(server_native, &url_native));
    return from_native<std::optional<std::string>>(url_native);
}

/// Starts a cloud, which is served until `qrace_cloud_server_stop`. Free it with `qrace_cloud_server_free`.
///
/// `config` is the text of a configuration file, in TOML. See docs/configuration.md. It writes no log: run the program
/// `qrace cloud start` for a cloud that is to stay.
inline Server server_start(const std::optional<std::string>& config) {
    Arena arena;
    const auto config_native = to_native(config, arena);
    ::QraceCloudServer* server_native = nullptr;
    check(::qrace_cloud_server_start(config_native, &server_native));
    return Server(server_native);
}

/// Stops a cloud, and returns once it has answered what it has begun, after 10 seconds at most. One that is stopped stays so.
inline void server_stop(const Server& server) {
    auto* server_native = server.get();
    check(::qrace_cloud_server_stop(server_native));
}

}  // namespace qrace_cloud::generated
