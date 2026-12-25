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

// Checks that Chassis in the browser generates the same code as on the desktop (issue #958).
//
// Runs the WebAssembly program of scripts/build_web_chassis.sh in Node, as a page would.  Each
// project below is put in the page's in-memory file system without its src/generated folder, and
// `chassis generate` makes the folder again.  It must be the checked-in one, byte for byte: the
// desktop's output, which the Chassis tests and CI's `chassis generate` steps compare with it.
//
// Usage: node scripts/check_web_chassis.mjs [the page's folder, default target/web-chassis]

import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, relative, resolve, sep } from "node:path";
import { compileFunction } from "node:vm";

const root = resolve(import.meta.dirname, "..");
const program = resolve(process.argv[2] ?? join(root, "target/web-chassis"), "chassis.js");
// The program's script, which takes its settings from the object `Module`.
const start = compileFunction(
  readFileSync(program, "utf8"),
  ["Module", "require", "__filename", "__dirname"],
  { filename: program },
);

/** Where the generated files are, in a project. */
const GENERATED = "src/generated";

/** Where the project is, in the page's file system. */
const PROJECT = "/home/web_user/project";

/** The manifest of a test project, which the Chassis tests write themselves. */
const MANIFEST = '[package]\nname = "demo"\nversion = "1.0.0"\nedition = "2024"\n';

/**
 * Lists the files under a folder.
 *
 * @param {string} folder The folder.
 * @returns {string[]} The paths relative to the folder, with `/`, sorted.
 */
function files(folder) {
  return readdirSync(folder, { recursive: true })
    .map((name) => join(folder, name))
    .filter((path) => statSync(path).isFile())
    .map((path) => relative(folder, path).split(sep).join("/"))
    .sort();
}

/**
 * Runs `chassis generate` on a copy of a project in the WebAssembly program.
 *
 * @param {string} project The project's folder.
 * @returns {Promise<Map<string, Buffer>>} The generated files: name and contents.
 */
function generate(project) {
  return new Promise((done, fail) => {
    const output = [];

    // The program reads this object when it is loaded, and runs `main` at once.
    const Module = {
      arguments: ["generate", PROJECT],
      print: (line) => output.push(line),
      printErr: (line) => output.push(line),
      onAbort: (reason) => fail(new Error(`${reason}\n${output.join("\n")}`)),
      preRun: [
        () => {
          const { FS } = Module;

          FS.mkdirTree(PROJECT);

          if (!existsSync(join(project, "Cargo.toml"))) {
            FS.writeFile(`${PROJECT}/Cargo.toml`, MANIFEST);
          }

          for (const name of files(project)) {
            if (!name.startsWith(`${GENERATED}/`)) {
              FS.mkdirTree(`${PROJECT}/${name}`.replace(/\/[^/]*$/, ""));
              FS.writeFile(`${PROJECT}/${name}`, readFileSync(join(project, name)));
            }
          }
        },
      ],
      postRun: [
        () => {
          const { FS } = Module;
          const folder = `${PROJECT}/${GENERATED}`;

          if (!FS.analyzePath(folder).exists) {
            fail(new Error(`nothing was generated\n${output.join("\n")}`));
            return;
          }

          const names = FS.readdir(folder).filter((name) => !name.startsWith("."));

          done(new Map(names.map((name) => [name, Buffer.from(FS.readFile(`${folder}/${name}`))])));
        },
      ],
    };

    start(Module, createRequire(program), program, dirname(program));
  });
}

const examples = join(root, "examples/chassis");
const projects = readdirSync(examples)
  .map((name) => join(examples, name))
  .concat(join(root, "examples/chassis-showcase"), join(root, "chassis/tests/acted"))
  .filter((project) => existsSync(join(project, GENERATED)));
let different = 0;

for (const project of projects) {
  const expected = join(project, GENERATED);
  const made = await generate(project);
  const names = [...new Set([...files(expected), ...made.keys()])].sort();
  const wrong = names.filter((name) => {
    const path = join(expected, name);

    return !made.has(name) || !existsSync(path) || !made.get(name).equals(readFileSync(path));
  });

  for (const name of wrong) {
    console.error(`${relative(root, join(expected, name))}: not the same as in the browser`);
  }

  different += wrong.length;
  console.log(`${relative(root, project)}: ${names.length - wrong.length} of ${names.length} files are the same`);
}

if (projects.length === 0 || different > 0) {
  console.error("the browser's generated code is not the desktop's");
  process.exitCode = 1;
}
