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
#include <string>

#include <qrace_cloud/detail/generated.hpp>

namespace qrace::cloud {

/// A cloud of one's own, served from when it is made until it is stopped or destroyed. It is for tests and trials, and
/// writes no log. One that is to stay is run by `qrace cloud start`. It can be moved, and not copied.
class CloudServer {
public:
    /// Starts a cloud by the text of a configuration file, in TOML.
    explicit CloudServer(const std::string& config)
        : handle_(generated::server_start(config)), url_(generated::server_get_url(handle_).value()) {}

    /// Gives the address of the cloud, as its configuration has it.
    const std::string& url() const {
        return url_;
    }

    /// Stops the cloud once it has answered what it has begun, for at most 10 seconds. One that is stopped stays so.
    void stop() {
        handle_.reset();
    }

private:
    generated::Server handle_;
    std::string url_;
};

/// What a token may be made with, beside whose it is.
struct TokenOptions {
    /// How long the token lives.
    std::uint32_t days = 30;
    /// Whether it does all that the user may, in place of running jobs in the project that is theirs alone.
    bool is_for_everything = false;
};

/// Makes a token of a user, for whoever runs a cloud and needs no login. `config` is the text of the cloud's
/// configuration: the cloud may be running, or not. The user of `email` is created if there is none. The cloud does not
/// keep the token.
inline std::string create_token(
    const std::string& config, const std::string& email, const TokenOptions& options = {}) {
    return generated::create_token(config, email, options.is_for_everything, options.days).value();
}

}  // namespace qrace::cloud
