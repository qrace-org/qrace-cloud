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

package qrace.cloud;

import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import qrace.cloud.generated.QraceCloudApi;
import qrace.cloud.generated.QraceCloudClient;

/** A cloud at an address, asked with the token of one user. Several threads may use one at once. */
public final class Cloud implements AutoCloseable {
    static {
        NativeLibrary.load();
    }

    private final QraceCloudClient handle;

    /** Makes ready to ask the cloud at an address without a token, which can be asked little. */
    public Cloud(String url) {
        handle = QraceCloudApi.connect(Arguments.checkText(url, "url"), null);
    }

    /**
     * Makes ready to ask a cloud. Nothing is asked yet.
     *
     * @param url The address, such as {@code https://cloud.example.com}. It may be without {@code https} on this machine
     *     only, as anyone on the way could read the token.
     * @param token The token of the user.
     */
    public Cloud(String url, String token) {
        handle = QraceCloudApi.connect(Arguments.checkText(url, "url"), Arguments.checkText(token, "token"));
    }

    /** Lists what a cloud can be asked. */
    public static List<Operation> listOperations() {
        List<?> operations = (List<?>) Json.read(QraceCloudApi.listOperations());
        return operations.stream().map(operation -> readOperation((Map<?, ?>) operation)).toList();
    }

    /** Is {@link #call(String, Map)} for an operation that needs no arguments. */
    public Object call(String operation) {
        return call(operation, Map.of());
    }

    /**
     * Asks for an operation: {@code cloud.call("get_device", Map.of("name", "loke"))}.
     *
     * @param operation Its name, one of those that {@link #listOperations} has.
     * @param arguments What it takes, by name. A value is null, a text, a number, a boolean, or a list or a map of these.
     * @return What the cloud answers, or null if it only says that it is done. An object is a {@code Map<String, Object>},
     *     an array a {@code List<Object>}, and a number a {@code Long}, or a {@code Double} if it has a point.
     * @throws CloudException If there is no such operation, or the cloud does not do it.
     */
    public Object call(String operation, Map<String, ?> arguments) {
        Arguments.checkText(operation, "operation");
        return Json.read(QraceCloudApi.call(handle, operation, Json.write(arguments)));
    }

    /** Is {@link #download(String, Path, Map)} for an operation that needs no arguments. */
    public void download(String operation, Path file) {
        download(operation, file, Map.of());
    }

    /**
     * Asks as {@link #call(String, Map)} does, and writes what the cloud gives into a file, such as all that a job
     * measured, with {@code get_data}. If it fails, no file is left.
     */
    public void download(String operation, Path file, Map<String, ?> arguments) {
        Arguments.checkText(operation, "operation");
        QraceCloudApi.download(handle, operation, Json.write(arguments), file.toString());
    }

    /** Gives the memory of the client back, once the calls that use it are done. */
    @Override
    public void close() {
        handle.close();
    }

    /** Reads an operation from what JSON has of it. */
    private static Operation readOperation(Map<?, ?> operation) {
        List<String> takes = ((List<?>) operation.get("takes")).stream().map(String.class::cast).toList();
        return new Operation(
            (String) operation.get("name"), (String) operation.get("does"), takes, (String) operation.get("gives"));
    }
}
