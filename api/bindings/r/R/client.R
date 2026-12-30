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

cloud_connect <- function(url, token = NULL) {
  new_object("client", list(handle = qrace_cloud_connect(url, token), url = url))
}

cloud_call <- function(cloud, operation, ...) {
  read_json(qrace_cloud_call(get_handle(cloud, "client"), operation, write_arguments(list(...))))
}

cloud_download <- function(cloud, operation, file, ...) {
  arguments <- write_arguments(list(...))
  qrace_cloud_download(get_handle(cloud, "client"), operation, arguments, path.expand(file))
  invisible(file)
}

list_operations <- function() {
  read_json(qrace_cloud_list_operations())
}

close.cloud_client <- function(con, ...) {
  qrace_cloud_client_free(con$handle)
}

# Writes the arguments of an operation, each of which must have a name, as JSON.
write_arguments <- function(arguments) {
  if (length(arguments) == 0) {
    return("{}")
  }
  if (is.null(names(arguments)) || any(names(arguments) == "")) {
    stop("each argument of an operation must have its name", call. = FALSE)
  }
  write_json(arguments)
}
