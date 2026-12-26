// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

// Tests chassis/web/projects.js, the page's script that keeps projects in the browser (issue
// #959), with a small stand-in for the page and for Emscripten's file system.
//
// Usage: node --test scripts/test_web_projects.mjs

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { setImmediate as turn } from "node:timers/promises";
import { runInNewContext } from "node:vm";

const root = resolve(import.meta.dirname, "..");
const read = (path) => readFileSync(join(root, path), "utf8");

/**
 * Loads the script in a stand-in for a page.
 *
 * @param {object} options What the browser does.
 * @param {*} [options.loadError] The error of reading the browser's storage.
 * @param {boolean} [options.persist] Whether the browser agrees to keep its storage.
 * @param {boolean} [options.otherTab] Whether another tab has Chassis open.
 * @returns {object} The page: what the script did, and ways to act on it.
 */
function open({ loadError = null, persist = false, otherTab = false } = {}) {
  const page = {
    files: new Map(),
    folders: [".", ".."],
    copies: [],
    dependencies: new Set(),
    kept: [],
    waiting: [],
    listeners: {},
    clicked: [],
    persistCalls: 0,
    release: null,
  };
  const module = {
    IDBFS: "IDBFS",
    FS: {
      mkdirTree() {},
      mount(type, _, folder) { page.mounted = [type, folder]; },
      syncfs(populate, done) {
        if (populate) {
          done(loadError);
        } else {
          page.copies.push(done);
        }
      },
      readdir: () => page.folders,
      writeFile: (path, data) => page.files.set(path, data),
      readFile: (path) => page.files.get(path),
      unlink: (path) => page.files.delete(path),
    },
    addRunDependency: (name) => page.dependencies.add(name),
    removeRunDependency: (name) => page.dependencies.delete(name),
  };
  const context = {
    navigator: {
      locks: {
        request(_, granted) {
          if (otherTab) {
            page.release = granted;
            return new Promise(() => {});
          }

          return Promise.resolve(granted());
        },
      },
      storage: {
        persist() {
          page.persistCalls += 1;
          return Promise.resolve(persist);
        },
      },
    },
    window: { addEventListener: (name, run) => { page.listeners[name] = run; } },
    document: {
      createElement(name) {
        const element = {
          name,
          files: [],
          addEventListener: (event, run) => { element[event] = run; },
          click: () => page.clicked.push(element),
        };

        return element;
      },
    },
    URL: { createObjectURL: (blob) => { page.blob = blob; return "blob:1"; }, revokeObjectURL() {} },
    Blob,
    Uint8Array,
    console: { error() {} },
    // The page's patience runs out at once; the delayed clean-up of a download isn't waited for.
    setTimeout: (run, delay) => (delay < 1000 ? setTimeout(run, 0) : 0),
    clearTimeout,
  };

  runInNewContext(`${read("chassis/web/projects.js")}\nthis.api = chassisPage;`, context);
  page.api = context.api;
  page.api.start(module, {
    kept: (text) => page.kept.push(text),
    waiting: (text) => page.waiting.push(text),
  });
  page.answer = () => page.files.get("/tmp/chassis/kept");
  page.leaving = () => {
    let stopped = false;

    page.listeners.beforeunload({ preventDefault: () => { stopped = true; } });
    return stopped;
  };

  return page;
}

/** Makes a file as the browser gives one. */
const file = (text) => new Blob([text]);

/** Makes a file with a name, as a drop gives one. */
const named = (name, text) => Object.assign(file(text), { name });

test("the folders are the ones Chassis uses", () => {
  const script = read("chassis/web/projects.js");
  const rust = read("chassis/src/web.rs");

  for (const name of ["HOME", "MAILBOX"]) {
    const [, there] = rust.match(new RegExp(`pub const ${name}: &str = ("[^"]+");`));

    assert.ok(script.includes(`var ${name} = ${there};`), name);
  }

  assert.ok(read("chassis/src/project/archive.rs").includes("MAX_ZIP_BYTES: usize = 64 * 1024 * 1024;"));
  assert.ok(script.includes("MAX_ZIP_BYTES = 64 * 1024 * 1024;"));
});

test("the script can't send anything", () => {
  const script = read("chassis/web/projects.js");

  assert.doesNotMatch(script, /fetch|XMLHttpRequest|sendBeacon|WebSocket|EventSource|https?:\/\/(?!www\.apache)/);
  assert.match(read("chassis/web/index.html"), /default-src 'none';.*connect-src 'self';.*form-action 'none'/);
});

test("Chassis starts once the projects are read", async () => {
  const page = open();

  await turn();
  assert.deepEqual(page.mounted, ["IDBFS", "/home/user"]);
  assert.equal(page.dependencies.size, 0);
});

test("Chassis waits while another tab has it open", async () => {
  const page = open({ otherTab: true });

  await new Promise((done) => setTimeout(done, 20));
  assert.equal(page.dependencies.size, 1);
  assert.equal(page.mounted, undefined);
  assert.match(page.waiting[0], /open in another tab/);

  page.release();
  assert.equal(page.dependencies.size, 0);
});

test("a change is answered once it is kept, and leaving before then asks", () => {
  const page = open();

  page.folders.push("hello");
  page.api.keep();
  assert.equal(page.answer(), undefined);
  assert.equal(page.leaving(), true);

  page.copies.shift()(null);
  assert.equal(page.answer(), "ok");
  assert.equal(page.leaving(), false);
});

test("changes made during a copy are copied before the answer", () => {
  const page = open();

  page.api.keep();
  page.api.keep();
  page.api.keep();
  assert.equal(page.copies.length, 1);

  page.copies.shift()(null);
  assert.equal(page.answer(), undefined);
  assert.equal(page.copies.length, 1);

  page.copies.shift()(null);
  assert.equal(page.answer(), "ok");
  assert.equal(page.copies.length, 0);
});

test("a failed copy says so, until one works", () => {
  const page = open();

  page.folders.push("hello");
  page.api.keep();
  page.copies.shift()("QuotaExceededError");
  assert.equal(page.answer(), "QuotaExceededError");
  assert.match(page.kept.at(-1), /couldn't be kept/);
  assert.equal(page.leaving(), true);

  page.api.keep();
  page.copies.shift()(null);
  assert.equal(page.answer(), "ok");
  assert.match(page.kept.at(-1), /kept again/);
});

test("projects that couldn't be read are never overwritten", async () => {
  const page = open({ loadError: "SecurityError" });

  await turn();
  assert.equal(page.dependencies.size, 0, "Chassis starts all the same");
  assert.match(page.kept.at(-1), /refuses to keep them \(SecurityError\)/);
  page.api.keep();
  assert.equal(page.copies.length, 0);
  assert.equal(page.answer(), "SecurityError");
});

test("the browser is asked once to keep its storage, when there is a project", async () => {
  const page = open({ persist: true });
  const keep = () => {
    page.api.keep();
    page.copies.shift()(null);
  };

  page.folders.push(".config");
  keep();
  assert.equal(page.persistCalls, 0);

  page.folders.push("hello");
  keep();
  keep();
  await turn();
  assert.equal(page.persistCalls, 1);
  assert.match(page.kept.at(-1), /agreed/);
});

test("a dropped or chosen file goes to Chassis, and the browser doesn't open it", async () => {
  const page = open();
  let stopped = 0;
  const event = { preventDefault: () => { stopped += 1; }, dataTransfer: { files: [named("hello.zip", "dropped")] } };

  page.listeners.dragover(event);
  page.listeners.drop(event);
  await new Promise((done) => setTimeout(done, 20));
  assert.equal(stopped, 2);
  assert.equal(Buffer.from(page.files.get("/tmp/chassis/open.zip")).toString(), "dropped");

  page.api.choose();

  const input = page.clicked.at(-1);

  assert.equal(input.type, "file");
  input.files = [file("chosen")];
  input.change();
  await new Promise((done) => setTimeout(done, 20));
  assert.equal(Buffer.from(page.files.get("/tmp/chassis/open.zip")).toString(), "chosen");
});

test("a download is a file of the page's own", async () => {
  const page = open();

  page.files.set("/tmp/chassis/download.zip", Buffer.from("zip"));
  page.api.download("hello.zip");

  const link = page.clicked.at(-1);

  assert.deepEqual([link.name, link.download, link.href], ["a", "hello.zip", "blob:1"]);
  assert.equal(await page.blob.text(), "zip");
  assert.equal(page.files.has("/tmp/chassis/download.zip"), false);
});

test("other dropped files are left to be added to the project", async () => {
  const page = open();
  const huge = { name: "huge.bin", size: 64 * 1024 * 1024 + 1 };
  const files = [named("logo.png", "one"), named("logo.png", "two"), named("a.zip", "three"), huge];

  page.listeners.drop({ preventDefault() {}, dataTransfer: { files } });
  await new Promise((done) => setTimeout(done, 20));

  const dropped = [...page.files.keys()].filter((path) => path.startsWith("/tmp/chassis/drop/"));

  assert.deepEqual(dropped.sort(), [
    "/tmp/chassis/drop/1-logo.png",
    "/tmp/chassis/drop/a.zip",
    "/tmp/chassis/drop/logo.png",
  ]);
  assert.equal(page.files.has("/tmp/chassis/open.zip"), false);
  assert.match(page.waiting.at(-1), /Left out 1 /);
});
