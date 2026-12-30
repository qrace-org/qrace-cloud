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

/**
 * What a function did: `QRACE_CLOUD_OK`, or why it failed, which `qrace_cloud_last_error_message` says.
 */
public enum QraceCloudStatus {
    OK(0),
    /**
     * What was asked makes no sense.
     */
    INVALID_INPUT(1),
    /**
     * The token is none that the cloud knows, or it has ended.
     */
    UNAUTHENTICATED(2),
    /**
     * The user may not do that.
     */
    FORBIDDEN(3),
    /**
     * There is no such thing, or none that the user may see.
     */
    NOT_FOUND(4),
    /**
     * It cannot be done as things are now.
     */
    CONFLICT(5),
    /**
     * Too much was asked in a short time.
     */
    TOO_MANY_REQUESTS(6),
    /**
     * The cloud, a device, or the database of a cloud to be started cannot be used now. It may work later.
     */
    UNAVAILABLE(7),
    /**
     * A file cannot be read or written.
     */
    IO_ERROR(8),
    /**
     * A fault in qrace-cloud itself.
     */
    INTERNAL_ERROR(9);

    /** The number C has for it. */
    public final int value;

    QraceCloudStatus(int value) {
        this.value = value;
    }

    /** The variant C has a number for. */
    public static QraceCloudStatus of(int value) {
        for (QraceCloudStatus variant : values()) {
            if (variant.value == value) {
                return variant;
            }
        }
        throw new IllegalArgumentException("QraceCloudStatus has no variant " + value);
    }
}
