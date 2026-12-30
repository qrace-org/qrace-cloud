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

import Foundation
import QraceCloud
import Testing

/// A program, a cloud of its own, and what goes between them.
struct CloudTests {
    @Test("A program asks a cloud")
    func asks() async throws {
        try await OwnCloud.use { own in
            let project = try #require(
                try await own.cloud.call("create_project", ["name": "Notes ♫", "owner_email": "root@example.com"])
                    as? [String: Any])
            let id = try #require(project["id"] as? String)

            let changed = try await own.cloud.call("change_project", ["id": id, "description": "On the engine"])
            let listed = try await own.cloud.call("list_projects", ["all": true, "limit": 1])
            let deleted = try await own.cloud.call("delete_project", ["id": id])

            let fields = try #require(changed as? [String: Any])
            #expect(fields["name"] as? String == "Notes ♫")
            #expect(fields["description"] as? String == "On the engine")
            #expect(((listed as? [String: Any])?["data"] as? [Any])?.count == 1)
            #expect(deleted == nil)
        }
    }

    @Test("Circuits are checked before there is a job")
    func checksCircuits() async throws {
        try await OwnCloud.use { own in
            let project = try #require(
                try await own.cloud.call(
                    "create_project",
                    ["name": "Bell pairs", "owner_email": "root@example.com", "qpu_seconds": 60]) as? [String: Any])
            let id = try #require(project["id"] as? String)

            await expectRefused(.notFound, "there is no device") {
                let params: [String: any Sendable] = ["circuits": [["name": "bell", "qasm": "h $0"]], "shots": 1]
                _ = try await own.cloud.call(
                    "check_circuits", ["name": "loke", "project_id": id, "params": params])
            }
        }
    }

    @Test("Several tasks ask with one client")
    func asksAtOnce() async throws {
        try await OwnCloud.use { own in
            let cloud = own.cloud

            let emails = try await withThrowingTaskGroup(of: String?.self) { group in
                for _ in 0..<4 {
                    group.addTask { (try await cloud.call("get_me") as? [String: Any])?["email"] as? String }
                }
                return try await group.reduce(into: []) { $0.append($1) }
            }

            #expect(emails == Array(repeating: "root@example.com", count: 4))
        }
    }

    @Test("What a cloud gives goes into a file")
    func downloads() async throws {
        try await OwnCloud.use { own in
            let file = "\(own.folder)/me.json"

            try await own.cloud.download("get_my_data", to: file)

            let data = try Data(contentsOf: URL(fileURLWithPath: file))
            let written = try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
            #expect((written["user"] as? [String: Any])?["email"] as? String == "root@example.com")
        }
    }

    @Test("A failure says what and why")
    func fails() async throws {
        try await OwnCloud.use { own in
            await expectRefused(.notFound, "there is no project") {
                try await own.cloud.call("get_project", ["id": "none"])
            }
            await expectRefused(.invalidInput, "no operation") { try await own.cloud.call("get_projcet") }
            await expectRefused(.invalidInput, "it takes id") { try await own.cloud.call("get_project", ["nam": 1]) }
            await expectRefused(.invalidInput, "download it") {
                try await own.cloud.call("get_data", ["id": "none"])
            }
            await expectRefused(.invalidInput, "JSON") { try await own.cloud.call("get_project", ["id": Date()]) }
        }
    }

    @Test("A token is for jobs unless it is for everything")
    func limitsToken() async throws {
        try await OwnCloud.use { own in
            let token = try await createToken(config: own.config, email: "ada@example.com", days: 1)
            let cloud = try Cloud(url: own.server.url, token: token)

            let jobs = try await cloud.call("list_jobs") as? [String: Any]

            #expect((jobs?["data"] as? [Any])?.isEmpty == true)
            await expectRefused(.forbidden) { try await cloud.call("list_projects") }
            await expectRefused(.unauthenticated) { try await Cloud(url: own.server.url).call("list_jobs") }
            await expectRefused(.invalidInput, "-1 days") {
                _ = try await createToken(config: own.config, email: "ada@example.com", days: -1)
            }
        }
    }

    @Test("A cloud is there until it is stopped")
    func stops() async throws {
        try await OwnCloud.use { own in
            let cloud = try Cloud(url: own.server.url)

            let health = try await cloud.call("get_health") as? [String: Any]
            await expectRefused(.unavailable, "cannot serve on") { _ = try await CloudServer(config: own.config) }
            try await own.server.stop()
            try await own.server.stop()

            #expect(health?["status"] as? String == "ok")
            await expectRefused(.unavailable) { try await cloud.call("get_health") }
        }
    }

    @Test("A configuration that makes no sense is refused")
    func refusesConfig() async {
        await expectRefused(.invalidInput, "port") { _ = try await CloudServer(config: "port = 1") }
    }

    @Test("The operations say what they take")
    func listsOperations() throws {
        let getData = try #require(try listOperations().first { $0.name == "get_data" })

        #expect(getData.takes == ["id"])
        #expect(getData.gives == .file)
    }
}
