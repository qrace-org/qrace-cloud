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

package qrace.cloud;

import java.util.List;

/**
 * Something that a cloud can be asked.
 *
 * @param name Its name, such as {@code list_devices}.
 * @param does What it does.
 * @param takes The names of the arguments that it takes.
 * @param gives Whether it gives {@code nothing}, a {@code value} or a {@code file}.
 */
public record Operation(String name, String does, List<String> takes, String gives) {
}
