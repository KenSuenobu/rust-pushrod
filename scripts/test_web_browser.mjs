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

// Tests chassis/web/browser.js, the page's script for keys and the clipboard (issue #960), with a
// small stand-in for the page.
//
// Usage: node --test scripts/test_web_browser.mjs

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

const root = resolve(import.meta.dirname, "..");
const read = (path) => readFileSync(join(root, path), "utf8");

/** Waits long enough for a refused write to be noticed. */
const later = () => new Promise((done) => setTimeout(done, 20));

/**
 * Loads the script in a stand-in for a page.
 *
 * @param {object} options What the browser does.
 * @param {boolean} [options.items] Whether it can write a `ClipboardItem`.
 * @param {boolean} [options.refuse] Whether it refuses to write the clipboard, until told otherwise.
 * @returns {object} The page: what the script did, and ways to act on it.
 */
function open({ items = true, refuse = false } = {}) {
  const page = { files: new Map(), listeners: {}, sent: [], clipboard: null, refuse };
  const set = async (text) => {
    if (page.refuse) {
      throw new Error("NotAllowedError");
    }

    page.clipboard = text;
  };
  const clipboard = { writeText: set };

  if (items) {
    clipboard.write = async ([item]) => set(await (await item.data["text/plain"]).text());
  }

  const context = {
    navigator: { clipboard },
    window: {
      addEventListener: (name, run) => { page.listeners[name] = run; },
      dispatchEvent: (event) => page.sent.push(event),
    },
    ClipboardItem: items ? class { constructor(data) { this.data = data; } } : undefined,
    KeyboardEvent: class { constructor(type, init) { Object.assign(this, { type }, init); } },
    Blob,
    // The patience for a copy runs out at once.
    setTimeout: (run) => setTimeout(run, 5),
  };

  runInNewContext(`${read("chassis/web/browser.js")}\nthis.api = chassisBrowser;`, context);
  page.api = context.api;
  page.api.start({ FS: { writeFile: (path, data) => page.files.set(path, data) } });
  page.press = (key, modifiers = {}) => {
    const code = /^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : key;
    const event = { key, code, keyCode: key.toUpperCase().charCodeAt(0), prevented: false, ...modifiers };

    event.preventDefault = () => { event.prevented = true; };
    page.listeners.keydown(event);
    return event.prevented;
  };

  return page;
}

test("the folder is the one Chassis uses", () => {
  const [, there] = read("chassis/src/web.rs").match(/pub const MAILBOX: &str = ("[^"]+");/);

  assert.ok(read("chassis/web/browser.js").includes(`var MAILBOX = ${there};`));
});

test("the script can't send anything, and the page loads it", () => {
  assert.doesNotMatch(read("chassis/web/browser.js"), /fetch|XMLHttpRequest|sendBeacon|WebSocket|EventSource|https?:\/\/(?!www\.apache)/);
  assert.match(read("chassis/web/index.html"), /<script src="browser\.js">[\s\S]*chassisBrowser\.start\(Module\)/);
});

test("the browser doesn't act on Chassis's keys", () => {
  const page = open();
  const ctrl = { ctrlKey: true };
  const other = { altKey: true, shiftKey: true };

  for (const key of ["a", "d", "f", "o", "r", "s", "y", "z"]) {
    assert.equal(page.press(key, ctrl), true, `Ctrl+${key}`);
    assert.equal(page.press(key, { metaKey: true }), true, `Cmd+${key}`);
  }

  assert.equal(page.press("F", { ctrlKey: true, shiftKey: true }), true);
  assert.equal(page.press("F5"), true);
  assert.equal(page.press("F5", { shiftKey: true }), true);

  for (const key of ["n", "p", "r", "s"]) {
    assert.equal(page.press(key, other), true, `Alt+Shift+${key}`);
  }
});

test("the browser keeps its own keys, and cut, copy, and paste", () => {
  const page = open();

  for (const key of ["c", "x", "v", "l", "t", "+", "-"]) {
    assert.equal(page.press(key, { ctrlKey: true }), false, key);
  }

  assert.equal(page.press("R", { ctrlKey: true, shiftKey: true }), false);
  assert.equal(page.press("F5", { ctrlKey: true }), false);
  assert.equal(page.press("s"), false);
  // AltGr, which types letters on some keyboards.
  assert.equal(page.press("s", { ctrlKey: true, altKey: true }), false);
});

test("pasted text is left for Chassis", () => {
  const page = open();
  let prevented = false;

  page.listeners.paste({
    preventDefault: () => { prevented = true; },
    clipboardData: { getData: () => "one\r\ntwo" },
  });
  assert.equal(page.files.get("/tmp/chassis/paste"), "one\ntwo");
  assert.equal(prevented, true);

  page.files.clear();
  page.listeners.paste({ preventDefault() {}, clipboardData: { getData: () => "" } });
  assert.equal(page.files.size, 0);
});

test("a copying key tells Chassis, and what it copies reaches the computer", async () => {
  for (const items of [true, false]) {
    const page = open({ items });

    page.press("c", { ctrlKey: true });
    assert.equal(page.files.has("/tmp/chassis/copy"), true);
    page.api.copied("from Chassis");
    await later();
    assert.equal(page.clipboard, "from Chassis");
  }
});

test("a copying key that copies nothing leaves the clipboard", async () => {
  const page = open();

  page.clipboard = "kept";
  page.press("c", { ctrlKey: true });
  await later();
  assert.equal(page.clipboard, "kept");

  page.api.copied("from a menu");
  await later();
  assert.equal(page.clipboard, "from a menu");
});

test("a refused copy is tried again at the next press", async () => {
  const page = open({ items: false, refuse: true });

  page.api.copied("later");
  await later();
  page.refuse = false;
  page.listeners.pointerdown({});
  await later();
  assert.equal(page.clipboard, "later");
});

test("a refused copy is forgotten once the page is left", async () => {
  const page = open({ items: false, refuse: true });

  page.api.copied("old");
  await later();
  page.listeners.blur({});
  page.refuse = false;
  page.listeners.pointerdown({});
  await later();
  assert.equal(page.clipboard, null);
});

test("letting go of Cmd releases the keys pressed with it", () => {
  const page = open();

  page.press("c", { metaKey: true });
  page.listeners.keyup({ key: "Meta" });
  assert.deepEqual(page.sent.map((e) => [e.type, e.keyCode]), [["keyup", 67]]);

  page.listeners.keyup({ key: "Meta" });
  assert.equal(page.sent.length, 1);
});
