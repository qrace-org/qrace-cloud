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
#
# Generated from the abi.json of qrace_cloud by qrace-control-bindgen. Do not edit.

# The version of the library this was generated from.
QRACE_CLOUD_VERSION <- "2027.1.0-rc.5"

# Gives back what a call gave, or stops if it failed.
qrace_cloud_check <- function(result) {
  if (inherits(result, "qrace_cloud_failure")) {
    stop(library_failure(result$status, result$message, result$line, result$column, result$detail))
  }
  result
}

# Frees it now, and not once R finds that nothing holds it. A second time does nothing.
qrace_cloud_client_free <- function(handle) {
  invisible(.Call(C_qrace_cloud_client_free, handle))
}

# Frees it now, and not once R finds that nothing holds it. A second time does nothing.
qrace_cloud_server_free <- function(handle) {
  invisible(.Call(C_qrace_cloud_server_free, handle))
}

# Asks for an operation by its name, such as `list_devices`, and gives what the cloud answers.
#
# `arguments` is a JSON object with the arguments by name, or null for none. `answer` is the text of JSON: `null` if the
# cloud only says that it is done. Free it with `qrace_cloud_free_string`.
qrace_cloud_call <- function(client, operation, arguments) {
  qrace_cloud_check(.Call(C_qrace_cloud_call, client, operation, arguments))
}

# Makes ready to ask the cloud at an address, such as `https://cloud.example.com`. Nothing is asked yet.
#
# The address may be without `https` on this machine only, as anyone on the way could read the token. `token` may be
# null: without one, a cloud can be asked little. Free the client with `qrace_cloud_client_free`.
qrace_cloud_connect <- function(url, token) {
  qrace_cloud_check(.Call(C_qrace_cloud_connect, url, token))
}

# Makes a token of a user, for whoever runs a cloud and needs no login. The cloud may be running, or not.
#
# `config` is the text of the cloud's configuration, `email` that of the user, who is created if there is none, and `days`
# how long the token lives. The token runs jobs in the project that is the user's alone; if `is_for_everything`, it does
# all that the user may instead. Free it with `qrace_cloud_free_string`.
qrace_cloud_create_token <- function(config, email, is_for_everything, days) {
  qrace_cloud_check(.Call(C_qrace_cloud_create_token, config, email, is_for_everything, days))
}

# Asks for an operation as `qrace_cloud_call` does, and writes what the cloud gives into a file, such as all that a job
# measured, with `get_data`. If it fails, no file is left.
qrace_cloud_download <- function(client, operation, arguments, file) {
  qrace_cloud_check(.Call(C_qrace_cloud_download, client, operation, arguments, file))
}

# The version of the library. The library owns it: do not free it.
qrace_cloud_get_version <- function() {
  qrace_cloud_check(.Call(C_qrace_cloud_get_version))
}

# Lists the operations that a cloud can be asked for, as a JSON array of objects: the `name` of each, what it `does`, the
# names of the arguments that it `takes`, and whether it `gives` `nothing`, a `value` or a `file`. Free it with
# `qrace_cloud_free_string`.
qrace_cloud_list_operations <- function() {
  qrace_cloud_check(.Call(C_qrace_cloud_list_operations))
}

# The address of a cloud, as its configuration has it. The library owns it: do not free it. It is valid until the cloud is
# freed.
qrace_cloud_server_get_url <- function(server) {
  qrace_cloud_check(.Call(C_qrace_cloud_server_get_url, server))
}

# Starts a cloud, which is served until `qrace_cloud_server_stop`. Free it with `qrace_cloud_server_free`.
#
# `config` is the text of a configuration file, in TOML. See docs/configuration.md. It writes no log: run the program
# `qrace cloud start` for a cloud that is to stay.
qrace_cloud_server_start <- function(config) {
  qrace_cloud_check(.Call(C_qrace_cloud_server_start, config))
}

# Stops a cloud, and returns once it has answered what it has begun, after 10 seconds at most. One that is stopped stays so.
qrace_cloud_server_stop <- function(server) {
  qrace_cloud_check(.Call(C_qrace_cloud_server_stop, server))
}

