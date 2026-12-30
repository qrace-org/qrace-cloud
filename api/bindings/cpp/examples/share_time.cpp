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

// Starts a cloud on this machine, and shares time on its devices as an administrator.
//
//     share_time <folder for its files> <port>

#include <iostream>
#include <string>

#include <qrace_cloud.hpp>

namespace cloud = qrace::cloud;

/// Gives a field of a JSON object as it is written there. A program that reads more has a library for JSON.
std::string get_field(const std::string& object, const std::string& name) {
    const std::string key = "\"" + name + "\":";
    const std::size_t start = object.find(key) + key.size();
    return object.substr(start, object.find_first_of(",}", start) - start);
}

/// Makes a project in a cloud of one's own, and prints it.
void share_time(const std::string& folder, const std::string& port) {
    const std::string config = "server = { url = \"http://127.0.0.1:" + port + "\", address = \"127.0.0.1:" + port
        + "\", folder = \"" + folder + "/files\" }\n"
        + "database.url = \"sqlite://" + folder + "/cloud.db\"\n"
        + "accounts.admins = [\"ada@example.com\"]\n";
    const cloud::CloudServer server(config);

    // She does all that she may from here, as if she had signed in.
    cloud::TokenOptions options;
    options.is_for_everything = true;
    const cloud::Cloud client(server.url(), cloud::create_token(config, "ada@example.com", options));

    const std::string name = "Bell pairs";
    const std::string project = client.call(
        "create_project", R"({"name": ")" + name + R"(", "owner_email": "ada@example.com", "qpu_seconds": 60})");
    std::cout << name << " has " << get_field(project, "qpu_seconds") << " seconds\n";
    try {
        client.call("get_project", R"({"id": "none"})");
    } catch (const cloud::Error& error) {
        if (error.kind() != cloud::ErrorKind::not_found) {
            throw;
        }
        std::cout << "refused: " << error.what() << "\n";
    }
}

int main(int argument_count, char** arguments) {
    if (argument_count != 3) {
        std::cerr << "usage: share_time <folder> <port>\n";
        return 2;
    }
    share_time(arguments[1], arguments[2]);
}
