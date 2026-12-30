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

#include <netinet/in.h>
#include <sys/socket.h>
#include <unistd.h>

#include <stdexcept>
#include <string>

#include <qrace_cloud.hpp>

#include "files.hpp"

/// Gives a port of this machine that was free a moment ago.
inline int find_port() {
    const int taken = socket(AF_INET, SOCK_STREAM, 0);
    sockaddr_in address{};
    address.sin_family = AF_INET;
    address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    socklen_t size = sizeof address;
    auto* place = reinterpret_cast<sockaddr*>(&address);
    const bool is_found = bind(taken, place, size) == 0 && getsockname(taken, place, &size) == 0;
    close(taken);
    if (!is_found) {
        throw std::runtime_error("no port is free");
    }
    return ntohs(address.sin_port);
}

/// Writes the configuration of a cloud that keeps its files in a folder.
inline std::string write_config(const std::string& folder) {
    const std::string address = "127.0.0.1:" + std::to_string(find_port());
    return "server = { url = \"http://" + address + "\", address = \"" + address + "\", folder = \"" + folder + "\" }\n"
        + "database.url = \"sqlite://" + folder + "/cloud.db\"\n"
        + "accounts.admins = [\"root@example.com\"]\n";
}

/// Makes a token with which a user does all that they may.
inline std::string create_full_token(const std::string& config, const std::string& email) {
    qrace::cloud::TokenOptions options;
    options.is_for_everything = true;
    return qrace::cloud::create_token(config, email, options);
}

/// A cloud that is served, and its administrator's way to it.
struct OwnCloud {
    TemporaryFolder folder;
    std::string config = write_config(folder.path().string());
    qrace::cloud::CloudServer server{config};
    qrace::cloud::Cloud cloud{server.url(), create_full_token(config, "root@example.com")};
};
