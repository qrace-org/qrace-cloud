// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

const HOST = "127.0.0.1";

export const CLOUD_PORT = 8031;
export const BACKEND_PORT = 8032;
export const SIGN_IN_PORT = 8033;
export const CONTROL_PORT = 8034;

/** Where the cloud for the tests is, with the built pages. */
export const CLOUD_URL = `http://${HOST}:${CLOUD_PORT}`;
/** Where one signs in to it. */
export const SIGN_IN_URL = `http://${HOST}:${SIGN_IN_PORT}`;

/** Where a test asks for the backend to stop, at `/stop-backend`, and to be there again, at `/start-backend`. */
export const CONTROL_URL = `http://${HOST}:${CONTROL_PORT}`;

/** Who may do everything in it. */
export const ADMINISTRATOR = "ada@example.com";
