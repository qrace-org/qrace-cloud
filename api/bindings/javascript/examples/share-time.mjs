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

/**
 * Starts a cloud on this machine, and shares time on its devices as an administrator.
 *
 *     node share-time.mjs <folder for its files> <port>
 */

import { argv } from 'node:process';

import { Cloud, CloudError, CloudServer, createToken } from '@qrace/cloud';

const [folder, port] = argv.slice(2);
const config = `
  server = { url = "http://127.0.0.1:${port}", address = "127.0.0.1:${port}", folder = "${folder}/files" }
  database.url = "sqlite://${folder}/cloud.db"
  accounts.admins = ["ada@example.com"]
`;

const server = await CloudServer.start(config);
try {
  // She does all that she may from here, as if she had signed in.
  const token = await createToken(config, 'ada@example.com', { isForEverything: true });
  const cloud = new Cloud(server.url, token);
  const project = await cloud.call('create_project', {
    name: 'Bell pairs',
    owner_email: 'ada@example.com',
    qpu_seconds: 60,
  });
  console.log(`${project.name} has ${project.qpu_seconds.toFixed(1)} seconds`);
  try {
    await cloud.call('get_project', { id: 'none' });
  } catch (error) {
    if (!(error instanceof CloudError) || error.kind !== 'not found') {
      throw error;
    }
    console.log(`refused: ${error.message}`);
  }
} finally {
  await server.stop();
}
