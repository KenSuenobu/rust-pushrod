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

// How Try Chassis loads (issue #962): the program is fetched here, so the page can show how far
// along it is, and a phone is shown a picture instead.  Only the page's own files are fetched.

/* exported chassisLoading */
var chassisLoading = (function () {
  "use strict";

  /** The screens too small for Chassis: a narrow one, or a low one worked with a finger. */
  var PHONE = "(max-width: 700px), (max-height: 500px) and (pointer: coarse)";

  /**
   * Says how far along the download is.  The browser counts the bytes of the program as it
   * unpacks them; the text counts the megabytes sent, which are fewer.
   *
   * @param {number} received The bytes of the program so far.
   * @param {{download: number, wasm: number}} sizes The page's compressed size, and the
   *   program's unpacked, from sizes.js.
   * @returns {{part: number, text: string}} The part done, from 0 to 1, and what to show.
   */
  function progress(received, sizes) {
    var part = Math.min(received / sizes.wasm, 1);
    var megabytes = function (bytes) { return (bytes / 1000000).toFixed(1); };

    return {
      part: part,
      text: "Loading Chassis: " + megabytes(part * sizes.download) + " of " + megabytes(sizes.download) + " MB"
    };
  }

  /**
   * Fetches the program, reporting the bytes as they arrive.
   *
   * @param {function(number): void} report Takes the bytes so far.
   * @returns {Promise<Uint8Array|ArrayBuffer>} The program.
   */
  function fetchProgram(report) {
    return fetch("chassis.wasm").then(function (response) {
      if (!response.ok) {
        throw new Error("chassis.wasm: " + response.status);
      }

      // A browser that can't give the parts gives the whole.
      if (!response.body) {
        return response.arrayBuffer();
      }

      var reader = response.body.getReader();
      var parts = [];
      var received = 0;
      var next = function () {
        return reader.read().then(function (result) {
          if (result.done) {
            var program = new Uint8Array(received);
            var at = 0;

            parts.forEach(function (part) {
              program.set(part, at);
              at += part.length;
            });
            return program;
          }

          parts.push(result.value);
          received += result.value.length;
          report(received);
          return next();
        });
      };

      return next();
    });
  }

  /**
   * Makes Emscripten's `Module.instantiateWasm`, which starts the program.
   *
   * @param {{download: number, wasm: number}} sizes From sizes.js.
   * @param {{progress: function(number, string): void, loaded: function(): void,
   *   failed: function(Error): void}} page Shows how it goes.
   * @returns {function(object, function): object} What Emscripten calls with the program's
   *   imports and what to do with the instance.
   */
  function instantiate(sizes, page) {
    return function (imports, done) {
      fetchProgram(function (received) {
        var now = progress(received, sizes);

        page.progress(now.part, now.text);
      }).then(function (program) {
        return WebAssembly.instantiate(program, imports);
      }).then(function (result) {
        page.loaded();
        done(result.instance, result.module);
      }).catch(page.failed);

      // Tells Emscripten that the instance comes later.
      return {};
    };
  }

  /** Adds Emscripten's loader to the page, which starts everything. */
  function run() {
    var script = document.createElement("script");

    script.src = "chassis.js";
    document.body.appendChild(script);
  }

  /**
   * Starts Chassis, or on a phone asks first.
   *
   * @param {{phone: function(function(): void): void}} page Shows the picture, with what to run
   *   if the person wants Chassis all the same.
   */
  function start(page) {
    if (window.matchMedia(PHONE).matches) {
      page.phone(run);
    } else {
      run();
    }
  }

  return { progress: progress, instantiate: instantiate, start: start };
})();
