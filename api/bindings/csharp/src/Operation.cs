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

/// <summary>Something that a cloud can be asked.</summary>
/// <param name="Name">Its name, such as <c>list_devices</c>.</param>
/// <param name="Does">What it does.</param>
/// <param name="Takes">The names of the arguments that it takes.</param>
/// <param name="Gives">Whether it gives <c>nothing</c>, a <c>value</c> or a <c>file</c>.</param>
public sealed record Operation(string Name, string Does, IReadOnlyList<string> Takes, string Gives);
