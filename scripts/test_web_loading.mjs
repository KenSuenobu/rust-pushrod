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

// Tests the Try Chassis page (issue #962): chassis/web/loading.js with a small stand-in for the
// page, and what the page, the build, and the documentation site's server say about it.
//
// Usage: node --test scripts/test_web_loading.mjs

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

const root = resolve(import.meta.dirname, "..");
const read = (path) => readFileSync(join(root, path), "utf8");

/** The smallest WebAssembly program: its magic number and version. */
const PROGRAM = [0, 97, 115, 109, 1, 0, 0, 0];

/**
 * Loads the script in a stand-in for a page.
 *
 * @param {object} options What the browser does.
 * @param {boolean} [options.phone] Whether the screen is a phone's.
 * @param {number} [options.status] What the server answers.
 * @returns {object} The script's functions, the scripts it added, and what it showed.
 */
function open({ phone = false, status = 200 } = {}) {
  const page = { added: [], shown: [], asked: [] };
  const context = {
    Uint8Array,
    WebAssembly,
    window: { matchMedia: () => ({ matches: phone }) },
    document: {
      createElement: () => ({}),
      body: { appendChild: (script) => page.added.push(script.src) },
    },
    fetch: async (name) => {
      page.asked.push(name);

      const parts = [PROGRAM.slice(0, 4), PROGRAM.slice(4)].map((part) => new Uint8Array(part));

      return {
        ok: status === 200,
        status,
        body: { getReader: () => ({ read: async () => (parts.length ? { done: false, value: parts.shift() } : { done: true }) }) },
      };
    },
  };

  runInNewContext(`${read("chassis/web/loading.js")}\nthis.api = chassisLoading;`, context);
  page.api = context.api;
  page.view = {
    progress: (part, text) => page.shown.push([part, text]),
    loaded: () => page.shown.push("loaded"),
    phone: (anyway) => { page.anyway = anyway; },
  };
  return page;
}

test("the progress counts the megabytes of the download", () => {
  const sizes = { download: 6000000, wasm: 20000000 };
  const { api } = open();

  assert.equal(api.progress(10000000, sizes).text, "Loading Chassis: 3.0 of 6.0 MB");
  assert.equal(api.progress(10000000, sizes).part, 0.5);
  // A program larger than the build said never passes the end.
  assert.equal(api.progress(30000000, sizes).part, 1);
});

test("the program is fetched in parts, shown, and handed to Emscripten", async () => {
  const page = open();
  const done = new Promise((resolve, reject) => {
    page.view.failed = reject;

    const start = page.api.instantiate({ download: 4, wasm: 8 }, page.view);

    assert.equal(Object.keys(start({}, (instance) => resolve(instance))).length, 0);
  });

  assert.ok((await done) instanceof WebAssembly.Instance);
  assert.deepEqual(page.asked, ["chassis.wasm"]);
  assert.deepEqual(page.shown.map((s) => (Array.isArray(s) ? s[0] : s)), [0.5, 1, "loaded"]);
});

test("a program that can't be fetched is said", async () => {
  const page = open({ status: 404 });
  const error = await new Promise((resolve) => {
    page.view.failed = resolve;
    page.api.instantiate({ download: 4, wasm: 8 }, page.view)({}, () => assert.fail("started"));
  });

  assert.match(error.message, /404/);
});

test("a computer loads Chassis at once; a phone only when asked", () => {
  const computer = open();

  computer.api.start(computer.view);
  assert.deepEqual(computer.added, ["chassis.js"]);

  const phone = open({ phone: true });

  phone.api.start(phone.view);
  assert.deepEqual(phone.added, []);
  phone.anyway();
  assert.deepEqual(phone.added, ["chassis.js"]);
});

test("the page has the hint, the loading bar, the phone's picture, and Install in sight", () => {
  const page = read("chassis/web/index.html");

  for (const step of ["Drop a button", "Change its text", "See the code"]) {
    assert.ok(page.includes(`<strong>${step}</strong>`), step);
  }

  assert.match(page, /<header class="header">[\s\S]*Experimental[\s\S]*Install Chassis<\/a>\s*<\/header>/);
  assert.match(page, /\.header \{\s*position: sticky;/);
  assert.match(page, /role="progressbar"/);
  assert.match(page, /"phone\.png"/);
  // chassis.js is added by loading.js alone, or a phone would be sent it.
  assert.doesNotMatch(page, /src="chassis\.js"/);
  assert.match(page, /sizes\.js[\s\S]*loading\.js[\s\S]*instantiateWasm[\s\S]*chassisLoading\.start/);
});

test("the download's progress leaves the reason for waiting in sight", () => {
  const element = () => ({ style: {}, setAttribute() {}, addEventListener() {}, textContent: "" });
  const elements = {};
  let waiting;
  let view;
  const context = {
    document: { getElementById: (id) => (elements[id] ??= element()) },
    window: { addEventListener() {} },
    chassisSizes: {},
    chassisLoading: { instantiate: (sizes, page) => { view = page; } },
    chassisPage: { start: (module, page) => { waiting = page.waiting; } },
    chassisBrowser: { start() {} },
  };
  const script = read("chassis/web/index.html").match(/<script>\s*\/\/ Emscripten reads[\s\S]*?<\/script>/)[0];

  runInNewContext(`${script.slice("<script>".length, -"</script>".length)}\nthis.module = Module;`, context);
  context.module.preRun[0]();
  view.progress(0.25, "Loading Chassis: 1.0 of 4.0 MB");
  assert.equal(elements.status.textContent, "Loading Chassis: 1.0 of 4.0 MB");
  waiting("Chassis is open in another tab.");
  view.progress(0.5, "Loading Chassis: 2.0 of 4.0 MB");
  assert.equal(elements.status.textContent, "Chassis is open in another tab.");
});

test("the build gathers everything the page asks for", () => {
  const build = read("scripts/build_web_chassis.sh");

  for (const file of ["chassis/web/loading.js", "sizes.js", "phone.png", "var chassisSizes = { download: %d, wasm: %d };"]) {
    assert.ok(build.includes(file), file);
  }
});

test("the site publishes the page from the release, compressed, and the README links to it", () => {
  const workflow = read(".github/workflows/docs.yml");

  assert.match(workflow, /scripts\/build_web_chassis\.sh "\$RUNNER_TEMP\/try-chassis"/);
  assert.match(workflow, /path: pushrod-docs\/build\/try-chassis/);
  assert.match(read("pushrod-docs/nginx.conf"), /location \/try-chassis\/ \{[^}]*gzip_types [^;]*application\/wasm/);
  assert.ok(read("README.md").includes("https://pushrod.nobudata.com/try-chassis/"));
});
