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

// Keeps the projects of Chassis in the browser (issue #959): the page's side of
// chassis/src/project/browser_storage.rs and chassis/src/web/projects.rs, which call this script.
//
// Chassis's home folder is a folder of Emscripten's file system that is copied to IndexedDB, the
// browser's own storage on this computer.  The mailbox is a folder in the page's memory, where
// this script leaves files for Chassis.  Nothing here uses the network.

/* exported chassisPage */
var chassisPage = (function () {
  "use strict";

  /** The folder the browser keeps: `HOME` in chassis/src/web.rs. */
  var HOME = "/home/user";

  /** The folder shared with Chassis: `MAILBOX` in chassis/src/web.rs. */
  var MAILBOX = "/tmp/chassis";

  /** The largest zip Chassis reads, in bytes: `MAX_ZIP_BYTES` in chassis/src/project/archive.rs. */
  var MAX_ZIP_BYTES = 64 * 1024 * 1024;

  /** The folder, in the mailbox, of the dropped files that aren't a project's zip. */
  var DROPPED = MAILBOX + "/drop";

  /** How long another tab may take to close before the page says it waits, in milliseconds. */
  var PATIENCE = 500;

  /** Emscripten's object, once it started. */
  var module = null;

  /** Shows text in the page: `kept` where the projects are, `waiting` why Chassis isn't here yet. */
  var show = null;

  /** Why the browser can't keep projects; empty while it can. */
  var refused = "";

  /** A copy to the browser's storage is under way, and another was asked for meanwhile. */
  var copying = false;
  var again = false;

  /** There are changes that aren't in the browser's storage. */
  var unkept = false;

  /** The last copy failed, and the page says so. */
  var failed = false;

  /** The file input `choose` opened; Safari forgets one nothing refers to. */
  var picker = null;

  /** The browser was asked not to clear its storage. */
  var asked = false;

  /**
   * Runs a function once no other tab has Chassis open: two would overwrite each other's projects.
   *
   * @param {function(): void} next What to run.
   */
  function whenAlone(next) {
    var locks = navigator.locks;

    // Missing on a page served without HTTPS from another computer.
    if (!locks) {
      next();
      return;
    }

    var started = false;
    var begin = function () {
      if (!started) {
        started = true;
        clearTimeout(timer);
        next();
      }
    };
    var timer = setTimeout(function () {
      show.waiting("Chassis is open in another tab. Close it there, and it opens here.");
    }, PATIENCE);

    locks.request("chassis-projects", function () {
      begin();
      // Held until the page closes.
      return new Promise(function () {});
    }).catch(begin);
  }

  /**
   * Reads the projects from the browser's storage before Chassis starts.  Call it from `preRun`.
   *
   * @param {object} emscripten Emscripten's `Module`.
   * @param {{kept: function(string): void, waiting: function(string): void}} page Shows text.
   */
  function start(emscripten, page) {
    module = emscripten;
    show = page;
    module.addRunDependency("projects");
    module.FS.mkdirTree(HOME);
    module.FS.mkdirTree(MAILBOX);

    window.addEventListener("dragover", function (event) { event.preventDefault(); });
    window.addEventListener("drop", dropped);
    window.addEventListener("beforeunload", function (event) {
      if (unkept && hasProjects()) {
        event.preventDefault();
      }
    });

    whenAlone(function () {
      var done = function (error) {
        if (error) {
          // Never copied back: what couldn't be read would be deleted.
          refuse(error);
        }

        module.removeRunDependency("projects");
      };

      try {
        module.FS.mount(module.IDBFS, {}, HOME);
        module.FS.syncfs(true, done);
      } catch (error) {
        done(error);
      }
    });
  }

  /**
   * Notes that the browser can't keep projects, and says so.
   *
   * @param {*} error Why.
   */
  function refuse(error) {
    refused = String(error);
    console.error("Chassis can't keep projects in this browser:", error);
    show.kept("But this browser refuses to keep them (" + refused + "): use Download Project before you close the page.");
  }

  /** Returns whether there is any project; Chassis's own settings are in a hidden folder. */
  function hasProjects() {
    return module.FS.readdir(HOME).some(function (name) { return !name.startsWith("."); });
  }

  /**
   * Leaves Chassis the answer to `keep`.
   *
   * @param {string} text `ok`, or why the projects aren't kept.
   */
  function answer(text) {
    module.FS.writeFile(MAILBOX + "/kept", text);
  }

  /** Copies what changed to the browser's storage.  Chassis finds the answer in the mailbox. */
  function keep() {
    unkept = true;

    if (refused) {
      answer(refused);
      return;
    }

    if (copying) {
      again = true;
      return;
    }

    copying = true;
    module.FS.syncfs(false, function (error) {
      copying = false;

      if (again) {
        again = false;
        keep();
        return;
      }

      unkept = Boolean(error);

      if (error) {
        failed = true;
        console.error("Chassis couldn't keep the projects:", error);
        show.kept("The last changes couldn't be kept (" + error + "): use Download Project.");
        answer(String(error));
      } else {
        if (failed) {
          failed = false;
          show.kept("The last changes are kept again. Use Download Project for a copy of your own.");
        }

        answer("ok");
        askToStay();
      }
    });
  }

  /** Asks the browser, once there is a project, not to clear it when space runs low. */
  function askToStay() {
    if (asked || !hasProjects()) {
      return;
    }

    asked = true;

    if (!navigator.storage || !navigator.storage.persist) {
      return;
    }

    navigator.storage.persist().then(function (granted) {
      if (granted) {
        show.kept("The browser agreed not to clear them by itself. Clearing its data still does: use Download Project for a copy of your own.");
      }
    }).catch(function (error) {
      console.error("The browser wasn't asked to keep the projects:", error);
    });
  }

  /**
   * Leaves Chassis a zip from the computer.
   *
   * @param {File} file The file; Chassis checks it, and says what is wrong with it.
   */
  function receive(file) {
    // One byte too many is enough for Chassis to refuse a huge file.
    file.slice(0, MAX_ZIP_BYTES + 1).arrayBuffer().then(function (bytes) {
      module.FS.writeFile(MAILBOX + "/open.zip", new Uint8Array(bytes));
    }).catch(function (error) {
      console.error("The file couldn't be read:", error);
      show.waiting("The file couldn't be read: " + error);
    });
  }

  /**
   * Leaves Chassis files to add to the open project.  All arrive at once; one over the size limit
   * is left out, as part of it would be of no use.
   *
   * @param {File[]} files The files.
   */
  function add(files) {
    var fitting = files.filter(function (file) { return file.size <= MAX_ZIP_BYTES; });
    var large = files.length - fitting.length;

    if (large > 0) {
      show.waiting("Left out " + large + " dropped file(s) over 64 MB.");
    }

    Promise.all(fitting.map(function (file) { return file.arrayBuffer(); })).then(function (contents) {
      var taken = {};

      module.FS.mkdirTree(DROPPED);
      contents.forEach(function (bytes, index) {
        var name = fitting[index].name.replace(/[\/\\]/g, "_");

        // Two files of one name both arrive; `.` and `..` aren't names.
        while (taken[name] || name === "." || name === "..") {
          name = index + "-" + name;
        }

        taken[name] = true;
        module.FS.writeFile(DROPPED + "/" + name, new Uint8Array(bytes));
      });
    }).catch(function (error) {
      console.error("The files couldn't be read:", error);
      show.waiting("The files couldn't be read: " + error);
    });
  }

  /**
   * Takes files dropped on the page, which the browser would otherwise open in Chassis's place.  A
   * zip on its own is a project to open; anything else is added to the open project.
   *
   * @param {DragEvent} event The drop.
   */
  function dropped(event) {
    event.preventDefault();

    var files = event.dataTransfer ? Array.from(event.dataTransfer.files) : [];

    if (files.length === 1 && /\.zip$/i.test(files[0].name)) {
      receive(files[0]);
    } else if (files.length > 0) {
      add(files);
    }
  }

  /** Lets the person choose a zip on the computer. */
  function choose() {
    var input = document.createElement("input");

    picker = input;
    input.type = "file";
    input.accept = ".zip,application/zip";
    input.addEventListener("change", function () {
      picker = null;

      if (input.files.length > 0) {
        receive(input.files[0]);
      }
    });
    input.click();
  }

  /**
   * Downloads the zip Chassis left in the mailbox.
   *
   * @param {string} name The file name.
   */
  function download(name) {
    var path = MAILBOX + "/download.zip";
    var address = URL.createObjectURL(new Blob([module.FS.readFile(path)], { type: "application/zip" }));
    var link = document.createElement("a");

    module.FS.unlink(path);
    link.href = address;
    link.download = name;
    link.click();
    // The browser has started reading it by then.
    setTimeout(function () { URL.revokeObjectURL(address); }, 60000);
  }

  return { start: start, keep: keep, choose: choose, download: download };
})();
