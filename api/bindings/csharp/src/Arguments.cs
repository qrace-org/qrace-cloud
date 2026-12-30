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

/// <summary>Checks of arguments before they reach the library, which stops reading a text at a zero character.</summary>
internal static class Arguments
{
    /// <summary>Gives a text back, or throws an exception that names the argument if it has a zero character.</summary>
    internal static string CheckText(string text, string name)
    {
        ArgumentNullException.ThrowIfNull(text, name);
        if (text.Contains('\0'))
        {
            throw new ArgumentException("The text has a zero character in it.", name);
        }
        return text;
    }
}
