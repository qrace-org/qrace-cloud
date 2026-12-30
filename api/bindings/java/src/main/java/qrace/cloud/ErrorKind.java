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

/** What went wrong, as a program may want to tell them apart. */
public enum ErrorKind {
    /** What was asked makes no sense. */
    INVALID_INPUT,

    /** The token is none that the cloud knows, or it has ended. */
    UNAUTHENTICATED,

    /** The user may not do that. */
    FORBIDDEN,

    /** There is no such thing, or none that the user may see. */
    NOT_FOUND,

    /** It cannot be done as things are now. */
    CONFLICT,

    /** Too much was asked in a short time. */
    TOO_MANY_REQUESTS,

    /** The cloud, a device, or the database of a cloud to be started cannot be used now. It may work later. */
    UNAVAILABLE,

    /** A file cannot be read or written. */
    IO,

    /** A fault of qrace-cloud's own. */
    INTERNAL_ERROR
}
