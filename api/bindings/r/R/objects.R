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

# Shows an object by its address, and never the token of a client.
print.cloud_object <- function(x, ...) {
  cat("<qrace.cloud ", sub("cloud_", "", class(x)[[1]], fixed = TRUE), " ", x$url, ">\n", sep = "")
  invisible(x)
}

# An object with these contents, one of which is the `handle` of the library.
new_object <- function(name, contents) {
  structure(contents, class = c(paste0("cloud_", name), "cloud_object"))
}

# The handle of an object, which must be of the class a function takes.
get_handle <- function(x, name) {
  if (!inherits(x, paste0("cloud_", name))) {
    stop("it must be a ", name, " of qrace.cloud, not ", class(x)[[1]], call. = FALSE)
  }
  x$handle
}
