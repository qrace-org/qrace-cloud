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

/** The functions of the library, as C declares them. */
@SuppressWarnings("restricted")
final class Native {
    private static final Linker LINKER = Linker.nativeLinker();

    /**
     * The library: the file the system property `qrace.cloud.library` names, or else the one of the
     * library's name that the system finds.
     */
    private static final SymbolLookup LIBRARY = SymbolLookup.libraryLookup(
        System.getProperty("qrace.cloud.library", System.mapLibraryName("qrace_cloud_ffi")), Arena.global());

    private Native() {
    }

    private static MethodHandle find(String name, FunctionDescriptor descriptor) {
        return LINKER.downcallHandle(LIBRARY.find(name).orElseThrow(), descriptor);
    }

    private static final MethodHandle qrace_cloud_call_handle = find("qrace_cloud_call", FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS, ADDRESS, ADDRESS));

    static int qrace_cloud_call(MemorySegment client, MemorySegment operation, MemorySegment arguments, MemorySegment answer) {
        try {
            return (int) qrace_cloud_call_handle.invokeExact(client, operation, arguments, answer);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_client_free_handle = find("qrace_cloud_client_free", FunctionDescriptor.ofVoid(ADDRESS));

    static void qrace_cloud_client_free(MemorySegment client) {
        try {
            qrace_cloud_client_free_handle.invokeExact(client);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_connect_handle = find("qrace_cloud_connect", FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS, ADDRESS));

    static int qrace_cloud_connect(MemorySegment url, MemorySegment token, MemorySegment client) {
        try {
            return (int) qrace_cloud_connect_handle.invokeExact(url, token, client);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_create_token_handle = find("qrace_cloud_create_token", FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS, JAVA_BOOLEAN, JAVA_INT, ADDRESS));

    static int qrace_cloud_create_token(MemorySegment config, MemorySegment email, boolean isForEverything, int days, MemorySegment token) {
        try {
            return (int) qrace_cloud_create_token_handle.invokeExact(config, email, isForEverything, days, token);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_download_handle = find("qrace_cloud_download", FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS, ADDRESS, ADDRESS));

    static int qrace_cloud_download(MemorySegment client, MemorySegment operation, MemorySegment arguments, MemorySegment file) {
        try {
            return (int) qrace_cloud_download_handle.invokeExact(client, operation, arguments, file);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_free_string_handle = find("qrace_cloud_free_string", FunctionDescriptor.ofVoid(ADDRESS));

    static void qrace_cloud_free_string(MemorySegment text) {
        try {
            qrace_cloud_free_string_handle.invokeExact(text);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_get_version_handle = find("qrace_cloud_get_version", FunctionDescriptor.of(ADDRESS));

    static MemorySegment qrace_cloud_get_version() {
        try {
            return (MemorySegment) qrace_cloud_get_version_handle.invokeExact();
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_last_error_message_handle = find("qrace_cloud_last_error_message", FunctionDescriptor.of(ADDRESS));

    static MemorySegment qrace_cloud_last_error_message() {
        try {
            return (MemorySegment) qrace_cloud_last_error_message_handle.invokeExact();
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_list_operations_handle = find("qrace_cloud_list_operations", FunctionDescriptor.of(JAVA_INT, ADDRESS));

    static int qrace_cloud_list_operations(MemorySegment operations) {
        try {
            return (int) qrace_cloud_list_operations_handle.invokeExact(operations);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_server_free_handle = find("qrace_cloud_server_free", FunctionDescriptor.ofVoid(ADDRESS));

    static void qrace_cloud_server_free(MemorySegment server) {
        try {
            qrace_cloud_server_free_handle.invokeExact(server);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_server_get_url_handle = find("qrace_cloud_server_get_url", FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS));

    static int qrace_cloud_server_get_url(MemorySegment server, MemorySegment url) {
        try {
            return (int) qrace_cloud_server_get_url_handle.invokeExact(server, url);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_server_start_handle = find("qrace_cloud_server_start", FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS));

    static int qrace_cloud_server_start(MemorySegment config, MemorySegment server) {
        try {
            return (int) qrace_cloud_server_start_handle.invokeExact(config, server);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }

    private static final MethodHandle qrace_cloud_server_stop_handle = find("qrace_cloud_server_stop", FunctionDescriptor.of(JAVA_INT, ADDRESS));

    static int qrace_cloud_server_stop(MemorySegment server) {
        try {
            return (int) qrace_cloud_server_stop_handle.invokeExact(server);
        } catch (RuntimeException | Error error) {
            throw error;
        } catch (Throwable error) {
            throw new IllegalStateException(error);
        }
    }
}
