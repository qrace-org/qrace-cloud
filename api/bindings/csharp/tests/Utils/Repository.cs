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

using System.Runtime.CompilerServices;

namespace Qrace.Cloud.Tests.Utils;

/// <summary>Where the files are that the tests read.</summary>
internal static class Repository
{
    /// <summary>The path of a file, from its path below the folder of qrace-cloud.</summary>
    internal static string GetPath(string path)
    {
        return Path.GetFullPath(Path.Combine(GetFolderOfThisFile(), "../../../..", path));
    }

    /// <summary>The folder that this file was compiled in.</summary>
    private static string GetFolderOfThisFile([CallerFilePath] string path = "")
    {
        return Path.GetDirectoryName(path)!;
    }
}
