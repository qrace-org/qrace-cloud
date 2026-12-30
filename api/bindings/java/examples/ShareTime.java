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

import java.util.Map;
import qrace.cloud.Cloud;
import qrace.cloud.CloudException;
import qrace.cloud.CloudServer;
import qrace.cloud.ErrorKind;

/**
 * Starts a cloud on this machine, and shares time on its devices as an administrator. It is given a folder for its files,
 * and a port.
 */
public class ShareTime {
    public static void main(String[] args) {
        String config = writeConfig(args[0], args[1]);
        try (var server = new CloudServer(config)) {
            // She does all that she may from here, as if she had signed in.
            String token = CloudServer.createToken(config, "ada@example.com", 30, true);
            try (var cloud = new Cloud(server.getUrl(), token)) {
                shareTime(cloud);
            }
        }
    }

    /** Writes the configuration of a cloud on a port of this machine, with its files in a folder. */
    private static String writeConfig(String folder, String port) {
        return """
            server = { url = "http://127.0.0.1:%2$s", address = "127.0.0.1:%2$s", folder = "%1$s/files" }
            database.url = "sqlite://%1$s/cloud.db"
            accounts.admins = ["ada@example.com"]
            """.formatted(folder, port);
    }

    /** Makes a project in a cloud, and prints it and what the cloud says of one that is not there. */
    private static void shareTime(Cloud cloud) {
        var wish = Map.of("name", "Bell pairs", "owner_email", "ada@example.com", "qpu_seconds", 60);
        var project = (Map<?, ?>) cloud.call("create_project", wish);
        System.out.println(project.get("name") + " has " + project.get("qpu_seconds") + " seconds");
        try {
            cloud.call("get_project", Map.of("id", "none"));
        } catch (CloudException error) {
            if (error.getKind() != ErrorKind.NOT_FOUND) {
                throw error;
            }
            System.out.println("refused: " + error.getMessage());
        }
    }
}
