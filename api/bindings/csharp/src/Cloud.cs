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

using System.Text.Json;
using System.Text.Json.Nodes;
using QraceCloud.Generated;

namespace Qrace.Cloud;

/// <summary>A cloud at an address, asked with the token of one user. Several threads may use one at once.</summary>
public sealed class Cloud : IDisposable
{
    // Reads names in lower case, as the library writes them.
    private static readonly JsonSerializerOptions NamesInAnyCase = new(JsonSerializerDefaults.Web);

    private readonly QraceCloudClient handle;

    /// <summary>Makes ready to ask a cloud. Nothing is asked yet.</summary>
    /// <param name="url">
    /// The address, such as <c>https://cloud.example.com</c>. It may be without <c>https</c> on this machine only, as
    /// anyone on the way could read the token.
    /// </param>
    /// <param name="token">The token of the user. Without one, a cloud can be asked little.</param>
    public Cloud(string url, string? token = null)
    {
        Arguments.CheckText(url, nameof(url));
        handle = QraceCloudApi.Connect(url, token is null ? null : Arguments.CheckText(token, nameof(token)));
    }

    /// <summary>Lists what a cloud can be asked.</summary>
    public static IReadOnlyList<Operation> ListOperations()
    {
        return JsonSerializer.Deserialize<List<Operation>>(QraceCloudApi.ListOperations()!, NamesInAnyCase)!;
    }

    /// <summary>Asks for an operation: <c>cloud.Call("get_device", new { name = "loke" })</c>.</summary>
    /// <param name="operation">Its name, one of those that <see cref="ListOperations"/> has.</param>
    /// <param name="arguments">
    /// What it takes, by name: a dictionary, a <see cref="JsonObject"/>, or an object with a property for each.
    /// </param>
    /// <returns>What the cloud answers, or null if it only says that it is done.</returns>
    /// <exception cref="CloudException">There is no such operation, or the cloud does not do it.</exception>
    public JsonNode? Call(string operation, object? arguments = null)
    {
        Arguments.CheckText(operation, nameof(operation));
        return JsonNode.Parse(QraceCloudApi.Call(handle, operation, JsonSerializer.Serialize(arguments))!);
    }

    /// <summary>
    /// Asks as <see cref="Call"/> does, and writes what the cloud gives into a file, such as all that a job measured,
    /// with <c>get_data</c>. If it fails, no file is left.
    /// </summary>
    public void Download(string operation, string file, object? arguments = null)
    {
        Arguments.CheckText(operation, nameof(operation));
        Arguments.CheckText(file, nameof(file));
        QraceCloudApi.Download(handle, operation, JsonSerializer.Serialize(arguments), file);
    }

    /// <summary>Gives the memory of the client back, once the calls that use it are done.</summary>
    public void Dispose()
    {
        handle.Dispose();
    }
}
