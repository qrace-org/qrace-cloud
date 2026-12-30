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

#include <filesystem>
#include <string>
#include <thread>
#include <vector>

#include <qrace_cloud.hpp>

#include "utils/files.hpp"
#include "utils/own_cloud.hpp"
#include "utils/testing.hpp"

/// Checks that a call is refused with an error of a kind that says some words.
template <typename Call>
void require_refused(const Call& call, qrace::cloud::ErrorKind kind, const std::string& words) {
    const auto error = require_throws<qrace::cloud::Error>(call);
    require(error.kind() == kind, "it is of another kind: " + std::string(error.what()));
    require_contains(error.what(), words);
}

/// Gives the id that a cloud has given what it answers with.
inline std::string get_id(const std::string& answer) {
    const std::string key = "\"id\":\"";
    const std::size_t start = answer.find(key) + key.size();
    return answer.substr(start, answer.find('"', start) - start);
}

inline std::vector<Test> cloud_tests() {
    using namespace qrace::cloud;
    return {
        {"a program asks a cloud", [] {
            const OwnCloud own;

            const std::string project =
                own.cloud.call("create_project", R"({"name": "Notes ♫", "owner_email": "root@example.com"})");
            const std::string id = get_id(project);
            const std::string changed =
                own.cloud.call("change_project", R"({"id": ")" + id + R"(", "description": "On the engine"})");
            const std::string listed = own.cloud.call("list_projects", R"({"all": true, "limit": 1})");
            const std::string deleted = own.cloud.call("delete_project", R"({"id": ")" + id + R"("})");

            require_contains(changed, R"("name":"Notes ♫")");
            require_contains(changed, R"("description":"On the engine")");
            require_equal(1, count_parts(listed, "\"id\":"));
            require_equal(std::string("null"), deleted);
        }},
        {"circuits are checked before there is a job", [] {
            const OwnCloud own;
            const std::string id = get_id(own.cloud.call(
                "create_project", R"({"name": "Bell pairs", "owner_email": "root@example.com", "qpu_seconds": 60})"));
            const std::string check = R"({"name": "loke", "project_id": ")" + id +
                                      R"(", "params": {"circuits": [{"name": "bell", "qasm": "h $0"}], "shots": 1}})";

            require_refused(
                [&] { own.cloud.call("check_circuits", check); }, ErrorKind::not_found, "there is no device");
        }},
        {"several threads ask with one client", [] {
            const OwnCloud own;
            std::vector<std::string> answers(4);

            std::vector<std::thread> threads;
            for (std::string& answer : answers) {
                threads.emplace_back([&own, &answer] { answer = own.cloud.call("get_me"); });
            }
            for (std::thread& thread : threads) {
                thread.join();
            }

            for (const std::string& answer : answers) {
                require_contains(answer, "root@example.com");
            }
        }},
        {"what a cloud gives goes into a file", [] {
            const OwnCloud own;
            const std::filesystem::path file = own.folder.path() / "me.json";

            own.cloud.download("get_my_data", file);

            require_contains(read_file(file), "root@example.com");
        }},
        {"a failure says what and why", [] {
            const OwnCloud own;
            const Cloud& cloud = own.cloud;

            require_refused(
                [&] { cloud.call("get_project", R"({"id": "none"})"); }, ErrorKind::not_found, "there is no project");
            require_refused([&] { cloud.call("get_projcet"); }, ErrorKind::invalid_input, "no operation");
            require_refused(
                [&] { cloud.call("get_project", R"({"nam": 1})"); }, ErrorKind::invalid_input, "it takes id");
            require_refused(
                [&] { cloud.call("get_data", R"({"id": "none"})"); }, ErrorKind::invalid_input, "download it");
        }},
        {"a token is for jobs unless it is for everything", [] {
            const OwnCloud own;
            TokenOptions options;
            options.days = 1;

            const Cloud cloud(own.server.url(), create_token(own.config, "ada@example.com", options));

            require_contains(cloud.call("list_jobs"), R"("data":[])");
            require_refused([&] { cloud.call("list_projects"); }, ErrorKind::forbidden, "");
            require_refused([&] { Cloud(own.server.url()).call("list_jobs"); }, ErrorKind::unauthenticated, "");
        }},
        {"a cloud is there until it is stopped", [] {
            OwnCloud own;
            const Cloud cloud(own.server.url());

            require_contains(cloud.call("get_health"), R"("status":"ok")");
            require_refused([&] { CloudServer{own.config}; }, ErrorKind::unavailable, "cannot serve on");
            own.server.stop();
            own.server.stop();

            require_refused([&] { cloud.call("get_health"); }, ErrorKind::unavailable, "");
        }},
        {"a configuration that makes no sense is refused", [] {
            require_refused([] { CloudServer("port = 1"); }, ErrorKind::invalid_input, "port");
        }},
        {"the operations say what they take", [] {
            const std::string operations = list_operations();

            const std::size_t start = operations.find(R"("name":"get_data")");
            require(start != std::string::npos, "get_data is not listed");
            const std::string get_data = operations.substr(start, operations.find('}', start) - start);
            require_contains(get_data, R"("takes":["id"])");
            require_contains(get_data, R"("gives":"file")");
        }},
    };
}
