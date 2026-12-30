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

ADMIN <- "root@example.com"

# Runs a test with a cloud that is not started yet: its folder, which is gone after the test, its port, which was free a
# moment ago, and the text of its configuration.
with_own_cloud <- function(run) {
  folder <- tempfile("qrace-cloud")
  dir.create(folder)
  on.exit(unlink(folder, recursive = TRUE))
  port <- find_free_port()
  address <- paste0("127.0.0.1:", port)
  config <- c(
    sprintf('server = { url = "http://%s", address = "%s", folder = "%s" }', address, address, folder),
    sprintf('database.url = "sqlite://%s/cloud.db"', folder),
    sprintf('accounts.admins = ["%s"]', ADMIN)
  )
  run(list(folder = folder, port = port, config = paste(config, collapse = "\n")))
}

# Runs a test with a cloud that is served, and its server.
with_server <- function(run) {
  with_own_cloud(function(own) {
    server <- server_start(own$config)
    on.exit(close(server))
    run(own, server)
  })
}

# Runs a test with a client of the administrator of a cloud that is served, and the cloud.
with_cloud <- function(run) {
  with_server(function(own, server) {
    run(cloud_connect(server$url, create_token(own$config, ADMIN, is_for_everything = TRUE)), own)
  })
}

# Finds a port that nothing listens on.
find_free_port <- function() {
  for (port in sample(20000:30000, 100)) {
    socket <- tryCatch(serverSocket(port), error = function(error) NULL)
    if (!is.null(socket)) {
      close(socket)
      return(port)
    }
  }
  stop("no port is free")
}
