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

source(file.path(Sys.getenv("TESTS_DIR"), "utils/checks.R"))

read_json <- qrace.cloud:::read_json
write_json <- qrace.cloud:::write_json

test("a value comes back from JSON as it was", {
  value <- list(
    text = "a \"quote\", a \\ and\na \u266b",
    empty = "",
    number = 0.1,
    large = 2^53,
    yes = TRUE,
    none = NULL,
    list = list("one", 2, list()),
    object = structure(list(), names = character())
  )

  stopifnot(identical(read_json(write_json(value)), value))
})

test("a vector is an array unless it has one value", {
  written <- write_json(list(one = "a", array = list("a"), two = c(1, 2), none = character()))

  stopifnot(written == '{"one":"a","array":["a"],"two":[1,2],"none":[]}')
})

test("what JSON writes otherwise is read", {
  read <- read_json(' { "a\\u0062" : "\\ud83c\\udfb5\\/\\t\\u000a", "c": [ -1.5e-3, null ] } ')

  stopifnot(identical(read, list(ab = "\U1F3B5/\t\n", c = list(-0.0015, NULL))))
})

test("what JSON has no value for is refused", {
  for (value in list(NA, NaN, Inf, NA_character_, Sys.time(), 1i)) {
    stopifnot(grepl("JSON has no such value", conditionMessage(get_error(write_json(value)))))
  }
})
