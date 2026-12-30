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

package qrace.cloud.tests;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.stream.IntStream;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;
import org.junit.jupiter.api.io.TempDir;
import qrace.cloud.Cloud;
import qrace.cloud.CloudException;
import qrace.cloud.CloudServer;
import qrace.cloud.ErrorKind;
import qrace.cloud.Operation;
import qrace.cloud.tests.utils.OwnCloud;

/** A program, a cloud of its own, and what goes between them. */
class CloudTests {
    private static final Path EXAMPLE = Path.of("../examples/ShareTime.java");

    @TempDir
    private Path folder;

    private OwnCloud own;

    @BeforeEach
    void prepareCloud() throws IOException {
        own = OwnCloud.prepare(folder);
    }

    @Test
    void a_program_asks_a_cloud() {
        try (var server = own.serve(); var cloud = own.connectAsAdmin(server)) {
            var project = askForMap(cloud, "create_project", Map.of("name", "Notes ♫", "owner_email", OwnCloud.ADMIN));
            var id = project.get("id");

            var changed = askForMap(cloud, "change_project", Map.of("id", id, "description", "On the engine"));
            var listed = askForMap(cloud, "list_projects", Map.of("all", true, "limit", 1));
            var deleted = cloud.call("delete_project", Map.of("id", id));

            assertEquals("Notes ♫", changed.get("name"));
            assertEquals("On the engine", changed.get("description"));
            assertEquals(1, ((List<?>) listed.get("data")).size());
            assertNull(deleted);
        }
    }

    @Test
    void circuits_are_checked_before_there_is_a_job() {
        try (var server = own.serve(); var cloud = own.connectAsAdmin(server)) {
            var project = askForMap(cloud, "create_project",
                Map.of("name", "Bell pairs", "owner_email", OwnCloud.ADMIN, "qpu_seconds", 60));
            var params = Map.of("circuits", List.of(Map.of("name", "bell", "qasm", "h $0")), "shots", 1);
            var check = Map.of("name", "loke", "project_id", project.get("id"), "params", params);

            assertRefused(ErrorKind.NOT_FOUND, "there is no device", () -> cloud.call("check_circuits", check));
        }
    }

    @Test
    void what_a_cloud_gives_goes_into_a_file() throws IOException {
        try (var server = own.serve(); var cloud = own.connectAsAdmin(server)) {
            Path file = folder.resolve("me.json");

            cloud.download("get_my_data", file);

            assertTrue(Files.readString(file).contains(OwnCloud.ADMIN));
        }
    }

    @Test
    void a_failure_says_what_and_why() {
        try (var server = own.serve(); var cloud = own.connectAsAdmin(server)) {
            Map<String, String> none = Map.of("id", "none");
            Path missing = folder.resolve("missing/me.json");

            assertRefused(ErrorKind.NOT_FOUND, "there is no project", () -> cloud.call("get_project", none));
            assertRefused(ErrorKind.INVALID_INPUT, "no operation", () -> cloud.call("get_projcet"));
            assertRefused(ErrorKind.INVALID_INPUT, "it takes id", () -> cloud.call("get_project", Map.of("nam", 1)));
            assertRefused(ErrorKind.INVALID_INPUT, "download it", () -> cloud.call("get_data", none));
            assertRefused(ErrorKind.IO, "", () -> cloud.download("get_my_data", missing));
        }
    }

    @Test
    void the_operations_say_what_they_take() {
        Operation operation = Cloud.listOperations().stream()
            .filter(listed -> listed.name().equals("get_data")).findFirst().orElseThrow();

        assertEquals(List.of("id"), operation.takes());
        assertEquals("file", operation.gives());
        assertFalse(operation.does().isEmpty());
    }

    @Test
    void a_token_is_for_jobs_unless_it_is_for_everything() {
        try (var server = own.serve();
                var cloud = new Cloud(server.getUrl(), CloudServer.createToken(own.config(), "ada@example.com"));
                var stranger = new Cloud(server.getUrl())) {
            assertEquals(List.of(), askForMap(cloud, "list_jobs", Map.of()).get("data"));
            assertRefused(ErrorKind.FORBIDDEN, "", () -> cloud.call("list_projects"));
            assertRefused(ErrorKind.UNAUTHENTICATED, "", () -> stranger.call("list_jobs"));
        }
    }

    @Test
    void a_cloud_is_there_until_it_is_stopped() {
        try (var server = own.serve(); var cloud = new Cloud(server.getUrl())) {
            var asked = askForMap(cloud, "get_health", Map.of());
            assertRefused(ErrorKind.UNAVAILABLE, "cannot serve on", own::serve);

            server.stop();
            server.stop();

            assertEquals("ok", asked.get("status"));
            assertRefused(ErrorKind.UNAVAILABLE, "", () -> cloud.call("get_health"));
        }
    }

    @Test
    void a_configuration_that_makes_no_sense_is_refused() {
        assertRefused(ErrorKind.INVALID_INPUT, "port", () -> new CloudServer("port = 1"));
    }

    @Test
    void what_is_told_a_cloud_comes_back_as_it_was() {
        try (var server = own.serve(); var cloud = own.connectAsAdmin(server)) {
            String body = "a \"quote\", a \\ and\n\ta 🎵 \u0001";
            Map<String, Object> notice = Map.of("title", "Notes", "body", body, "emails", List.of(OwnCloud.ADMIN));

            var told = (Map<?, ?>) ((List<?>) cloud.call("announce", notice)).getFirst();

            assertEquals(body, told.get("body"));
            assertEquals(false, told.get("is_for_everyone"));
        }
    }

    @Test
    void what_json_has_no_value_for_is_refused() {
        try (var cloud = new Cloud("http://127.0.0.1:1")) {
            for (Object value : List.of(Double.NaN, Float.POSITIVE_INFINITY, new Object())) {
                assertThrows(IllegalArgumentException.class, () -> cloud.call("get_project", Map.of("id", value)));
            }
        }
    }

    @Test
    void several_threads_ask_with_one_client() {
        try (var server = own.serve(); var cloud = own.connectAsAdmin(server)) {
            Object[] emails = new Object[8];

            IntStream.range(0, emails.length).parallel()
                .forEach(i -> emails[i] = askForMap(cloud, "get_me", Map.of()).get("email"));

            assertEquals(Collections.nCopies(emails.length, OwnCloud.ADMIN), Arrays.asList(emails));
        }
    }

    @Test
    void a_client_that_is_closed_is_refused() {
        var cloud = new Cloud("http://127.0.0.1:1");

        cloud.close();
        cloud.close();

        assertThrows(IllegalStateException.class, () -> cloud.call("get_health"));
    }

    @Test
    void a_text_with_a_zero_character_is_refused() {
        assertThrows(IllegalArgumentException.class, () -> new Cloud("http://127.0.0.1:1\0"));
        assertThrows(IllegalArgumentException.class, () -> new CloudServer("\0"));
    }

    @Test
    void the_example_shares_time() throws Exception {
        String java = Path.of(System.getProperty("java.home"), "bin", "java").toString();
        String jar = Path.of(Cloud.class.getProtectionDomain().getCodeSource().getLocation().toURI()).toString();
        var command = List.of(
            java, "--enable-native-access=ALL-UNNAMED", "--class-path", jar, EXAMPLE.toString(),
            folder.toString(), Integer.toString(own.port()));

        Process process = new ProcessBuilder(command).redirectErrorStream(true).start();
        String printed = new String(process.getInputStream().readAllBytes());

        assertEquals("Bell pairs has 60.0 seconds\nrefused: there is no project\n", printed);
        assertEquals(0, process.waitFor());
    }

    /** Asks for what a cloud answers with an object. */
    private static Map<?, ?> askForMap(Cloud cloud, String operation, Map<String, ?> arguments) {
        return (Map<?, ?>) cloud.call(operation, arguments);
    }

    /** Checks that a call throws an exception of a kind, and with these words in it. */
    private static void assertRefused(ErrorKind kind, String words, Executable call) {
        var error = assertThrows(CloudException.class, call);
        assertEquals(kind, error.getKind());
        assertTrue(error.getMessage().contains(words), error.getMessage());
    }
}
