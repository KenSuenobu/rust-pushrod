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

// Makes Chassis behave in a browser tab (issue #960): keeps the browser from taking the keys
// Chassis uses, and passes the clipboard between the page and Chassis.  The other side is
// chassis/src/web.rs.  Nothing here uses the network.

/* exported chassisBrowser */
var chassisBrowser = (function () {
  "use strict";

  /** The folder shared with Chassis: `MAILBOX` in chassis/src/web.rs. */
  var MAILBOX = "/tmp/chassis";

  /** How long Chassis has to copy something after a copying key, in milliseconds. */
  var PATIENCE = 500;

  /** Emscripten's object, once it started. */
  var module = null;

  /** The clipboard write a copying key started, waiting for Chassis's text. */
  var waiting = null;

  /** Text the browser refused to copy, to try again at the next key or press. */
  var unsent = null;

  /** The keys pressed while Cmd was down: a browser doesn't say when they are released. */
  var held = {};

  /**
   * Says whether the browser would act on a key Chassis uses, such as Ctrl+S or F5.  Cut, copy, and
   * paste are left to the browser: its events carry the clipboard.
   *
   * @param {KeyboardEvent} event The key.
   * @returns {boolean} Whether to stop the browser from acting on it.
   */
  function taken(event) {
    var command = event.ctrlKey || event.metaKey;

    if (event.key === "F5") {
      // Ctrl+F5 still reloads the page.
      return !command;
    }

    if (event.altKey) {
      // The keys Chassis has in a browser only.  By position: with Alt, a Mac types other letters.
      return !command && event.shiftKey && /^Key[NPRS]$/.test(event.code);
    }

    var letter = event.key.toLowerCase();

    // With Shift, only Find in Project and Redo: Ctrl+Shift+R still reloads the page.
    return command && (event.shiftKey ? /^[fz]$/ : /^[adforsyz]$/).test(letter);
  }

  /** Returns whether a key copies or cuts. */
  function copies(event) {
    return (event.ctrlKey || event.metaKey) && !event.altKey && /^(c|x|insert)$/i.test(event.key);
  }

  /** Returns whether a key pastes. */
  function pastes(event) {
    return ((event.ctrlKey || event.metaKey) && /^v$/i.test(event.key)) || (event.shiftKey && event.key === "Insert");
  }

  /**
   * Copies text to the computer's clipboard.
   *
   * @param {string} text The text.
   */
  function write(text) {
    // Missing on a page served without HTTPS from another computer.
    if (!navigator.clipboard) {
      return;
    }

    unsent = null;
    navigator.clipboard.writeText(text).catch(function () { unsent = text; });
  }

  /**
   * Starts a clipboard write while the key is being handled, which Safari insists on, and gives it
   * the text once Chassis has it.
   */
  function expect() {
    if (typeof ClipboardItem === "undefined" || !navigator.clipboard || !navigator.clipboard.write) {
      return;
    }

    var copy = { text: null };
    var data = new Promise(function (resolve, reject) {
      copy.resolve = resolve;
      copy.reject = reject;
    });

    // Rejected when nothing was copied, which leaves the clipboard as it was.
    data.catch(function () {});
    waiting = copy;
    navigator.clipboard.write([new ClipboardItem({ "text/plain": data })]).catch(function () {
      if (waiting === copy) {
        waiting = null;
      }

      if (copy.text !== null) {
        write(copy.text);
      }
    });
    setTimeout(function () {
      if (waiting === copy) {
        waiting = null;
        copy.reject(new Error("nothing was copied"));
      }
    }, PATIENCE);
  }

  /**
   * Takes the text Chassis copied.
   *
   * @param {string} text The text.
   */
  function copied(text) {
    if (!waiting) {
      write(text);
      return;
    }

    waiting.text = text;
    waiting.resolve(new Blob([text], { type: "text/plain" }));
    waiting = null;
  }

  /** Tries again what the browser refused: a key or a press lets the page copy. */
  function retry() {
    if (unsent !== null) {
      write(unsent);
    }
  }

  /** @param {KeyboardEvent} event A pressed key, before Chassis gets it. */
  function pressed(event) {
    // Not before a paste, which would replace what is about to be pasted.
    if (!pastes(event)) {
      retry();
    }

    if (taken(event)) {
      event.preventDefault();
    }

    if (event.metaKey && event.key !== "Meta") {
      held[event.keyCode] = { key: event.key, code: event.code, keyCode: event.keyCode, which: event.keyCode };
    }

    if (copies(event)) {
      module.FS.writeFile(MAILBOX + "/copy", "");
      expect();
    }
  }

  /** @param {KeyboardEvent} event A released key. */
  function released(event) {
    if (event.key !== "Meta") {
      return;
    }

    var keys = held;

    held = {};
    Object.keys(keys).forEach(function (code) {
      window.dispatchEvent(new KeyboardEvent("keyup", keys[code]));
    });
  }

  /** @param {ClipboardEvent} event A paste, which comes before Chassis handles its key. */
  function pasted(event) {
    var text = event.clipboardData ? event.clipboardData.getData("text/plain") : "";

    if (text) {
      event.preventDefault();
      module.FS.writeFile(MAILBOX + "/paste", text.replace(/\r\n?/g, "\n"));
    }
  }

  /**
   * Starts listening.  Call it from `preRun`, after `chassisPage.start`, which makes the mailbox.
   *
   * @param {object} emscripten Emscripten's `Module`.
   */
  function start(emscripten) {
    module = emscripten;
    window.addEventListener("keydown", pressed, true);
    window.addEventListener("keyup", released, true);
    window.addEventListener("pointerdown", retry, true);
    window.addEventListener("paste", pasted);
    // Elsewhere, something newer may be copied: that one stays.
    window.addEventListener("blur", function () { unsent = null; });
  }

  return { start: start, copied: copied };
})();
