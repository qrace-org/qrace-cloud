// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2027
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

import {
  formatDocument,
  hoverTooltips,
  LSPClient,
  serverDiagnostics,
  type Transport,
} from "@codemirror/lsp-client";
import type { Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import init, { LanguageServer } from "@qrace/language-server";
import serverAddress from "@qrace/language-server/server.wasm?url";

// the server wants an address for what it is told of, and an editor has one circuit
const CIRCUIT_ADDRESS = "file:///circuit.qasm";
// Shift+Alt+F, by its place on the keyboard: on a Mac it types another letter, so a keymap misses it
const formatKey = EditorView.domEventHandlers({
  keydown: ({ code, shiftKey, altKey }, view) =>
    code === "KeyF" && shiftKey && altKey && formatDocument(view),
});

/**
 * Loads qrace's language server, which runs in the page, and gives what connects one editor to it:
 * marks for mistakes, tooltips, and the key that formats.
 */
export async function loadLanguageServer(): Promise<Extension> {
  await init({ module_or_path: serverAddress });
  const client = new LSPClient({
    extensions: [serverDiagnostics(), hoverTooltips(), formatKey],
  });
  client.connect(makeTransport(new LanguageServer()));
  return client.plugin(CIRCUIT_ADDRESS, "openqasm");
}

/** Passes messages between a client and a server that are in the same page. */
function makeTransport(server: LanguageServer): Transport {
  const handlers = new Set<(message: string) => void>();
  return {
    send(message) {
      for (const answer of server.receive(message)) {
        handlers.forEach((handle) => handle(answer));
      }
    },
    subscribe: (handler) => void handlers.add(handler),
    unsubscribe: (handler) => void handlers.delete(handler),
  };
}
