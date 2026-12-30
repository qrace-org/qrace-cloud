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

/// <summary>A cloud of one's own, which is served from when it is made until it is stopped.</summary>
/// <remarks>
/// It is for tests and trials, and writes no log. One that is to stay is run by the program <c>qrace cloud start</c>.
/// </remarks>
public sealed class CloudServer : IDisposable
{
    private readonly QraceCloudServer handle;

    /// <summary>Starts a cloud.</summary>
    /// <param name="config">The text of a configuration file, in TOML.</param>
    /// <exception cref="CloudException">
    /// The configuration makes no sense, or the database, the files or the address in it cannot be used.
    /// </exception>
    public CloudServer(string config)
    {
        handle = QraceCloudApi.ServerStart(Arguments.CheckText(config, nameof(config)));
        Url = QraceCloudApi.ServerGetUrl(handle)!;
    }

    /// <summary>The address of the cloud, as its configuration has it.</summary>
    public string Url { get; }

    /// <summary>
    /// Makes a token of a user, for whoever runs a cloud and needs no login. The cloud may be running, or not.
    /// </summary>
    /// <param name="config">The text of the cloud's configuration.</param>
    /// <param name="email">The email of the user, who is created if there is none.</param>
    /// <param name="days">How long the token lives.</param>
    /// <param name="isForEverything">
    /// Whether it does all that the user may, and not only run jobs in the project that is the user's alone.
    /// </param>
    /// <returns>The token, which the cloud does not keep.</returns>
    public static string CreateToken(string config, string email, int days = 30, bool isForEverything = false)
    {
        Arguments.CheckText(config, nameof(config));
        Arguments.CheckText(email, nameof(email));
        ArgumentOutOfRangeException.ThrowIfNegative(days);
        return QraceCloudApi.CreateToken(config, email, isForEverything, (uint)days)!;
    }

    /// <summary>
    /// Stops the cloud once it has answered what it has begun, for at most 10 seconds. A second time does nothing.
    /// </summary>
    public void Stop()
    {
        handle.Dispose();
    }

    /// <summary>Is <see cref="Stop"/>.</summary>
    public void Dispose()
    {
        Stop();
    }
}
