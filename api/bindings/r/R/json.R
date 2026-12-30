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

# The JSON of what a cloud is asked and answers, as R has none of its own.

TOKEN <- '"(?:[^"\\\\]++|\\\\.)*+"|-?[0-9][-+.0-9eE]*+|true|false|null|[][{}:,]'
# A character beyond the first 65536 is written as two.
ESCAPE <- "\\\\(?:u[dD][89abAB][0-9a-fA-F]{2}\\\\u[0-9a-fA-F]{4}|u[0-9a-fA-F]{4}|.)"

# Reads JSON. An object is a list with names, an array a list without, and null is NULL.
read_json <- function(text) {
  tokens <- regmatches(text, gregexpr(TOKEN, text, perl = TRUE))[[1]]
  place <- 1
  take <- function() {
    token <- tokens[[place]]
    place <<- place + 1
    token
  }
  read_value <- function() {
    token <- take()
    if (startsWith(token, "\"")) {
      return(read_json_text(token))
    }
    switch(
      token,
      "{" = read_items("}", structure(list(), names = character())),
      "[" = read_items("]", list()),
      true = TRUE,
      false = FALSE,
      null = NULL,
      as.numeric(token)
    )
  }
  # Reads what an object or an array has, up to the token that ends it.
  read_items <- function(end, items) {
    while (tokens[[place]] != end) {
      key <- length(items) + 1
      if (end == "}") {
        key <- read_json_text(take())
        take()
      }
      items[key] <- list(read_value())
      if (tokens[[place]] == ",") {
        take()
      }
    }
    take()
    items
  }
  read_value()
}

# Writes a value as JSON. A list with names is an object, one without an array, NULL is null, and a vector is an array
# unless it has one value.
write_json <- function(value) {
  if (is.null(value)) {
    return("null")
  }
  if (length(value) == 0) {
    return(if (is.null(names(value))) "[]" else "{}")
  }
  if (is.list(value)) {
    items <- vapply(value, write_json, character(1), USE.NAMES = FALSE)
    if (is.null(names(value))) {
      return(write_array(items))
    }
    return(paste0("{", paste0(write_json_text(names(value)), ":", items, collapse = ","), "}"))
  }
  is_known <- is.character(value) || is.logical(value) || (is.numeric(value) && all(is.finite(value)))
  if (!is_known || anyNA(value)) {
    stop("JSON has no such value: ", paste(format(value), collapse = " "), call. = FALSE)
  }
  items <- if (is.character(value)) {
    write_json_text(value)
  } else if (is.logical(value)) {
    tolower(value)
  } else {
    sprintf("%.17g", value)
  }
  if (length(items) == 1) items else write_array(items)
}

# Reads a text of JSON, with its quotes.
read_json_text <- function(token) {
  text <- substr(token, 2, nchar(token) - 1)
  if (grepl("\\", text, fixed = TRUE)) {
    found <- gregexpr(ESCAPE, text, perl = TRUE)
    regmatches(text, found) <- lapply(regmatches(text, found), vapply, read_escape, character(1))
  }
  text
}

# Reads what stands for a character in a text of JSON.
read_escape <- function(escape) {
  letter <- substr(escape, 2, 2)
  if (letter == "u") {
    starts <- seq(3, nchar(escape), by = 6)
    return(intToUtf8(strtoi(substring(escape, starts, starts + 3), 16), allow_surrogate_pairs = TRUE))
  }
  switch(letter, b = "\b", f = "\f", n = "\n", r = "\r", t = "\t", letter)
}

# Writes texts as those of JSON, with their quotes.
write_json_text <- function(texts) {
  texts <- gsub("([\"\\\\])", "\\\\\\1", enc2utf8(texts), perl = TRUE)
  found <- gregexpr("[\\x01-\\x1f]", texts, perl = TRUE)
  regmatches(texts, found) <- lapply(regmatches(texts, found), function(characters) {
    sprintf("\\u%04x", vapply(characters, utf8ToInt, integer(1)))
  })
  paste0("\"", texts, "\"")
}

# Writes an array of what is JSON already.
write_array <- function(items) {
  paste0("[", paste(items, collapse = ","), "]")
}
