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

using System.Text;
using Qrace.Cloud.Tests.Utils;

namespace Qrace.Cloud.Tests;

/// <summary>What is in the package.</summary>
public class PackageTests
{
    [Fact]
    public void Nothing_in_the_package_says_in_which_folders_it_was_built()
    {
        var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        var cargoHome = Environment.GetEnvironmentVariable("CARGO_HOME") ?? Path.Combine(home, ".cargo");
        var programDir = Path.GetDirectoryName(typeof(Cloud).Assembly.Location)!;
        var libraries = Directory.GetFiles(programDir, "*qrace_cloud_ffi*", SearchOption.AllDirectories);

        Assert.NotEmpty(libraries);
        foreach (var file in libraries.Append(typeof(Cloud).Assembly.Location))
        {
            var content = File.ReadAllBytes(file);
            foreach (var folder in new[] { Repository.GetPath(""), $"{home}/", $"{cargoHome}/" })
            {
                var isInside = content.AsSpan().IndexOf(Encoding.UTF8.GetBytes(folder)) >= 0;
                Assert.False(isInside, $"{file} has {folder} in it");
            }
        }
    }
}
