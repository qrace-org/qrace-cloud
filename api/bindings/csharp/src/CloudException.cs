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

using QraceCloud.Generated;

namespace Qrace.Cloud;

/// <summary>A cloud did not do what it was asked, in its own words if it answered.</summary>
public sealed class CloudException : Exception
{
    /// <summary>An exception as the library throws one, for a test of the code that catches it.</summary>
    public CloudException(string message, ErrorKind kind)
        : base(message)
    {
        Kind = kind;
    }

    /// <summary>The exception of a status of the C ABI, which the generated layer makes.</summary>
    internal CloudException(QraceCloudStatus status, string message, uint line, uint column, string? detail)
        : this(message, GetKind(status))
    {
    }

    /// <summary>What went wrong.</summary>
    public ErrorKind Kind { get; }

    /// <summary>What a status other than <c>Ok</c> says went wrong.</summary>
    private static ErrorKind GetKind(QraceCloudStatus status)
    {
        return status switch
        {
            QraceCloudStatus.InvalidInput => ErrorKind.InvalidInput,
            QraceCloudStatus.Unauthenticated => ErrorKind.Unauthenticated,
            QraceCloudStatus.Forbidden => ErrorKind.Forbidden,
            QraceCloudStatus.NotFound => ErrorKind.NotFound,
            QraceCloudStatus.Conflict => ErrorKind.Conflict,
            QraceCloudStatus.TooManyRequests => ErrorKind.TooManyRequests,
            QraceCloudStatus.Unavailable => ErrorKind.Unavailable,
            QraceCloudStatus.IoError => ErrorKind.Io,
            _ => ErrorKind.InternalError,
        };
    }
}
