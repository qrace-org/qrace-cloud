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

using System.Diagnostics;
using System.Text.Json.Nodes;
using Qrace.Cloud.Tests.Utils;

namespace Qrace.Cloud.Tests;

/// <summary>A program, a cloud of its own, and what goes between them.</summary>
public sealed class CloudTests : IDisposable
{
    private readonly OwnCloud own = new();

    [Fact]
    public void A_program_asks_a_cloud()
    {
        using var cloud = own.ConnectAsAdmin();
        var project = cloud.Call("create_project", new { name = "Notes ♫", owner_email = OwnCloud.Admin })!;
        var id = (string)project["id"]!;

        var changed = cloud.Call("change_project", new { id, description = "On the engine" })!;
        var listed = cloud.Call("list_projects", new { all = true, limit = 1 })!;
        var deleted = cloud.Call("delete_project", new Dictionary<string, object?> { ["id"] = id });

        Assert.Equal("Notes ♫", (string?)changed["name"]);
        Assert.Equal("On the engine", (string?)changed["description"]);
        Assert.Single(listed["data"]!.AsArray());
        Assert.Null(deleted);
    }

    [Fact]
    public void Circuits_are_checked_before_there_is_a_job()
    {
        using var cloud = own.ConnectAsAdmin();
        var project = cloud.Call(
            "create_project", new { name = "Bell pairs", owner_email = OwnCloud.Admin, qpu_seconds = 60 })!;
        var project_id = (string)project["id"]!;
        var @params = new { circuits = new[] { new { name = "bell", qasm = "h $0" } }, shots = 1 };

        AssertRefused(
            ErrorKind.NotFound,
            "there is no device",
            () => cloud.Call("check_circuits", new { name = "loke", project_id, @params }));
    }

    [Fact]
    public void What_a_cloud_gives_goes_into_a_file()
    {
        using var cloud = own.ConnectAsAdmin();
        var file = Path.Combine(own.Folder, "me.json");

        cloud.Download("get_my_data", file);

        var data = JsonNode.Parse(File.ReadAllText(file))!;
        Assert.Equal(OwnCloud.Admin, (string?)data["user"]!["email"]);
    }

    [Fact]
    public void A_failure_says_what_and_why()
    {
        using var cloud = own.ConnectAsAdmin();
        var missing = Path.Combine(own.Folder, "missing", "me.json");

        AssertRefused(ErrorKind.NotFound, "there is no project", () => cloud.Call("get_project", new { id = "none" }));
        AssertRefused(ErrorKind.InvalidInput, "no operation", () => cloud.Call("get_projcet"));
        AssertRefused(ErrorKind.InvalidInput, "it takes id", () => cloud.Call("get_project", new { nam = 1 }));
        AssertRefused(ErrorKind.InvalidInput, "download it", () => cloud.Call("get_data", new { id = "none" }));
        AssertRefused(ErrorKind.Io, "", () => cloud.Download("get_my_data", missing));
    }

    [Fact]
    public void The_operations_say_what_they_take()
    {
        var operation = Assert.Single(Cloud.ListOperations(), operation => operation.Name == "get_data");

        Assert.Equal(["id"], operation.Takes);
        Assert.Equal("file", operation.Gives);
        Assert.NotEmpty(operation.Does);
    }

    [Fact]
    public void A_token_is_for_jobs_unless_it_is_for_everything()
    {
        using var cloud = new Cloud(own.Server.Url, CloudServer.CreateToken(own.Config, "ada@example.com", days: 1));
        using var stranger = new Cloud(own.Server.Url);

        Assert.Empty(cloud.Call("list_jobs")!["data"]!.AsArray());
        AssertRefused(ErrorKind.Forbidden, "", () => cloud.Call("list_projects"));
        AssertRefused(ErrorKind.Unauthenticated, "", () => stranger.Call("list_jobs"));
    }

    [Fact]
    public void A_cloud_is_there_until_it_is_stopped()
    {
        using var cloud = new Cloud(own.Server.Url);
        var asked = cloud.Call("get_health")!;
        AssertRefused(ErrorKind.Unavailable, "cannot serve on", () => new CloudServer(own.Config).Dispose());

        own.Server.Stop();
        own.Server.Stop();

        Assert.Equal("ok", (string?)asked["status"]);
        AssertRefused(ErrorKind.Unavailable, "", () => cloud.Call("get_health"));
    }

    [Fact]
    public void A_configuration_that_makes_no_sense_is_refused()
    {
        AssertRefused(ErrorKind.InvalidInput, "port", () => new CloudServer("port = 1").Dispose());
    }

    [Fact]
    public void Several_threads_ask_with_one_client()
    {
        using var cloud = own.ConnectAsAdmin();
        var emails = new string?[8];

        Parallel.For(0, emails.Length, i => emails[i] = (string?)cloud.Call("get_me")!["email"]);

        Assert.All(emails, email => Assert.Equal(OwnCloud.Admin, email));
    }

    [Fact]
    public void A_client_that_is_closed_is_refused()
    {
        var cloud = new Cloud("http://127.0.0.1:1");

        cloud.Dispose();
        cloud.Dispose();

        Assert.Throws<ObjectDisposedException>(() => cloud.Call("get_health"));
    }

    [Fact]
    public void A_text_with_a_zero_character_is_refused()
    {
        Assert.Throws<ArgumentException>(() => new Cloud("http://127.0.0.1:1\0"));
        Assert.Throws<ArgumentException>(() => new CloudServer("\0"));
    }

    [Fact]
    public void The_example_shares_time()
    {
        // scripts/test.sh has built it.
        var example = Environment.GetEnvironmentVariable("EXAMPLE")!;
        var start = new ProcessStartInfo("dotnet", [example, own.Folder, $"{own.Port}"]) { RedirectStandardOutput = true };

        using var process = Process.Start(start)!;
        var printed = process.StandardOutput.ReadToEnd();
        process.WaitForExit();

        Assert.Equal("Bell pairs has 60.0 seconds\nrefused: there is no project\n", printed);
        Assert.Equal(0, process.ExitCode);
    }

    public void Dispose()
    {
        own.Dispose();
    }

    /// <summary>Checks that a call throws an exception of a kind, and with these words in it.</summary>
    private static void AssertRefused(ErrorKind kind, string words, Action call)
    {
        var error = Assert.Throws<CloudException>(call);
        Assert.Equal(kind, error.Kind);
        Assert.Contains(words, error.Message, StringComparison.Ordinal);
    }
}
