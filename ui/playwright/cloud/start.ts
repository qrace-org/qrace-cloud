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
 * Starts all that the pages need, until Ctrl+C: a cloud with the built pages, a runner with a simulated chip, and a place
 * to sign in. What they keep is in a temporary folder, which goes with them.
 *
 *   node playwright/cloud/start.ts [address that people type, if it is not the cloud's own]
 *
 * It needs the programs `qrace-cloud` and `qrace-runner`, from the `PATH`, or from the folders that `QRACE_PROGRAMS` names as
 * `PATH` does.
 */
import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { appendFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { delimiter, join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import {
  ADMINISTRATOR,
  RUNNER_PORT,
  CLOUD_PORT,
  CLOUD_URL,
  CONTROL_PORT,
  SIGN_IN_URL,
} from "./addresses.ts";
import { type Client, startSignIn } from "./sign-in.ts";

const PAGES = resolve(import.meta.dirname, "../../dist");
const API = `${CLOUD_URL}/api/v1`;
const DEVICE = "sim_2q";
// asks whether the runner is there, before anyone signs in
const WATCHER = "watcher@example.com";
const START_SECONDS = 60;

const folder = mkdtempSync(join(tmpdir(), "qrace-ui-"));
const path = [process.env.QRACE_PROGRAMS, process.env.PATH];
const options = {
  cwd: folder,
  env: { ...process.env, PATH: path.filter(Boolean).join(delimiter) },
};
const programs = new Set<ChildProcess>();
let isStopping = false;

process.on("exit", () => {
  programs.forEach((program) => program.kill());
  rmSync(folder, { recursive: true, force: true });
});
process.on("SIGINT", () => stop(0));
process.on("SIGTERM", () => stop(0));
// the terminal was closed
process.on("SIGHUP", () => stop(0));

try {
  await start(process.argv[2] ?? CLOUD_URL);
} catch (error) {
  console.error(error);
  await stop(1);
}

/** Starts everything, for people who type `url`. */
async function start(url: string) {
  const client = { id: "the-cloud", secret: randomUUID() };
  await startSignIn(SIGN_IN_URL, client);
  runToEnd("qrace-runner", "provision", DEVICE, "--device", DEVICE, "--folder", ".");
  writeFileSync(join(folder, "cloud.toml"), configureCloud(url, client));

  startProgram("qrace-cloud", "start");
  await waitFor(`${API}/health`, () => true);
  await connectRunner();
  startControl(await startRunner());

  console.log(`The cloud is ready at ${url}`);
  console.log(`Sign in at ${url}/api/v1/auth/test/login with any email`);
  console.log(`${ADMINISTRATOR} is an administrator`);
}

/** Starts the runner, and waits until the cloud knows. */
async function startRunner(): Promise<ChildProcess> {
  const runner = startProgram(
    "qrace-runner",
    ...["start", "--host", "127.0.0.1"],
    ...["--port", `${RUNNER_PORT}`, "--env-file", `${DEVICE}/runner.env`],
  );
  const token = runToEnd("qrace-cloud", "token", WATCHER).trim();
  await waitFor(
    `${API}/devices/${DEVICE}`,
    (device) => device.is_online === true,
    token,
  );
  return runner;
}

/** Lets a test stop the runner and start it again, to see what the pages show meanwhile. */
function startControl(runner: ChildProcess) {
  createServer(async (request, response) => {
    if (request.url === "/stop-runner") {
      programs.delete(runner);
      await end(runner);
    } else {
      runner = await startRunner();
    }
    response.end();
  }).listen(CONTROL_PORT, "127.0.0.1");
}

function configureCloud(url: string, client: Client): string {
  return `
server = { url = "${url}", address = "127.0.0.1:${CLOUD_PORT}", folder = "cloud-files", pages = "${PAGES}" }
database.url = "sqlite://cloud.db"
# all tests come from one address
limits.requests_per_minute = 100000

[accounts]
admins = ["${ADMINISTRATOR}"]
qpu_seconds = 60

[privacy]
controller = "The Test Laboratory"
contact = "privacy@example.com"
legal_basis.service = "Contract, Article 6(1)(b) GDPR"
legal_basis.security = "Legitimate interest, Article 6(1)(f) GDPR"
legal_basis.statistics = "Legitimate interest, Article 6(1)(f) GDPR"
recipients = "We do not sell your data."
transfers = "None."
authority = "The Test Authority"
log_days = 30

[[devices]]
name = "${DEVICE}"
public_key = "${DEVICE}/public-runner-key.pem"

[[logins]]
name = "test"
title = "Test"
kind = "openid"
issuer = "${SIGN_IN_URL}"
client_id = "${client.id}"
client_secret = "${client.secret}"
`;
}

/** Tells the runner where the cloud is, and by which key to know it. */
async function connectRunner() {
  const key = await fetch(`${API}/public-key`);
  writeFileSync(join(folder, DEVICE, "public-cloud-key.pem"), await key.text());
  appendFileSync(
    join(folder, DEVICE, "runner.env"),
    `QRACE_RUNNER_CLOUD_URL=${API}\n`,
  );
}

/** Runs a program to its end, and gives what it printed. */
function runToEnd(name: string, ...words: string[]): string {
  return execFileSync(name, words, { ...options, encoding: "utf-8" });
}

/** Starts a program and leaves it running. If it ends by itself, everything stops. */
function startProgram(name: string, ...words: string[]): ChildProcess {
  const program = spawn(name, words, {
    ...options,
    stdio: ["ignore", "inherit", "inherit"],
  });
  program.on("error", console.error);
  program.on("close", () => {
    if (programs.has(program)) stop(1);
  });
  programs.add(program);
  return program;
}

/** Asks `address` until its answer is the one that is waited for. */
async function waitFor(
  address: string,
  isReady: (answer: Record<string, unknown>) => boolean,
  token = "",
) {
  const headers = { Authorization: `Bearer ${token}` };
  const end = Date.now() + START_SECONDS * 1000;
  while (Date.now() < end) {
    const answer = await fetch(address, { headers }).catch(() => undefined);
    if (answer?.ok && isReady(await answer.json())) return;
    await sleep(200);
  }
  throw new Error(`${address} was not ready in ${START_SECONDS} seconds`);
}

async function stop(status: number) {
  if (isStopping) return;
  isStopping = true;
  await Promise.all([...programs].map(end));
  process.exit(status);
}

async function end(program: ChildProcess) {
  // a program that has ended cannot be told to
  if (program.kill("SIGTERM")) await once(program, "exit");
}
