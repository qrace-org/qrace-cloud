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
//
// Generated from the abi.json of qrace_cloud by qrace-control-bindgen. Do not edit.

package qrace.cloud.generated;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_BOOLEAN;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static java.lang.foreign.ValueLayout.JAVA_DOUBLE;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;
import static java.lang.foreign.ValueLayout.JAVA_SHORT;

import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.lang.invoke.MethodHandle;

/** The functions of qrace_cloud_ffi, version 2027.1.0-rc.5. */
public final class QraceCloudApi {
    /** The version of the library this was generated from. */
    public static final String VERSION = "2027.1.0-rc.5";

    private QraceCloudApi() {
    }

    /**
     * Asks for an operation by its name, such as `list_devices`, and gives what the cloud answers.
     *
     * `arguments` is a JSON object with the arguments by name, or null for none. `answer` is the text of JSON: `null` if the
     * cloud only says that it is done. Free it with `qrace_cloud_free_string`.
     */
    public static String call(QraceCloudClient client, String operation, String arguments) {
        try (Arena arena = Arena.ofConfined(); Memory.Uses uses = new Memory.Uses(client)) {
            MemorySegment clientNative = uses.getPointer(client);
            MemorySegment answerNative = arena.allocate(8L, 8L);
            check(Native.qrace_cloud_call(clientNative, Memory.text(arena, operation), Memory.text(arena, arguments), answerNative));
            return takeText(answerNative.get(ADDRESS, 0));
        }
    }

    /**
     * Makes ready to ask the cloud at an address, such as `https://cloud.example.com`. Nothing is asked yet.
     *
     * The address may be without `https` on this machine only, as anyone on the way could read the token. `token` may be
     * null: without one, a cloud can be asked little. Free the client with `qrace_cloud_client_free`.
     */
    public static QraceCloudClient connect(String url, String token) {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment clientNative = arena.allocate(8L, 8L);
            check(Native.qrace_cloud_connect(Memory.text(arena, url), Memory.text(arena, token), clientNative));
            return new QraceCloudClient(clientNative.get(ADDRESS, 0));
        }
    }

    /**
     * Makes a token of a user, for whoever runs a cloud and needs no login. The cloud may be running, or not.
     *
     * `config` is the text of the cloud's configuration, `email` that of the user, who is created if there is none, and `days`
     * how long the token lives. The token runs jobs in the project that is the user's alone; if `is_for_everything`, it does
     * all that the user may instead. Free it with `qrace_cloud_free_string`.
     */
    public static String createToken(String config, String email, boolean isForEverything, long days) {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment tokenNative = arena.allocate(8L, 8L);
            check(Native.qrace_cloud_create_token(Memory.text(arena, config), Memory.text(arena, email), isForEverything, Memory.toU32(days), tokenNative));
            return takeText(tokenNative.get(ADDRESS, 0));
        }
    }

    /**
     * Asks for an operation as `qrace_cloud_call` does, and writes what the cloud gives into a file, such as all that a job
     * measured, with `get_data`. If it fails, no file is left.
     */
    public static void download(QraceCloudClient client, String operation, String arguments, String file) {
        try (Arena arena = Arena.ofConfined(); Memory.Uses uses = new Memory.Uses(client)) {
            MemorySegment clientNative = uses.getPointer(client);
            check(Native.qrace_cloud_download(clientNative, Memory.text(arena, operation), Memory.text(arena, arguments), Memory.text(arena, file)));
        }
    }

    /**
     * The version of the library. The library owns it: do not free it.
     */
    public static String getVersion() {
        return Memory.readText(Native.qrace_cloud_get_version());
    }

    /**
     * Lists the operations that a cloud can be asked for, as a JSON array of objects: the `name` of each, what it `does`, the
     * names of the arguments that it `takes`, and whether it `gives` `nothing`, a `value` or a `file`. Free it with
     * `qrace_cloud_free_string`.
     */
    public static String listOperations() {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment operationsNative = arena.allocate(8L, 8L);
            check(Native.qrace_cloud_list_operations(operationsNative));
            return takeText(operationsNative.get(ADDRESS, 0));
        }
    }

    /**
     * The address of a cloud, as its configuration has it. The library owns it: do not free it. It is valid until the cloud is
     * freed.
     */
    public static String serverGetUrl(QraceCloudServer server) {
        try (Arena arena = Arena.ofConfined(); Memory.Uses uses = new Memory.Uses(server)) {
            MemorySegment serverNative = uses.getPointer(server);
            MemorySegment urlNative = arena.allocate(8L, 8L);
            check(Native.qrace_cloud_server_get_url(serverNative, urlNative));
            return Memory.readText(urlNative.get(ADDRESS, 0));
        }
    }

    /**
     * Starts a cloud, which is served until `qrace_cloud_server_stop`. Free it with `qrace_cloud_server_free`.
     *
     * `config` is the text of a configuration file, in TOML. See docs/configuration.md. It writes no log: run the program
     * `qrace cloud start` for a cloud that is to stay.
     */
    public static QraceCloudServer serverStart(String config) {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment serverNative = arena.allocate(8L, 8L);
            check(Native.qrace_cloud_server_start(Memory.text(arena, config), serverNative));
            return new QraceCloudServer(serverNative.get(ADDRESS, 0));
        }
    }

    /**
     * Stops a cloud, and returns once it has answered what it has begun, after 10 seconds at most. One that is stopped stays so.
     */
    public static void serverStop(QraceCloudServer server) {
        try (Memory.Uses uses = new Memory.Uses(server)) {
            MemorySegment serverNative = uses.getPointer(server);
            check(Native.qrace_cloud_server_stop(serverNative));
        }
    }

    private static void check(int status) {
        if (status == 0) {
            return;
        }
        String message = Memory.readText(Native.qrace_cloud_last_error_message());
        long line = 0;
        long column = 0;
        String detail = null;
        throw new qrace.cloud.CloudException(QraceCloudStatus.of(status), message == null ? "" : message, line, column, detail);
    }

    private static String takeText(MemorySegment text) {
        String read = Memory.readText(text);
        Native.qrace_cloud_free_string(text);
        return read;
    }
}
