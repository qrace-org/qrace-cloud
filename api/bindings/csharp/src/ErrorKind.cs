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

namespace Qrace.Cloud;

/// <summary>What went wrong, as a program may want to tell them apart.</summary>
public enum ErrorKind
{
    /// <summary>What was asked makes no sense.</summary>
    InvalidInput,

    /// <summary>The token is none that the cloud knows, or it has ended.</summary>
    Unauthenticated,

    /// <summary>The user may not do that.</summary>
    Forbidden,

    /// <summary>There is no such thing, or none that the user may see.</summary>
    NotFound,

    /// <summary>It cannot be done as things are now.</summary>
    Conflict,

    /// <summary>Too much was asked in a short time.</summary>
    TooManyRequests,

    /// <summary>
    /// The cloud, a device, or the database of a cloud to be started cannot be used now. It may work later.
    /// </summary>
    Unavailable,

    /// <summary>A file cannot be read or written.</summary>
    Io,

    /// <summary>A fault of qrace-cloud's own.</summary>
    InternalError,
}
