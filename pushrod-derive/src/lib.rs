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

//! # Pushrod derive macros
//!
//! `#[derive(Form)]` makes an edit form from a struct with named fields: one labelled field per
//! member, chosen from the member's type, laid out in a Form layout, checked with form
//! validation, and bound both ways to a `&mut` value with `Type::form(&mut value)`.
//! `#[derive(FormChoice)]` lets an enum whose variants have no fields be a member: it is edited
//! with a choice button.
//!
//! The generated code uses the run time in `pushrod_widgets::struct_form`, so a crate that
//! derives `Form` depends on `pushrod-widgets` too.
//!
//! ```
//! use pushrod::cache::WidgetCache;
//! use pushrod_derive::{Form, FormChoice};
//! use pushrod_widgets::panel::Panel;
//!
//! #[derive(FormChoice, Debug, PartialEq)]
//! enum Plan {
//!     Free,
//!     Team,
//! }
//!
//! #[derive(Form)]
//! struct Member {
//!     #[form(help = "As it appears on invoices")]
//!     name: String,
//!     #[form(min = 18, max = 120)]
//!     age: u8,
//!     plan: Plan,
//!     newsletter: bool,
//!     nickname: Option<String>,
//!     #[form(skip)]
//!     id: u64,
//! }
//!
//! let mut member = Member {
//!     name: "Sample Person".into(),
//!     age: 30,
//!     plan: Plan::Free,
//!     newsletter: false,
//!     nickname: None,
//!     id: 7,
//! };
//! let mut cache = WidgetCache::new();
//! let parent = cache.add(Box::new(Panel::new().size(400, 300)));
//! let mut form = Member::form(&mut member);
//! let widgets = form.build(&mut cache, parent);
//!
//! assert_eq!(widgets.fields.len(), 5);
//! assert_eq!(form.fields()[1].options.label, "Age");
//! ```
//!
//! # Member types
//!
//! | Type | Field |
//! |---|---|
//! | `String` | Text field; a text area with `multiline`; masked with `password` |
//! | Integers (`i8` to `i128`, `u8` to `u128`, `isize`, `usize`) | Whole number field, limited to the type's range or `min` and `max` |
//! | `f32`, `f64` | Decimal number field, limited to `min` and `max`, with `decimals` (2 by default) |
//! | `bool` | Check box |
//! | An enum with `#[derive(FormChoice)]` | Choice button, one option per variant |
//! | `Option<T>` | The field for `T`, with an empty state |
//!
//! Any other type fails to compile, with an error that names the member and its type.
//!
//! # Attributes
//!
//! On a member: `#[form(label = "...", help = "...", skip, read_only, multiline, password,
//! min = N, max = N, decimals = N)]`.  On a variant: `#[form(label = "...")]`.
//!
//! An unsupported type:
//!
//! ```compile_fail
//! use pushrod_derive::Form;
//!
//! #[derive(Form)]
//! struct Order {
//!     items: Vec<String>,
//! }
//! ```
//!
//! An enum without `FormChoice`:
//!
//! ```compile_fail
//! use pushrod_derive::Form;
//!
//! enum Size { Small, Large }
//!
//! #[derive(Form)]
//! struct Order {
//!     size: Size,
//! }
//! ```
//!
//! A tuple struct:
//!
//! ```compile_fail
//! use pushrod_derive::Form;
//!
//! #[derive(Form)]
//! struct Point(i32, i32);
//! ```
//!
//! A variant with fields:
//!
//! ```compile_fail
//! use pushrod_derive::FormChoice;
//!
//! #[derive(FormChoice)]
//! enum Shape { Circle(f64), Square }
//! ```

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod attributes;

use attributes::{FieldAttributes, VariantAttributes};
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Fields, GenericArgument, PathArguments, Type, parse_macro_input};

/// Derives an edit form for a struct with named fields: implements
/// `pushrod_widgets::struct_form::Form` and adds `Type::form(&mut value)`, which returns a
/// `StructForm` bound to the value.
///
/// # Arguments
///
/// * `input` - The struct, with its `#[form(...)]` attributes.
///
/// # Returns
///
/// The implementation, or compile errors that name each member whose type or attribute is not
/// supported.
#[proc_macro_derive(Form, attributes(form))]
pub fn derive_form(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    expand_form(&input)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

/// Derives `pushrod_widgets::struct_form::FormChoice` and `FormField` for an enum whose variants
/// have no fields, so it can be a member of a `#[derive(Form)]` struct.
///
/// # Arguments
///
/// * `input` - The enum, with its `#[form(label = "...")]` variant attributes.
///
/// # Returns
///
/// The implementation, or a compile error that names each variant with fields.
#[proc_macro_derive(FormChoice, attributes(form))]
pub fn derive_form_choice(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    expand_form_choice(&input)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

/// Generates the `Form` implementation and the `form` constructor.
///
/// # Arguments
///
/// * `input` - The parsed struct.
///
/// # Returns
///
/// The generated code, or the errors found.
fn expand_form(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let name = &input.ident;
    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new(
            name.span(),
            format!("#[derive(Form)] needs a struct with named fields; `{name}` is not a struct"),
        ));
    };
    let Fields::Named(named) = &data.fields else {
        return Err(syn::Error::new(
            name.span(),
            format!("#[derive(Form)] needs a struct with named fields; `{name}` has none"),
        ));
    };
    let runtime = quote!(::pushrod_widgets::struct_form);
    let mut errors: Option<syn::Error> = None;
    let mut specs = Vec::new();
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    let mut index = 0usize;

    for field in &named.named {
        let Some(ident) = &field.ident else {
            continue;
        };
        let attributes = match FieldAttributes::parse(&field.attrs) {
            Ok(attributes) => attributes,
            Err(error) => {
                combine(&mut errors, error);
                continue;
            }
        };

        if attributes.skip {
            continue;
        }

        let ty = &field.ty;

        if let Some(error) = unsupported(ident, ty) {
            combine(&mut errors, error);
            continue;
        }

        let member = ident.to_string();
        let member = member.strip_prefix("r#").unwrap_or(&member).to_string();
        let options = attributes.options(&member, &runtime);
        // Spanned at the member's type, so an unsupported type is reported there.
        let field_type = quote_spanned!(ty.span()=> <#ty as #runtime::FormField>);

        specs.push(quote! {
            {
                let options = #options;

                #runtime::FieldSpec {
                    name: #member,
                    kind: #field_type::kind(&options),
                    optional: #field_type::OPTIONAL,
                    options,
                }
            }
        });
        reads.push(quote! {
            #index => ::core::option::Option::Some(#field_type::to_field(&self.#ident)),
        });
        writes.push(quote! {
            #index => match #field_type::from_field(value, kind) {
                ::core::option::Option::Some(member) => {
                    self.#ident = member;
                    true
                }
                ::core::option::Option::None => false,
            },
        });
        index += 1;
    }

    if let Some(errors) = errors {
        return Err(errors);
    }

    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();

    Ok(quote! {
        impl #impl_generics #runtime::Form for #name #type_generics #where_clause {
            /// Returns one field per member not marked `skip`, in declaration order.
            ///
            /// # Returns
            ///
            /// The fields.
            fn form_fields() -> ::std::vec::Vec<#runtime::FieldSpec> {
                ::std::vec![#(#specs),*]
            }

            /// Returns what the field of a member shows.
            ///
            /// # Arguments
            ///
            /// * `index` - The field's position.
            ///
            /// # Returns
            ///
            /// The value, or `None` when there is no field at `index`.
            fn form_value(&self, index: usize) -> ::core::option::Option<#runtime::FieldValue> {
                match index {
                    #(#reads)*
                    _ => ::core::option::Option::None,
                }
            }

            /// Writes what a field shows to its member, when it is valid.
            ///
            /// # Arguments
            ///
            /// * `index` - The field's position.
            /// * `value` - What the field shows.
            /// * `kind` - The field.
            ///
            /// # Returns
            ///
            /// `true` when the member was written.
            fn set_form_value(
                &mut self,
                index: usize,
                value: &#runtime::FieldValue,
                kind: &#runtime::FieldKind,
            ) -> bool {
                let _ = (value, kind);

                match index {
                    #(#writes)*
                    _ => false,
                }
            }
        }

        impl #impl_generics #name #type_generics #where_clause {
            /// Returns an edit form bound to a value: build its widgets with
            /// `StructForm::build`, and its edits are written back to the value.
            ///
            /// # Arguments
            ///
            /// * `value` - The value the form shows and edits.
            ///
            /// # Returns
            ///
            /// The form.
            pub fn form(value: &mut Self) -> #runtime::StructForm<'_, Self> {
                #runtime::StructForm::new(value)
            }
        }
    })
}

/// Generates `FormChoice` and `FormField` for an enum.
///
/// # Arguments
///
/// * `input` - The parsed enum.
///
/// # Returns
///
/// The generated code, or the errors found.
fn expand_form_choice(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let name = &input.ident;
    let Data::Enum(data) = &input.data else {
        return Err(syn::Error::new(
            name.span(),
            format!("#[derive(FormChoice)] needs an enum; `{name}` is not one"),
        ));
    };

    if data.variants.is_empty() {
        return Err(syn::Error::new(
            name.span(),
            format!("#[derive(FormChoice)] needs at least one variant; `{name}` has none"),
        ));
    }

    let runtime = quote!(::pushrod_widgets::struct_form);
    let mut errors: Option<syn::Error> = None;
    let mut labels = Vec::new();
    let mut to_index = Vec::new();
    let mut from_index = Vec::new();

    for (index, variant) in data.variants.iter().enumerate() {
        let ident = &variant.ident;

        if !matches!(variant.fields, Fields::Unit) {
            combine(
                &mut errors,
                syn::Error::new(
                    variant.span(),
                    format!(
                        "#[derive(FormChoice)] needs variants without fields; `{name}::{ident}` has fields"
                    ),
                ),
            );
            continue;
        }

        match VariantAttributes::parse(&variant.attrs) {
            Ok(attributes) => labels.push(attributes.label(&ident.to_string())),
            Err(error) => combine(&mut errors, error),
        }

        to_index.push(quote!(Self::#ident => #index,));
        from_index.push(quote!(#index => ::core::option::Option::Some(Self::#ident),));
    }

    if let Some(errors) = errors {
        return Err(errors);
    }

    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();

    Ok(quote! {
        impl #impl_generics #runtime::FormChoice for #name #type_generics #where_clause {
            /// Returns the label of every variant, in declaration order.
            ///
            /// # Returns
            ///
            /// The labels.
            fn choices() -> ::std::vec::Vec<::std::string::String> {
                ::std::vec![#(#labels),*]
            }

            /// Returns the position of this variant.
            ///
            /// # Returns
            ///
            /// The index, from `0`.
            fn choice_index(&self) -> usize {
                match self {
                    #(#to_index)*
                }
            }

            /// Returns the variant at a position.
            ///
            /// # Arguments
            ///
            /// * `index` - The index, from `0`.
            ///
            /// # Returns
            ///
            /// The variant, or `None`.
            fn from_choice_index(index: usize) -> ::core::option::Option<Self> {
                match index {
                    #(#from_index)*
                    _ => ::core::option::Option::None,
                }
            }
        }

        impl #impl_generics #runtime::FormField for #name #type_generics #where_clause {
            /// Returns a choice button with one option per variant.
            ///
            /// # Arguments
            ///
            /// * `options` - The member's options (unused).
            ///
            /// # Returns
            ///
            /// The field.
            fn kind(options: &#runtime::FieldOptions) -> #runtime::FieldKind {
                let _ = options;

                #runtime::FieldKind::Choice(<Self as #runtime::FormChoice>::choices())
            }

            /// Selects this variant's option.
            ///
            /// # Returns
            ///
            /// The field's value.
            fn to_field(&self) -> #runtime::FieldValue {
                #runtime::FieldValue::Choice(::core::option::Option::Some(
                    <Self as #runtime::FormChoice>::choice_index(self),
                ))
            }

            /// Reads the variant of the chosen option.
            ///
            /// # Arguments
            ///
            /// * `value` - What the field shows.
            /// * `kind` - The field (unused).
            ///
            /// # Returns
            ///
            /// The variant, or `None` for the empty option.
            fn from_field(
                value: &#runtime::FieldValue,
                kind: &#runtime::FieldKind,
            ) -> ::core::option::Option<Self> {
                let _ = kind;

                match value {
                    #runtime::FieldValue::Choice(::core::option::Option::Some(index)) => {
                        <Self as #runtime::FormChoice>::from_choice_index(*index)
                    }
                    _ => ::core::option::Option::None,
                }
            }

            /// Returns the empty option of an `Option` member.
            ///
            /// # Returns
            ///
            /// No chosen option.
            fn empty() -> #runtime::FieldValue {
                #runtime::FieldValue::Choice(::core::option::Option::None)
            }
        }
    })
}

/// Returns an error for a member whose type can never have a form field (a collection, a
/// tuple, an array, a reference, a pointer, a function), naming the member and the type.  Other
/// types are checked by the compiler through `FormField`, at the member's type.
///
/// # Arguments
///
/// * `member` - The member's name.
/// * `ty` - The member's type.
///
/// # Returns
///
/// The error, or `None` when the type may be supported.
fn unsupported(member: &syn::Ident, ty: &Type) -> Option<syn::Error> {
    let reason = match ty {
        Type::Path(path) => {
            let last = path.path.segments.last()?;
            let collections = [
                "Vec",
                "VecDeque",
                "HashMap",
                "HashSet",
                "BTreeMap",
                "BTreeSet",
                "LinkedList",
                "BinaryHeap",
                "Box",
                "Rc",
                "Arc",
                "Cell",
                "RefCell",
            ];

            if collections.contains(&last.ident.to_string().as_str()) {
                Some("it holds other values")
            } else if last.ident == "Option" {
                return option_inner(&last.arguments).and_then(|inner| unsupported(member, inner));
            } else {
                None
            }
        }
        Type::Tuple(_) => Some("a tuple has no single field"),
        Type::Array(_) | Type::Slice(_) => Some("it holds several values"),
        Type::Reference(_) | Type::Ptr(_) => Some("a form edits owned values"),
        Type::BareFn(_) | Type::TraitObject(_) | Type::ImplTrait(_) => {
            Some("it is not a value a field can show")
        }
        _ => None,
    }?;
    let ty_text = quote!(#ty)
        .to_string()
        .replace(" < ", "<")
        .replace(" >", ">")
        .replace("< ", "<");

    Some(syn::Error::new_spanned(
        ty,
        format!(
            "#[derive(Form)] cannot make a field for member `{member}` of type `{ty_text}`: {reason}. \
             Use String, an integer, a float, bool, an enum with #[derive(FormChoice)], or Option of \
             these, or mark the member #[form(skip)]"
        ),
    ))
}

/// Returns the `T` of `Option<T>`.
///
/// # Arguments
///
/// * `arguments` - The generic arguments of the `Option` path segment.
///
/// # Returns
///
/// The inner type, or `None` when there is not exactly one type argument.
fn option_inner(arguments: &PathArguments) -> Option<&Type> {
    let PathArguments::AngleBracketed(arguments) = arguments else {
        return None;
    };

    match arguments.args.first() {
        Some(GenericArgument::Type(inner)) if arguments.args.len() == 1 => Some(inner),
        _ => None,
    }
}

/// Adds an error to the ones found so far, so every problem is reported at once.
///
/// # Arguments
///
/// * `errors` - The errors so far.
/// * `error` - The new error.
fn combine(errors: &mut Option<syn::Error>, error: syn::Error) {
    match errors {
        Some(errors) => errors.combine(error),
        None => *errors = Some(error),
    }
}
