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

server_start <- function(config) {
  handle <- qrace_cloud_server_start(config)
  new_object("server", list(handle = handle, url = qrace_cloud_server_get_url(handle)))
}

create_token <- function(config, email, days = 30, is_for_everything = FALSE) {
  qrace_cloud_create_token(config, email, is_for_everything, days)
}

close.cloud_server <- function(con, ...) {
  qrace_cloud_server_free(con$handle)
}
