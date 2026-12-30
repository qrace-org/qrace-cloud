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

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

import { Cloud, CloudError, CloudServer, createToken, type ErrorKind, listOperations } from '@qrace/cloud';
import { useCloud } from './utils/own-cloud.mts';

test('a program asks a cloud', async () => {
  await useCloud(async ({ cloud }) => {
    const { id } = await cloud.call('create_project', { name: 'Notes ♫', owner_email: 'root@example.com' });

    const changed = await cloud.call('change_project', { id, description: 'On the engine' });
    const listed = await cloud.call('list_projects', { all: true, limit: 1 });
    const deleted = await cloud.call('delete_project', { id });

    assert.deepEqual([changed.name, changed.description], ['Notes ♫', 'On the engine']);
    assert.equal(listed.data.length, 1);
    assert.equal(deleted, null);
  });
});

test('circuits are checked before there is a job', async () => {
  await useCloud(async ({ cloud }) => {
    const project = { name: 'Bell pairs', owner_email: 'root@example.com', qpu_seconds: 60 };
    const { id: project_id } = await cloud.call('create_project', project);
    const params = { circuits: [{ name: 'bell', qasm: 'h $0' }], shots: 1 };

    const checked = cloud.call('check_circuits', { name: 'loke', project_id, params });

    await assertRefused(checked, 'not found', /there is no device/);
  });
});

test('several calls ask with one client at once', async () => {
  await useCloud(async ({ cloud }) => {
    const users = await Promise.all(Array.from({ length: 4 }, () => cloud.call('get_me')));

    assert.deepEqual(users.map((user) => user.email), Array(4).fill('root@example.com'));
  });
});

test('what a cloud gives goes into a file', async () => {
  await useCloud(async ({ cloud, folder }) => {
    const file = join(folder, 'me.json');

    await cloud.download('get_my_data', file);

    assert.equal(JSON.parse(readFileSync(file, 'utf8')).user.email, 'root@example.com');
  });
});

test('a failure says what and why', async () => {
  await useCloud(async ({ cloud }) => {
    await assertRefused(cloud.call('get_project', { id: 'none' }), 'not found', /there is no project/);
    await assertRefused(cloud.call('get_projcet'), 'invalid input', /no operation/);
    await assertRefused(cloud.call('get_project', { nam: 1 }), 'invalid input', /it takes id/);
    await assertRefused(cloud.call('get_data', { id: 'none' }), 'invalid input', /download it/);
    await assertRefused(cloud.call('get_project', { id: 1n }), 'invalid input', /JSON/);
  });
});

test('a token is for jobs unless it is for everything', async () => {
  await useCloud(async ({ config, server }) => {
    const cloud = new Cloud(server.url, await createToken(config, 'ada@example.com', { days: 1 }));

    const jobs = await cloud.call('list_jobs');

    assert.deepEqual(jobs.data, []);
    await assertRefused(cloud.call('list_projects'), 'forbidden');
    await assertRefused(new Cloud(server.url).call('list_jobs'), 'unauthenticated');
    await assertRefused(createToken(config, 'ada@example.com', { days: -1 }), 'invalid input', /days/);
  });
});

test('a cloud is there until it is stopped', async () => {
  await useCloud(async ({ config, server }) => {
    const cloud = new Cloud(server.url);

    const health = await cloud.call('get_health');
    await assertRefused(CloudServer.start(config), 'unavailable', /cannot serve on/);
    await server.stop();
    await server.stop();

    assert.equal(health.status, 'ok');
    await assertRefused(cloud.call('get_health'), 'unavailable');
  });
});

test('a configuration that makes no sense is refused', async () => {
  await assertRefused(CloudServer.start('port = 1'), 'invalid input', /port/);
});

test('the operations say what they take', () => {
  const getData = listOperations().find((operation) => operation.name === 'get_data');

  assert.deepEqual(getData?.takes, ['id']);
  assert.equal(getData?.gives, 'file');
});

/** Checks that a promise is refused with a `CloudError` of a kind, whose message has some words. */
async function assertRefused(promise: Promise<unknown>, kind: ErrorKind, words = /./): Promise<void> {
  await assert.rejects(promise, (error) => {
    assert.ok(error instanceof CloudError, `${error}`);
    assert.equal(error.kind, kind);
    assert.match(error.message, words);
    return true;
  });
}
