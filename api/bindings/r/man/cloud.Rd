% This code is part of qrace.
%
% (C) Copyright Chalmers Next Labs AB 2026
%
% This code is licensed under the Apache License, Version 2.0. You may
% obtain a copy of this license in the LICENSE file in the root directory
% of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
%
% Any modifications or derivative works of this code must retain this
% copyright notice, and modified files need to carry a notice indicating
% that they have been altered from the originals.

\name{cloud}
\alias{cloud}
\alias{cloud_connect}
\alias{cloud_call}
\alias{cloud_download}
\alias{list_operations}
\title{Ask a cloud}
\description{
  Asks a cloud at an address, with the token of one user, for all that it does.
}
\usage{
cloud_connect(url, token = NULL)
cloud_call(cloud, operation, ...)
cloud_download(cloud, operation, file, ...)
list_operations()
}
\arguments{
  \item{url}{The address of the cloud, such as \code{"https://cloud.example.com"}. It may be without \code{https} on this
    machine only, as anyone on the way could read the token.}
  \item{token}{The token of the user. Without one, a cloud can be asked little.}
  \item{cloud}{What \code{cloud_connect} gave.}
  \item{operation}{The name of the operation, one of those that \code{list_operations} has.}
  \item{file}{The file to write what the cloud gives to. If it fails, no file is left.}
  \item{...}{What the operation takes, by name. A list with names is an object of JSON, a list without an array,
    \code{NULL} is null, and a vector is an array unless it has one value: an array of one is \code{list("one")}.}
}
\details{
  \code{cloud_connect} asks nothing yet. \code{close} gives the memory of what it gave back at once; R does it later by
  itself.
}
\value{
  \code{cloud_call} gives what the cloud answers, an object of JSON as a list with names and an array as a list without, or
  \code{NULL} if the cloud only says that it is done. \code{cloud_download} gives the name of the file, unseen.

  \code{list_operations} gives a list for each operation: its \code{name}, what it \code{does}, the names of the arguments
  that it \code{takes}, and whether it \code{gives} \code{"nothing"}, a \code{"value"} or a \code{"file"}.

  An operation that is not there, or that the cloud does not do, is a \code{\link{cloud_error}}.
}
