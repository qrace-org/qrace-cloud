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

import java.util.Objects;

/** Checks of what a user passes, which name the argument that is refused. */
final class Arguments {
    private Arguments() {
    }

    /** Gives a text back, unless it has a zero character, at which C would end it. */
    static String checkText(String text, String name) {
        Objects.requireNonNull(text, name);
        if (text.indexOf('\0') >= 0) {
            throw new IllegalArgumentException(name + " has a zero character in it");
        }
        return text;
    }
}
