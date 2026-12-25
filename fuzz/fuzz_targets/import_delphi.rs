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

//! `import_delphi`: bytes into the Delphi and Lazarus importer, then the form it finds into a
//! resource file and a headless engine, as `chassis import` and the Import Form dialog do.  What
//! follows the first `UNIT` is the `.pas` file beside the form.  A damaged file must give an error,
//! never a panic or a hang; a form that is accepted must build, and its handler code must be only
//! comments, empty functions, and calls of the file's own functions.

#![no_main]

use std::collections::HashSet;

use chassis::import::Reader;
use chassis::import::delphi::{Delphi, TABLE};
use chassis::import::matching::convert;
use libfuzzer_sys::fuzz_target;
use pushrod::engine::Engine;
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod_fuzz::UNIT;

/// Returns whether a statement is a call of one of the file's functions, alone or for only one
/// half of a focus change.
fn is_call(statement: &syn::Stmt, functions: &HashSet<String>) -> bool {
    match statement {
        syn::Stmt::Expr(syn::Expr::Call(call), _) => match &*call.func {
            syn::Expr::Path(path) => path
                .path
                .get_ident()
                .is_some_and(|name| functions.contains(&name.to_string())),
            _ => false,
        },
        syn::Stmt::Expr(syn::Expr::If(branch), _) => {
            branch.else_branch.is_none()
                && branch
                    .then_branch
                    .stmts
                    .iter()
                    .all(|s| is_call(s, functions))
        }
        _ => false,
    }
}

fuzz_target!(|data: &[u8]| {
    let split = data
        .windows(UNIT.len())
        .position(|part| part == UNIT)
        .unwrap_or(data.len());
    let (form, unit) = data.split_at(split);
    let unit = unit.get(UNIT.len()..).unwrap_or_default();
    let Ok(forms) = Delphi.read_with(form, &|_| Ok(unit.to_vec())) else {
        return;
    };
    let mut engine: Engine = Engine::new(size(320, 200), 30);

    pushrod_widgets::register(engine.widget_registry());

    let imported = {
        let registry = engine.widget_registry();

        convert(&FormFile::new(), registry, &TABLE, &forms, &|_, _| {
            Ok(String::new())
        })
    };
    let Ok(imported) = imported else {
        return;
    };
    let bytes = imported
        .file
        .to_bytes()
        .expect("an imported file is written");
    let file = FormFile::from_bytes(&bytes).expect("an imported file is read back");

    for form in &imported.forms {
        engine
            .load_form(&file, &form.name)
            .expect("an imported form builds");

        let Some(code) = &form.code else {
            continue;
        };
        let parsed = syn::parse_file(code).expect("the handler file parses");
        let functions: HashSet<String> = parsed
            .items
            .iter()
            .filter_map(|item| match item {
                syn::Item::Fn(function) => Some(function.sig.ident.to_string()),
                _ => None,
            })
            .collect();

        assert!(
            parsed.items.iter().all(|item| match item {
                syn::Item::Use(_) => true,
                syn::Item::Fn(function) =>
                    function.block.stmts.iter().all(|s| is_call(s, &functions)),
                _ => false,
            }),
            "original code is only in comments"
        );
    }
});
