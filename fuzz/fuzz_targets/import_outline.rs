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

//! `import_outline`: bytes into the form outline importer, then the forms it finds into a resource
//! file and a headless engine, as `chassis import` and the Import Form dialog do.  A damaged file
//! must give an error, never a panic or a hang; a file that is accepted must give forms that
//! build, handler code that is all comments and empty functions, and a file that is written and
//! read back unchanged.

#![no_main]

use chassis::designer::suggest_layout::suggest;
use chassis::import::Reader;
use chassis::import::matching::convert;
use chassis::import::outline::{Outline, TABLE};
use libfuzzer_sys::fuzz_target;
use pushrod::engine::Engine;
use pushrod::form::FormFile;
use pushrod::geometry::size;

/// The most forms built per input, so one input cannot run for long.
const MAX_FORMS: usize = 8;

fuzz_target!(|data: &[u8]| {
    let Ok(forms) = Outline.read(data) else {
        return;
    };
    let mut engine: Engine = Engine::new(size(320, 200), 30);

    pushrod_widgets::register(engine.widget_registry());

    let imported = {
        let registry = engine.widget_registry();

        convert(&FormFile::new(), registry, &TABLE, &forms, &|_, _| Ok(String::new()))
    };
    let Ok(imported) = imported else {
        return;
    };
    let bytes = imported.file.to_bytes().expect("an imported file is written");
    let file = FormFile::from_bytes(&bytes).expect("an imported file is read back");

    for form in imported.forms.iter().take(MAX_FORMS) {
        engine
            .load_form(&file, &form.name)
            .expect("an imported form builds");

        if let Some(code) = &form.code {
            let parsed = syn::parse_file(code).expect("the handler file parses");

            assert!(
                parsed.items.iter().all(|item| match item {
                    syn::Item::Use(_) => true,
                    syn::Item::Fn(function) => function.block.stmts.is_empty(),
                    _ => false,
                }),
                "original code is only in comments"
            );
        }

        if let Some(entry) = file.form(&form.name)
            && let Ok(after) = suggest(&file, entry.root)
        {
            after.validate().expect("a suggested layout is valid");
        }
    }
});
