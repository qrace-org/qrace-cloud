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

// Tells R which functions of the generated layer it may call.

#include <stddef.h>

#include <R_ext/Rdynload.h>
#include <R_ext/Visibility.h>

extern const R_CallMethodDef qrace_cloud_functions[];

// R calls this when it loads the package.
void attribute_visible R_init_qrace_cloud(DllInfo *library) {
    R_registerRoutines(library, NULL, qrace_cloud_functions, NULL, NULL);
    R_useDynamicSymbols(library, FALSE);
    R_forceSymbols(library, TRUE);
}
