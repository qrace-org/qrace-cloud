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

using System.Net;
using System.Net.Sockets;

namespace Qrace.Cloud.Tests.Utils;

/// <summary>
/// A cloud for a test, on a port that was free a moment ago. Its files are gone once this is disposed of.
/// </summary>
internal sealed class OwnCloud : IDisposable
{
    internal const string Admin = "root@example.com";

    private readonly DirectoryInfo folder = Directory.CreateTempSubdirectory("qrace-cloud-");
    private CloudServer? server;

    internal OwnCloud()
    {
        Config = $"""
            server.url = "http://127.0.0.1:{Port}"
            server.address = "127.0.0.1:{Port}"
            server.folder = "{Folder}"
            database.url = "sqlite://{Folder}/cloud.db"
            accounts.admins = ["{Admin}"]
            """;
    }

    /// <summary>The folder of its files.</summary>
    internal string Folder => folder.FullName;

    internal int Port { get; } = FindFreePort();

    /// <summary>The text of its configuration.</summary>
    internal string Config { get; }

    /// <summary>What serves it, from when a test first asks for it.</summary>
    internal CloudServer Server => server ??= new CloudServer(Config);

    /// <summary>Makes a client of its administrator.</summary>
    internal Cloud ConnectAsAdmin()
    {
        return new Cloud(Server.Url, CloudServer.CreateToken(Config, Admin, isForEverything: true));
    }

    public void Dispose()
    {
        server?.Dispose();
        folder.Delete(recursive: true);
    }

    /// <summary>Finds a port that nothing listens on.</summary>
    private static int FindFreePort()
    {
        using var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        return ((IPEndPoint)listener.LocalEndpoint).Port;
    }
}
