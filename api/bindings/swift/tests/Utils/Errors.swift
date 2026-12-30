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

import QraceCloud
import Testing

/// Expects a call to throw a ``CloudError`` of a kind that says some words.
func expectRefused(
    _ kind: CloudError.Kind,
    _ words: String = "",
    sourceLocation: SourceLocation = #_sourceLocation,
    _ call: () async throws -> Void
) async {
    let error = await #expect(throws: CloudError.self, sourceLocation: sourceLocation) { try await call() }
    #expect(error?.kind == kind, sourceLocation: sourceLocation)
    #expect(words.isEmpty || error?.message.contains(words) == true, sourceLocation: sourceLocation)
}
