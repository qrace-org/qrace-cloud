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

/** The library: the generated layer, with the addon built for this system. */

import { join } from 'node:path';

import type * as generated from '../generated/qrace_cloud/index.js';

/** The systems the package holds addons for, by Node's names of them. */
const SYSTEMS = ['darwin-arm64', 'linux-arm64', 'linux-x64'];

/**
 * Each function of the C ABI, as the generated `index.d.ts` declares it. What the library refuses is thrown as a
 * `CloudError`.
 *
 * @internal
 */
export const native: typeof generated = loadLayer();

/** The version of the library. */
export const version: string = native.version;

/** Loads the generated layer beside the addon of this system. */
function loadLayer() {
  const system = `${process.platform}-${process.arch}`;
  if (!SYSTEMS.includes(system)) {
    throw new Error(`qrace-cloud is not built for ${system}, only for ${SYSTEMS.join(', ')}`);
  }
  return require(join(__dirname, '..', 'native', system, 'index.js'));
}
