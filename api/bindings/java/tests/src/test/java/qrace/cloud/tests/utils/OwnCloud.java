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

package qrace.cloud.tests.utils;

import java.io.IOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.nio.file.Path;
import qrace.cloud.Cloud;
import qrace.cloud.CloudServer;

/**
 * A cloud for a test, on a port that was free a moment ago.
 *
 * @param folder The folder of its files.
 * @param port Its port.
 */
public record OwnCloud(Path folder, int port) {
    public static final String ADMIN = "root@example.com";

    /** Makes one that is not started yet, with its files in a folder. */
    public static OwnCloud prepare(Path folder) throws IOException {
        try (var socket = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
            return new OwnCloud(folder, socket.getLocalPort());
        }
    }

    /** The text of its configuration. */
    public String config() {
        return """
            server = { url = "http://127.0.0.1:%2$d", address = "127.0.0.1:%2$d", folder = "%1$s" }
            database.url = "sqlite://%1$s/cloud.db"
            accounts.admins = ["%3$s"]
            """.formatted(folder, port, ADMIN);
    }

    /** Starts it. */
    public CloudServer serve() {
        return new CloudServer(config());
    }

    /** Makes a client of its administrator. */
    public Cloud connectAsAdmin(CloudServer server) {
        return new Cloud(server.getUrl(), CloudServer.createToken(config(), ADMIN, 1, true));
    }
}
