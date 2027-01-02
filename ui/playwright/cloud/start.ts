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
 * `PATH` does. If `QRACE_LOGS` names a folder, it gets what the programs log, and at the end the runner's databases, which say
 * how far each job came.
 */
import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import {
  appendFileSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { basename, delimiter, join, resolve } from "node:path";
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
const LOGS = process.env.QRACE_LOGS && resolve(process.env.QRACE_LOGS);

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

if (LOGS) mkdirSync(LOGS, { recursive: true });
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
  writeFileSync(join(folder, "cloud.toml"), configureCloud(url, client));

  startProgram("qrace-cloud", "start");
  await waitFor(`${API}/health`, () => true);
  registerRunner();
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

/** Lets a test stop the runner and start it again, also as a digital twin, to see what the pages show meanwhile. */
function startControl(runner: ChildProcess) {
  createServer(async (request, response) => {
    if (request.url === "/stop-runner") {
      programs.delete(runner);
      await end(runner);
    } else {
      configureTwin(request.url === "/start-twin");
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

# nobody listens there
[mail]
server = "127.0.0.1"
port = 9
encryption = "none"
from = "The Test Laboratory <cloud@example.com>"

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

[[logins]]
name = "test"
title = "Test"
kind = "openid"
issuer = "${SIGN_IN_URL}"
client_id = "${client.id}"
client_secret = "${client.secret}"
`;
}

/** Adds the chip to the cloud, and makes a runner for it as the cloud says. Its laboratory lets users calibrate. */
function registerRunner() {
  const command = runToEnd("qrace-cloud", "new-chip", DEVICE).trim();
  const [name, ...words] = command.split(" ");
  // the last one counts: people may type another address than the cloud's own
  const own = ["--url", CLOUD_URL, "--device", DEVICE, "--folder", "."];
  runToEnd(name, ...words, ...own);
  const settings = "\nQRACE_RUNNER_IS_CLOUD_CALIBRATION_ALLOWED=true\n";
  appendFileSync(join(folder, DEVICE, "runner.env"), settings);
}

/** Makes the chip the digital twin of one named `loke`, or a simulated one of its own. */
function configureTwin(isTwin: boolean) {
  const file = join(folder, DEVICE, "runner_config.toml");
  const section = "[general_config]\n";
  const line = 'twin_of = "loke"\n';
  const config = readFileSync(file, "utf-8").replace(line, "");
  writeFileSync(file, config.replace(section, section + (isTwin ? line : "")));
}

/** Runs a program to its end, and gives what it printed. */
function runToEnd(name: string, ...words: string[]): string {
  return execFileSync(name, words, { ...options, encoding: "utf-8" });
}

/** Starts a program and leaves it running. If it ends by itself, everything stops. */
function startProgram(name: string, ...words: string[]): ChildProcess {
  const program = spawn(name, words, {
    ...options,
    stdio: ["ignore", "pipe", "pipe"],
  });
  program.stdout.on("data", (text) => log(name, text));
  program.stderr.on("data", (text) => log(name, text));
  program.on("error", console.error);
  program.on("close", () => {
    if (programs.has(program)) stop(1);
  });
  programs.add(program);
  return program;
}

/** Shows what a program says, and keeps it if somebody wants the logs. */
function log(name: string, text: Buffer) {
  process.stdout.write(text);
  if (LOGS) appendFileSync(join(LOGS, `${name}.log`), text);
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
  if (LOGS) keepRunnerFiles(LOGS);
  process.exit(status);
}

/** Copies the runner's log of failed jobs and its databases, before its folder goes. */
function keepRunnerFiles(logs: string) {
  // the start may have failed before there was one
  if (!existsSync(join(folder, DEVICE))) return;
  const paths = readdirSync(join(folder, DEVICE), { recursive: true });
  for (const path of paths.map(String)) {
    if (/\.(log|db|db-wal)$/.test(path)) {
      copyFileSync(join(folder, DEVICE, path), join(logs, basename(path)));
    }
  }
}

async function end(program: ChildProcess) {
  // a program that has ended cannot be told to
  if (program.kill("SIGTERM")) await once(program, "exit");
}
