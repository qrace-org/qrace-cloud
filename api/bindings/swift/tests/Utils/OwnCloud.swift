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

/// A cloud that is served in a folder of its own, and its administrator's way to it.
struct OwnCloud {
    let folder: String
    let config: String
    let server: CloudServer
    let cloud: Cloud

    /// Runs a test with a cloud of its own, which ends with the test.
    static func use(_ body: (OwnCloud) async throws -> Void) async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString).path
        try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(atPath: folder) }
        let config = writeConfig(folder: folder, port: findPort())
        let server = try await CloudServer(config: config)
        let token = try await createToken(config: config, email: "root@example.com", isForEverything: true)
        try await body(
            OwnCloud(folder: folder, config: config, server: server, cloud: Cloud(url: server.url, token: token)))
        try await server.stop()
    }
}

/// The configuration of a cloud that keeps its files in a folder.
private func writeConfig(folder: String, port: UInt16) -> String {
    """
    server = { url = "http://127.0.0.1:\(port)", address = "127.0.0.1:\(port)", folder = "\(folder)" }
    database.url = "sqlite://\(folder)/cloud.db"
    accounts.admins = ["root@example.com"]
    """
}

/// A port of this machine that was free a moment ago.
private func findPort() -> UInt16 {
    #if os(Linux)
        let taken = socket(AF_INET, Int32(SOCK_STREAM.rawValue), 0)
    #else
        let taken = socket(AF_INET, SOCK_STREAM, 0)
    #endif
    defer { close(taken) }
    var address = sockaddr_in()
    address.sin_family = sa_family_t(AF_INET)
    address.sin_addr.s_addr = UInt32(INADDR_LOOPBACK).bigEndian
    var size = socklen_t(MemoryLayout<sockaddr_in>.size)
    let isFound = withUnsafeMutablePointer(to: &address) { pointer in
        pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) {
            bind(taken, $0, size) == 0 && getsockname(taken, $0, &size) == 0
        }
    }
    precondition(isFound, "no port is free")
    return UInt16(bigEndian: address.sin_port)
}
