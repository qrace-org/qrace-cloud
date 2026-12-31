import { readdirSync, readFileSync } from "node:fs";
import path from "path";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import { CLOUD_URL } from "./playwright/cloud/addresses";

// Node 25 onwards has a localStorage of its own, which shadows happy-dom's in the tests, and
// is unusable without a file; Node before 22.4 has no such flag, and refuses one it lacks
const testExecArgv = process.allowedNodeEnvironmentFlags.has(
  "--experimental-webstorage",
)
  ? ["--no-experimental-webstorage"]
  : [];

// the folder of the package that a module is of, and the package's name
const PACKAGE = /^.*\/node_modules\/((?:@[^/]+\/)?[^/]+)/;

const SELECT_STYLE = /\/\* @__PURE__ \*\/ jsx\(\s*"style",.*?nonce\s*\}\s*\),/s;

// https://vitejs.dev/config/
export default defineConfig({
  plugins: [react(), removeSelectStyle(), writeLicenses()],
  test: {
    globals: true,
    include: ["src/**/__tests__/*"],
    environment: "happy-dom",
    setupFiles: "src/setupTests.ts",
    execArgv: testExecArgv,
  },
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
      "react-style-singleton": path.resolve(
        __dirname,
        "./src/lib/style-singleton.ts",
      ),
    },
  },
  // a cloud lets its pages load files alone, and no data: addresses
  build: { assetsInlineLimit: 0 },
  server: {
    host: "127.0.0.1",
    strictPort: true,
    proxy: { "/api": CLOUD_URL },
  },
});

/**
 * Takes out of Radix's select the `<style>` that it adds to a page, which the cloud's Content-Security-Policy refuses.
 * `src/index.css` has the rule in its place.
 */
function removeSelectStyle(): Plugin {
  let isFound = false;
  return {
    name: "remove-select-style",
    apply: "build",
    transform(code, id) {
      if (!id.endsWith("/@radix-ui/react-select/dist/index.mjs")) return;
      if (!SELECT_STYLE.test(code)) {
        this.error("the <style> of Radix's select is not where it was");
      }
      isFound = true;
      return { code: code.replace(SELECT_STYLE, ""), map: null };
    },
    buildEnd(error) {
      if (!error && !isFound) this.error("Radix's select is not where it was");
    },
  };
}

/** Writes `licenses.txt`: the licences of the packages that are in the pages, which ask to go with them. */
function writeLicenses(): Plugin {
  return {
    name: "write-licenses",
    apply: "build",
    generateBundle() {
      const packages = new Map<string, string>();
      for (const id of this.getModuleIds()) {
        const found = PACKAGE.exec(id.replace(/^\0/, ""));
        if (found) packages.set(found[1], found[0]);
      }
      const names = [...packages.keys()].sort();
      const texts = names.map((name) => describe(name, packages.get(name)!));
      const source = texts.join(`\n${"-".repeat(80)}\n\n`);
      this.emitFile({ type: "asset", fileName: "licenses.txt", source });
    },
  };
}

/** The name, version and licence of the package in a folder. */
function describe(name: string, folder: string): string {
  const { version, license } = JSON.parse(
    readFileSync(path.join(folder, "package.json"), "utf-8"),
  );
  const files = readdirSync(folder).filter((file) =>
    /^(licen[cs]e|notice)/i.test(file),
  );
  const texts = files.map((file) =>
    readFileSync(path.join(folder, file), "utf-8"),
  );
  return [`${name} ${version} (${license})\n`, ...texts].join("\n");
}
