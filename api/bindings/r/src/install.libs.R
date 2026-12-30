# This code is part of qrace.
#
# (C) Copyright Chalmers Next Labs AB 2026
#
# This code is licensed under the Apache License, Version 2.0. You may
# obtain a copy of this license in the LICENSE file in the root directory
# of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
#
# Any modifications or derivative works of this code must retain this
# copyright notice, and modified files need to carry a notice indicating
# that they have been altered from the originals.

# Installs the package's own library, and beside it that of qrace-cloud for this system.
native <- file.path("..", "tools", "native", paste0("linux-", Sys.info()[["machine"]]))
libraries <- c(Sys.glob("*.so"), Sys.glob(file.path(native, "*.so")))
target <- file.path(R_PACKAGE_DIR, paste0("libs", R_ARCH))
dir.create(target, recursive = TRUE, showWarnings = FALSE)
stopifnot(file.copy(libraries, target, overwrite = TRUE))
