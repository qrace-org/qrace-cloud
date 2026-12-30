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

import qrace.cloud.generated.QraceCloudStatus;

/** A cloud did not do what it was asked, in its own words if it answered. */
public final class CloudException extends RuntimeException {
    private static final long serialVersionUID = 1L;

    private final ErrorKind kind;

    /** An exception as the library throws one, for a test of the code that catches it. */
    public CloudException(String message, ErrorKind kind) {
        super(message);
        this.kind = kind;
    }

    /**
     * The exception of a status of the C ABI, which the generated layer makes.
     *
     * @hidden
     */
    @SuppressWarnings("exports")
    public CloudException(QraceCloudStatus status, String message, long line, long column, String detail) {
        this(message, getKind(status));
    }

    /** What went wrong. */
    public ErrorKind getKind() {
        return kind;
    }

    /** What a status other than {@code OK} says went wrong. */
    private static ErrorKind getKind(QraceCloudStatus status) {
        return switch (status) {
            case INVALID_INPUT -> ErrorKind.INVALID_INPUT;
            case UNAUTHENTICATED -> ErrorKind.UNAUTHENTICATED;
            case FORBIDDEN -> ErrorKind.FORBIDDEN;
            case NOT_FOUND -> ErrorKind.NOT_FOUND;
            case CONFLICT -> ErrorKind.CONFLICT;
            case TOO_MANY_REQUESTS -> ErrorKind.TOO_MANY_REQUESTS;
            case UNAVAILABLE -> ErrorKind.UNAVAILABLE;
            case IO_ERROR -> ErrorKind.IO;
            default -> ErrorKind.INTERNAL_ERROR;
        };
    }
}
