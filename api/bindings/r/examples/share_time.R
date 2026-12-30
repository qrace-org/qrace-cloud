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

# Starts a cloud on this machine, and shares time on its devices as an administrator.
#
#   Rscript share_time.R <folder for its files> <port>

library(qrace.cloud)

# Writes the configuration of a cloud on a port of this machine, with its files in a folder.
write_config <- function(folder, port) {
  address <- paste0("127.0.0.1:", port)
  c(
    sprintf('server = { url = "http://%s", address = "%s", folder = "%s/files" }', address, address, folder),
    sprintf('database.url = "sqlite://%s/cloud.db"', folder),
    'accounts.admins = ["ada@example.com"]'
  ) |> paste(collapse = "\n")
}

# Makes a project in a cloud, and prints it and what the cloud says of one that is not there.
share_time <- function(cloud) {
  project <- cloud_call(
    cloud, "create_project",
    name = "Bell pairs", owner_email = "ada@example.com", qpu_seconds = 60
  )
  cat(sprintf("%s has %.1f seconds\n", project$name, project$qpu_seconds))
  tryCatch(cloud_call(cloud, "get_project", id = "none"), cloud_error = function(error) {
    stopifnot(error$kind == "not_found")
    cat("refused: ", conditionMessage(error), "\n", sep = "")
  })
}

places <- commandArgs(trailingOnly = TRUE)
config <- write_config(places[[1]], places[[2]])
server <- server_start(config)
# She does all that she may from here, as if she had signed in.
token <- create_token(config, "ada@example.com", is_for_everything = TRUE)
share_time(cloud_connect(server$url, token))
close(server)
