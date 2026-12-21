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

//! Parses the `#[form(...)]` attributes of members and variants.

use proc_macro2::TokenStream;
use quote::quote;
use syn::meta::ParseNestedMeta;
use syn::{Attribute, Expr, ExprLit, ExprUnary, Lit, LitInt, LitStr, UnOp};

/// What a member's `#[form(...)]` attributes say.
#[derive(Default)]
pub(crate) struct FieldAttributes {
    /// `label = "..."`.
    label: Option<String>,
    /// `help = "..."`.
    help: Option<String>,
    /// `skip`: the member has no field.
    pub(crate) skip: bool,
    /// `read_only`.
    read_only: bool,
    /// `multiline`.
    multiline: bool,
    /// `password`.
    password: bool,
    /// `min = N`.
    min: Option<f64>,
    /// `max = N`.
    max: Option<f64>,
    /// `decimals = N`.
    decimals: Option<usize>,
}

impl FieldAttributes {
    /// Reads every `#[form(...)]` attribute of a member.
    ///
    /// # Arguments
    ///
    /// * `attrs` - The member's attributes; others than `form` are ignored.
    ///
    /// # Returns
    ///
    /// The attributes, or an error at the first unknown or malformed one.
    pub(crate) fn parse(attrs: &[Attribute]) -> syn::Result<Self> {
        let mut parsed = Self::default();

        for attr in attrs.iter().filter(|attr| attr.path().is_ident("form")) {
            attr.parse_nested_meta(|meta| {
                let key = meta
                    .path
                    .get_ident()
                    .map(ToString::to_string)
                    .unwrap_or_default();

                match key.as_str() {
                    "label" => parsed.label = Some(string(&meta)?),
                    "help" => parsed.help = Some(string(&meta)?),
                    "skip" => parsed.skip = true,
                    "read_only" => parsed.read_only = true,
                    "multiline" => parsed.multiline = true,
                    "password" => parsed.password = true,
                    "min" => parsed.min = Some(number(&meta)?),
                    "max" => parsed.max = Some(number(&meta)?),
                    "decimals" => {
                        parsed.decimals = Some(meta.value()?.parse::<LitInt>()?.base10_parse()?)
                    }
                    _ => {
                        return Err(meta.error(format!(
                            "unknown form attribute `{key}`; expected label, help, skip, \
                             read_only, multiline, password, min, max, or decimals"
                        )));
                    }
                }

                Ok(())
            })?;
        }

        if let (Some(min), Some(max)) = (parsed.min, parsed.max)
            && min > max
        {
            return Err(syn::Error::new_spanned(
                &attrs[0],
                format!("form attribute `min = {min}` is greater than `max = {max}`"),
            ));
        }

        Ok(parsed)
    }

    /// Returns the code that builds the member's `FieldOptions`.
    ///
    /// # Arguments
    ///
    /// * `member` - The member's name, labelled from it when there is no `label`.
    /// * `runtime` - The path of `pushrod_widgets::struct_form`.
    ///
    /// # Returns
    ///
    /// An expression of type `FieldOptions`.
    pub(crate) fn options(&self, member: &str, runtime: &TokenStream) -> TokenStream {
        let label = match &self.label {
            Some(label) => quote!(::std::string::String::from(#label)),
            None => quote!(#runtime::label_from_name(#member)),
        };
        let help = optional(
            self.help
                .as_ref()
                .map(|help| quote!(::std::string::String::from(#help))),
        );
        let min = optional(self.min.map(|min| quote!(#min)));
        let max = optional(self.max.map(|max| quote!(#max)));
        let decimals = optional(self.decimals.map(|decimals| quote!(#decimals)));
        let (read_only, multiline, password) = (self.read_only, self.multiline, self.password);

        quote! {
            {
                let mut options = #runtime::FieldOptions::new(#label);

                options.help = #help;
                options.read_only = #read_only;
                options.multiline = #multiline;
                options.password = #password;
                options.min = #min;
                options.max = #max;
                options.decimals = #decimals;
                options
            }
        }
    }
}

/// What a variant's `#[form(...)]` attributes say.
#[derive(Default)]
pub(crate) struct VariantAttributes {
    /// `label = "..."`.
    label: Option<String>,
}

impl VariantAttributes {
    /// Reads every `#[form(...)]` attribute of a variant.
    ///
    /// # Arguments
    ///
    /// * `attrs` - The variant's attributes; others than `form` are ignored.
    ///
    /// # Returns
    ///
    /// The attributes, or an error at the first unknown or malformed one.
    pub(crate) fn parse(attrs: &[Attribute]) -> syn::Result<Self> {
        let mut parsed = Self::default();

        for attr in attrs.iter().filter(|attr| attr.path().is_ident("form")) {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("label") {
                    parsed.label = Some(string(&meta)?);
                    Ok(())
                } else {
                    Err(meta.error("unknown form attribute on a variant; expected label"))
                }
            })?;
        }

        Ok(parsed)
    }

    /// Returns the code of the variant's label.
    ///
    /// # Arguments
    ///
    /// * `variant` - The variant's name, labelled from it when there is no `label`.
    ///
    /// # Returns
    ///
    /// An expression of type `String`.
    pub(crate) fn label(&self, variant: &str) -> TokenStream {
        match &self.label {
            Some(label) => quote!(::std::string::String::from(#label)),
            None => quote!(::pushrod_widgets::struct_form::label_from_name(#variant)),
        }
    }
}

/// Reads `key = "text"`.
///
/// # Arguments
///
/// * `meta` - The attribute entry.
///
/// # Returns
///
/// The text, or an error when the value is no string.
fn string(meta: &ParseNestedMeta) -> syn::Result<String> {
    Ok(meta.value()?.parse::<LitStr>()?.value())
}

/// Reads `key = N`, where `N` is an integer or float literal, maybe negative.
///
/// # Arguments
///
/// * `meta` - The attribute entry.
///
/// # Returns
///
/// The number, or an error when the value is no number.
fn number(meta: &ParseNestedMeta) -> syn::Result<f64> {
    let expr: Expr = meta.value()?.parse()?;
    let (negative, literal) = match &expr {
        Expr::Unary(ExprUnary {
            op: UnOp::Neg(_),
            expr,
            ..
        }) => (true, expr.as_ref()),
        other => (false, other),
    };
    let value = match literal {
        Expr::Lit(ExprLit {
            lit: Lit::Int(int), ..
        }) => int.base10_parse::<f64>()?,
        Expr::Lit(ExprLit {
            lit: Lit::Float(float),
            ..
        }) => float.base10_parse::<f64>()?,
        _ => {
            return Err(syn::Error::new_spanned(
                &expr,
                "expected a number, such as 0 or 2.5",
            ));
        }
    };

    Ok(if negative { -value } else { value })
}

/// Turns an optional expression into `Some(expr)` or `None` code.
///
/// # Arguments
///
/// * `value` - The expression, if any.
///
/// # Returns
///
/// The code of an `Option`.
fn optional(value: Option<TokenStream>) -> TokenStream {
    match value {
        Some(value) => quote!(::core::option::Option::Some(#value)),
        None => quote!(::core::option::Option::None),
    }
}
