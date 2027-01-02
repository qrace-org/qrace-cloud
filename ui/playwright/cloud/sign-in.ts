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

import {
  createHash,
  generateKeyPairSync,
  type KeyObject,
  randomUUID,
  sign,
} from "node:crypto";
import { once } from "node:events";
import {
  createServer,
  type IncomingMessage,
  type ServerResponse,
} from "node:http";

const KEY_ID = "1";
const TOKEN_SECONDS = 60;

/** The cloud, as the sign-in knows it. */
export interface Client {
  id: string;
  secret: string;
}

/**
 * Starts a sign-in as a university has one, in OpenID Connect, for tests: whoever comes types an email, and is believed.
 *
 * @param url - where it is to be
 * @param client - who may send people here
 */
export async function startSignIn(url: string, client: Client) {
  const signIn = new SignIn(url, client);
  const { hostname, port } = new URL(url);
  const server = createServer((request, response) => {
    signIn.answer(request, response).catch((error) => {
      console.error(error);
      response.writeHead(500).end();
    });
  });
  await once(server.listen(Number(port), hostname), "listening");
}

/** A person on their way through the sign-in. */
interface Visit {
  query: URLSearchParams;
  email?: string;
}

class SignIn {
  private readonly keys = generateKeyPairSync("ed25519");
  /** By the code that the cloud shows in the end, to learn who it was. */
  private readonly visits = new Map<string, Visit>();
  private readonly url: string;
  private readonly client: Client;

  constructor(url: string, client: Client) {
    this.url = url;
    this.client = client;
  }

  async answer(request: IncomingMessage, response: ServerResponse) {
    const { pathname, searchParams } = new URL(request.url!, this.url);
    switch (pathname) {
      case "/.well-known/openid-configuration":
        return sendJson(response, 200, this.describe());
      case "/keys":
        return sendJson(response, 200, { keys: [this.getPublicKey()] });
      case "/authorize":
        return this.askForEmail(response, searchParams);
      case "/continue":
        return this.sendBack(response, searchParams);
      case "/token":
        return this.sendToken(request, response);
      default:
        return sendJson(response, 404, { error: "not_found" });
    }
  }

  private describe() {
    return {
      issuer: this.url,
      authorization_endpoint: `${this.url}/authorize`,
      token_endpoint: `${this.url}/token`,
      jwks_uri: `${this.url}/keys`,
      response_types_supported: ["code"],
      subject_types_supported: ["public"],
      id_token_signing_alg_values_supported: ["EdDSA"],
    };
  }

  private getPublicKey() {
    const key = this.keys.publicKey.export({ format: "jwk" });
    return { ...key, use: "sig", alg: "EdDSA", kid: KEY_ID };
  }

  private askForEmail(response: ServerResponse, query: URLSearchParams) {
    const code = randomUUID();
    this.visits.set(code, { query });
    response.writeHead(200, { "Content-Type": "text/html" }).end(`<!doctype html>
<html lang="en">
  <title>Sign in for tests</title><link rel="icon" href="data:,">
  <form action="/continue">
    <input type="hidden" name="code" value="${code}" />
    <label>Email <input type="email" name="email" required autofocus /></label>
    <button>Sign in</button>
  </form>
</html>
`);
  }

  private sendBack(response: ServerResponse, answers: URLSearchParams) {
    const code = answers.get("code") ?? "";
    const visit = this.visits.get(code);
    if (!visit) return sendJson(response, 400, { error: "invalid_request" });

    visit.email = answers.get("email") ?? undefined;
    const back = new URL(visit.query.get("redirect_uri")!);
    back.searchParams.set("code", code);
    back.searchParams.set("state", visit.query.get("state") ?? "");
    response.writeHead(303, { Location: back.href }).end();
  }

  private async sendToken(request: IncomingMessage, response: ServerResponse) {
    const body = Buffer.concat(await request.toArray());
    const form = new URLSearchParams(body.toString());
    const code = form.get("code") ?? "";
    const visit = this.visits.get(code);
    this.visits.delete(code);

    if (!visit?.email) return sendJson(response, 400, { error: "invalid_grant" });
    if (!this.isFromClient(request) || !isSender(form, visit)) {
      return sendJson(response, 401, { error: "invalid_client" });
    }
    sendJson(response, 200, {
      access_token: randomUUID(),
      token_type: "Bearer",
      id_token: signToken(this.keys.privateKey, this.makeClaims(visit)),
    });
  }

  private isFromClient(request: IncomingMessage): boolean {
    const { id, secret } = this.client;
    const credentials = Buffer.from(`${id}:${secret}`).toString("base64");
    return request.headers.authorization === `Basic ${credentials}`;
  }

  private makeClaims({ query, email }: Visit) {
    const now = Math.floor(Date.now() / 1000);
    return {
      iss: this.url,
      aud: this.client.id,
      sub: email,
      email,
      email_verified: true,
      nonce: query.get("nonce"),
      iat: now,
      exp: now + TOKEN_SECONDS,
    };
  }
}

/** Whether this is who sent the person here: only they know the text whose hash came along. */
function isSender(form: URLSearchParams, { query }: Visit): boolean {
  const verifier = form.get("code_verifier") ?? "";
  const challenge = createHash("sha256").update(verifier).digest("base64url");
  return challenge === query.get("code_challenge");
}

function signToken(key: KeyObject, claims: object): string {
  const content = [{ alg: "EdDSA", kid: KEY_ID }, claims]
    .map((part) => Buffer.from(JSON.stringify(part)).toString("base64url"))
    .join(".");
  return `${content}.${sign(null, Buffer.from(content), key).toString("base64url")}`;
}

function sendJson(response: ServerResponse, status: number, body: object) {
  response
    .writeHead(status, { "Content-Type": "application/json" })
    .end(JSON.stringify(body));
}
