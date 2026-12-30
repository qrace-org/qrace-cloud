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

\name{server}
\alias{server}
\alias{server_start}
\alias{create_token}
\title{Run a cloud of one's own}
\description{
  Starts a cloud, which is served until it is stopped with \code{close}, and makes tokens for its users. It is for tests and
  trials, and writes no log. One that is to stay is run by the program \code{qrace cloud start}.
}
\usage{
server_start(config)
create_token(config, email, days = 30, is_for_everything = FALSE)
}
\arguments{
  \item{config}{The text of the cloud's configuration file, in TOML.}
  \item{email}{The email of the user, who is created if there is none.}
  \item{days}{How many days the token lives.}
  \item{is_for_everything}{Whether the token does all that the user may, and not only run jobs in the project that is the
    user's alone.}
}
\details{
  \code{close} stops the cloud once it has answered what it has begun, for at most 10 seconds. A second time does nothing.

  \code{create_token} is for whoever runs a cloud, and needs no login. The cloud may be running, or not.
}
\value{
  \code{server_start} gives the cloud, whose \code{url} is its address. \code{create_token} gives the token, which the cloud
  does not keep.

  A configuration that makes no sense, and a database, files or an address that cannot be used, are a
  \code{\link{cloud_error}}.
}
