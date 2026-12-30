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

\name{cloud_error}
\alias{cloud_error}
\title{What a cloud refuses}
\description{
  What a cloud did not do is an error of the class \code{cloud_error}, for \code{\link{tryCatch}}. Its \code{message} says
  why, in the words of the cloud if it answered, and its \code{kind} is \code{"invalid_input"}, \code{"unauthenticated"},
  \code{"forbidden"}, \code{"not_found"}, \code{"conflict"}, \code{"too_many_requests"}, \code{"unavailable"}, \code{"io"}
  or \code{"internal"}.

  An argument that is no value of its parameter, and a cloud that is closed, are plain errors of R.
}
