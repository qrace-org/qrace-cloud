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

library(qrace.cloud)
source(file.path(Sys.getenv("TESTS_DIR"), "utils/checks.R"))
source(file.path(Sys.getenv("TESTS_DIR"), "utils/own_cloud.R"))

EXAMPLE <- file.path(Sys.getenv("TESTS_DIR"), "../examples/share_time.R")

# Whether a call stops with an error of a kind, and with these words in it.
is_refused <- function(call, kind, words = "") {
  error <- get_error(call)
  is_cloud_error(error, kind) && grepl(words, conditionMessage(error), fixed = TRUE)
}

test("a program asks a cloud", with_cloud(function(cloud, own) {
  project <- cloud_call(cloud, "create_project", name = "Notes \u266b", owner_email = ADMIN)

  changed <- cloud_call(cloud, "change_project", id = project$id, description = "On the engine")
  listed <- cloud_call(cloud, "list_projects", all = TRUE, limit = 1)
  deleted <- cloud_call(cloud, "delete_project", id = project$id)

  stopifnot(
    identical(changed$name, "Notes \u266b"),
    identical(changed$description, "On the engine"),
    length(listed$data) == 1,
    is.null(deleted)
  )
}))

test("circuits are checked before there is a job", with_cloud(function(cloud, own) {
  project <- cloud_call(cloud, "create_project", name = "Bell pairs", owner_email = ADMIN, qpu_seconds = 60)
  params <- list(circuits = list(list(name = "bell", qasm = "h $0")), shots = 1)

  stopifnot(is_refused(
    cloud_call(cloud, "check_circuits", name = "loke", project_id = project$id, params = params),
    "not_found", "there is no device"
  ))
}))

test("what a cloud gives goes into a file", with_cloud(function(cloud, own) {
  file <- file.path(own$folder, "me.json")

  cloud_download(cloud, "get_my_data", file)

  stopifnot(grepl(ADMIN, paste(readLines(file, warn = FALSE), collapse = ""), fixed = TRUE))
}))

test("a failure says what and why", with_cloud(function(cloud, own) {
  missing <- file.path(own$folder, "missing", "me.json")

  stopifnot(
    is_refused(cloud_call(cloud, "get_project", id = "none"), "not_found", "there is no project"),
    is_refused(cloud_call(cloud, "get_projcet"), "invalid_input", "no operation"),
    is_refused(cloud_call(cloud, "get_project", nam = 1), "invalid_input", "it takes id"),
    is_refused(cloud_call(cloud, "get_data", id = "none"), "invalid_input", "download it"),
    is_refused(cloud_download(cloud, "get_my_data", missing), "io")
  )
}))

test("the operations say what they take", {
  operations <- list_operations()
  names(operations) <- vapply(operations, function(operation) operation$name, character(1))

  stopifnot(
    identical(operations$get_data$takes, list("id")),
    operations$get_data$gives == "file",
    nzchar(operations$get_data$does)
  )
})

test("a token is for jobs unless it is for everything", with_server(function(own, server) {
  cloud <- cloud_connect(server$url, create_token(own$config, "ada@example.com", days = 1))

  stopifnot(
    identical(cloud_call(cloud, "list_jobs")$data, list()),
    is_refused(cloud_call(cloud, "list_projects"), "forbidden"),
    is_refused(cloud_call(cloud_connect(server$url), "list_jobs"), "unauthenticated")
  )
}))

test("a cloud is there until it is stopped", with_server(function(own, server) {
  cloud <- cloud_connect(server$url)
  asked <- cloud_call(cloud, "get_health")
  stopifnot(is_refused(server_start(own$config), "unavailable", "cannot serve on"))

  close(server)
  close(server)

  stopifnot(asked$status == "ok", is_refused(cloud_call(cloud, "get_health"), "unavailable"))
}))

test("a configuration that makes no sense is refused", {
  stopifnot(is_refused(server_start("port = 1"), "invalid_input", "port"))
})

test("an argument without its name is refused, and a client that is closed", {
  cloud <- cloud_connect("http://127.0.0.1:1")
  unnamed <- get_error(cloud_call(cloud, "get_project", "none"))
  close(cloud)
  close(cloud)
  closed <- get_error(cloud_call(cloud, "get_health"))

  stopifnot(grepl("must have its name", conditionMessage(unnamed)), grepl("closed", conditionMessage(closed)))
})

test("the example shares time", with_own_cloud(function(own) {
  printed <- system2("Rscript", c(EXAMPLE, own$folder, own$port), stdout = TRUE)

  stopifnot(identical(as.character(printed), c("Bell pairs has 60.0 seconds", "refused: there is no project")))
}))
