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

/** A cloud of a test's own. */

import { mkdtempSync, rmSync } from 'node:fs';
import { type AddressInfo, createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { Cloud, CloudServer, createToken } from '@qrace/cloud';

/** A cloud that is served in a folder of its own, and its administrator's way to it. */
export interface OwnCloud {
  folder: string;
  config: string;
  server: CloudServer;
  cloud: Cloud;
}

/** Gives a function a cloud of its own, until the promise it returns is settled. */
export async function useCloud(use: (own: OwnCloud) => Promise<void>): Promise<void> {
  const folder = mkdtempSync(join(tmpdir(), 'qrace-cloud-'));
  try {
    const config = writeConfig(folder, await findPort());
    const server = await CloudServer.start(config);
    try {
      const token = await createToken(config, 'root@example.com', { isForEverything: true });
      await use({ folder, config, server, cloud: new Cloud(server.url, token) });
    } finally {
      await server.stop();
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** A port of this machine that was free a moment ago. */
export async function findPort(): Promise<number> {
  const taken = createServer();
  await new Promise<void>((resolve) => taken.listen(0, '127.0.0.1', resolve));
  const { port } = taken.address() as AddressInfo;
  await new Promise((resolve) => taken.close(resolve));
  return port;
}

/** The configuration of a cloud that keeps its files in a folder. */
function writeConfig(folder: string, port: number): string {
  return `
    server = { url = "http://127.0.0.1:${port}", address = "127.0.0.1:${port}", folder = "${folder}" }
    database.url = "sqlite://${folder}/cloud.db"
    accounts.admins = ["root@example.com"]
  `;
}
