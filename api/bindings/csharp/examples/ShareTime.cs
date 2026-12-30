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

// Starts a cloud on this machine, and shares time on its devices as an administrator. It is given a folder for its
// files, and a port.

using Qrace.Cloud;

var config = WriteConfig(args[0], args[1]);
using var server = new CloudServer(config);
// She does all that she may from here, as if she had signed in.
var token = CloudServer.CreateToken(config, "ada@example.com", isForEverything: true);
using var cloud = new Cloud(server.Url, token);
ShareTime(cloud);

// Writes the configuration of a cloud on a port of this machine, with its files in a folder.
static string WriteConfig(string folder, string port)
{
    return $"""
        server.url = "http://127.0.0.1:{port}"
        server.address = "127.0.0.1:{port}"
        server.folder = "{folder}/files"
        database.url = "sqlite://{folder}/cloud.db"
        accounts.admins = ["ada@example.com"]
        """;
}

// Makes a project in a cloud, and prints it and what the cloud says of one that is not there.
static void ShareTime(Cloud cloud)
{
    var wish = new { name = "Bell pairs", owner_email = "ada@example.com", qpu_seconds = 60 };
    var project = cloud.Call("create_project", wish)!;
    Console.WriteLine($"{project["name"]} has {project["qpu_seconds"]} seconds");
    try
    {
        cloud.Call("get_project", new { id = "none" });
    }
    catch (CloudException error) when (error.Kind == ErrorKind.NotFound)
    {
        Console.WriteLine($"refused: {error.Message}");
    }
}
