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

import QraceCloud

/// Makes a project in a cloud of one's own, and prints it.
func shareTime(folder: String, port: String) async throws {
    let config = """
        server = { url = "http://127.0.0.1:\(port)", address = "127.0.0.1:\(port)", folder = "\(folder)/files" }
        database.url = "sqlite://\(folder)/cloud.db"
        accounts.admins = ["ada@example.com"]
        """
    let server = try await CloudServer(config: config)
    // She does all that she may from here, as if she had signed in.
    let token = try await createToken(config: config, email: "ada@example.com", isForEverything: true)
    let cloud = try Cloud(url: server.url, token: token)

    let answer = try await cloud.call(
        "create_project", ["name": "Bell pairs", "owner_email": "ada@example.com", "qpu_seconds": 60])
    if let project = answer as? [String: Any], let name = project["name"] as? String,
        let seconds = project["qpu_seconds"] as? Double
    {
        print("\(name) has \(seconds) seconds")
    }
    do {
        try await cloud.call("get_project", ["id": "none"])
    } catch let error as CloudError where error.kind == .notFound {
        print("refused: \(error.message)")
    }
    try await server.stop()
}

try await shareTime(folder: CommandLine.arguments[1], port: CommandLine.arguments[2])
