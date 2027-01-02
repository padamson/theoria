//! Proc-macros for theoria.
//!
//! `#[story]` turns a function whose typed parameters are the editable "args"
//! into a `theoria::Story` carrying those args (as live controls), the captured
//! body source, and the doc-comment description, both of which the gallery's
//! panel shows.
//! It is theoria's stand-in for Storybook's CSF + react-docgen, which Rust can't
//! provide via runtime reflection.
//!
//! ```ignore
//! #[story(name = "Canvas/Yard", yard_w = 70.0, yard_d = 30.0)]
//! /// The yard canvas, drawn to scale.
//! fn yard(yard_w: f64, yard_d: f64) -> impl IntoView {
//!     view! { <Yard yard_w=yard_w yard_d=yard_d px_ft=12.0 pad=40.0 /> }
//! }
//! ```
//!
//! A parameter's type picks its control through `theoria::StoryArg`; the
//! macro emits the same code for every type. `#[derive(StoryArg)]` makes a
//! struct one such type, with a control per field.

use proc_macro::TokenStream;
use proc_macro2::{Delimiter, Span, TokenStream as TokenStream2, TokenTree};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use std::collections::{HashMap, HashSet};
use syn::{
    Attribute, Data, DeriveInput, Expr, FnArg, Ident, ItemFn, Lit, Meta, Pat, Token, Type,
    ext::IdentExt, parse::Parser, punctuated::Punctuated, spanned::Spanned,
};

/// Turns a function into a story, with a live control for each typed
/// parameter.
///
/// ```rust,ignore
/// use leptos::prelude::*;
/// use theoria::{Bounded, story};
///
/// /// A button, drawn as the app draws it.
/// #[story(name = "Buttons/Primary", label = "Save", radius = Bounded::new(0.25).min(0.0).max(1.0))]
/// fn primary(label: String, radius: Signal<Bounded>) -> impl IntoView {
///     view! { <button style:border-radius=move || format!("{}rem", radius.get().value())>{label}</button> }
/// }
/// ```
///
/// generates `pub fn primary() -> theoria::Story`, which a crate's
/// aggregator collects into its `theoria::Stories`. The constructor is `pub`
/// whatever the function's own visibility, so an aggregator in another
/// module can reach it; the function's attributes other than its doc
/// comment are not carried over.
///
/// - A parameter's type picks its control: `bool`, `f64`, `String`,
///   `theoria::Bounded`, `theoria::Color`, `theoria::Choice<V>`, a struct
///   that derives `theoria::StoryArg` (or an `Option` of one), or a
///   `Signal<T>` over any of them. Any other type is a compile error at the
///   parameter. A plain parameter is read inside the view, so an edit to it
///   runs the whole body again; a `Signal<T>` parameter is the arg's signal,
///   and an edit redraws only what reads it.
/// - `name = "..."` names the story, with each `/` a level of the sidebar;
///   without it the story takes the function's name.
/// - Every other `key = value` is the default of the parameter it names,
///   written as the arg's value (`width = 12.0` for an `f64`), or as a
///   `&'static str` for a `String` or a `Color`. A parameter missing from
///   the attribute starts at `Default::default()`, except a `Choice`, which
///   needs its list. A key that names no parameter is a compile error, and
///   so is a parameter called `name`.
/// - The doc comment is the story's Markdown description, which the
///   gallery's panel shows with the body's source.
#[proc_macro_attribute]
pub fn story(attr: TokenStream, item: TokenStream) -> TokenStream {
    // Thin adapter to the testable `proc_macro2` core; all logic lives in
    // `story_impl`.
    story_impl(attr.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// A struct that derives `StoryArg` is a `#[story]` arg with a control per
/// field; theoria's `StoryArg` trait documents it.
#[proc_macro_derive(StoryArg, attributes(story_arg))]
pub fn derive_story_arg(item: TokenStream) -> TokenStream {
    syn::parse2(item.into())
        .and_then(|input| story_arg_impl(&input))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Per-parameter configuration from `#[story(arg = ..., arg(...))]`.
#[derive(Default)]
struct StoryArgConfig {
    default: Option<Expr>,
    seed: Option<Expr>,
    fields: Option<(String, String)>,
}

/// Parse `fields = ("first", "second")` inside `#[story(arg(...))]`.
fn pair_fields(expr: &Expr) -> syn::Result<(String, String)> {
    let Expr::Tuple(tuple) = expr else {
        return Err(syn::Error::new_spanned(
            expr,
            "`fields` takes two names, written `fields = (\"first\", \"second\")`",
        ));
    };
    if tuple.elems.len() != 2 {
        return Err(syn::Error::new_spanned(
            tuple,
            "`fields` takes two names, written `fields = (\"first\", \"second\")`",
        ));
    }
    let mut parsed = Vec::with_capacity(2);
    for elem in &tuple.elems {
        let Expr::Lit(syn::ExprLit {
            lit: Lit::Str(lit), ..
        }) = elem
        else {
            return Err(syn::Error::new_spanned(
                elem,
                "each name in `fields` must be a string literal",
            ));
        };
        let value = lit.value();
        if value.trim().is_empty() {
            return Err(syn::Error::new_spanned(
                lit,
                "a field name in `fields` cannot be blank",
            ));
        }
        parsed.push(value);
    }
    let second = parsed.pop().expect("two elements");
    let first = parsed.pop().expect("two elements");
    Ok((first, second))
}

/// Parse `arg(default = ..., fields = ("first", "second"))` in `#[story(...)]`.
fn parse_story_arg_list(list: &syn::MetaList) -> syn::Result<StoryArgConfig> {
    let mut config = StoryArgConfig::default();
    list.parse_nested_meta(|meta| {
        let opt = key(&meta.path);
        match opt.as_str() {
            "default" => {
                let expr: Expr = meta.value()?.parse()?;
                if config.default.replace(expr).is_some() {
                    return Err(meta.error("`default` is given twice"));
                }
            }
            "seed" => {
                let expr: Expr = meta.value()?.parse()?;
                if config.seed.replace(expr).is_some() {
                    return Err(meta.error("`seed` is given twice"));
                }
            }
            "fields" => {
                let expr: Expr = meta.value()?.parse()?;
                let names = pair_fields(&expr)?;
                if config.fields.replace(names).is_some() {
                    return Err(meta.error("`fields` is given twice"));
                }
            }
            _ => {
                return Err(meta.error(format!(
                    "`{}` is not a story arg option; expected `default`, `seed`, or `fields`",
                    meta.path.to_token_stream(),
                )));
            }
        }
        Ok(())
    })?;
    if config.default.is_none() && config.seed.is_none() && config.fields.is_none() {
        return Err(syn::Error::new_spanned(
            list,
            "an arg option list needs at least one entry (`default`, `seed`, or `fields`)",
        ));
    }
    Ok(config)
}

/// Parse `#[story(...)]` entries into the optional story name and per-arg
/// configuration.
fn parse_story_entries(
    attr: TokenStream2,
    params: &HashSet<String>,
) -> syn::Result<(Option<Expr>, HashMap<String, StoryArgConfig>)> {
    let overrides = Punctuated::<Meta, Token![,]>::parse_terminated.parse2(attr)?;
    let mut name_override: Option<Expr> = None;
    let mut configs: HashMap<String, StoryArgConfig> = HashMap::new();
    for meta in overrides {
        if let Meta::Path(path) = meta {
            return Err(syn::Error::new_spanned(
                path,
                "a #[story] entry is written `key = value` or `key(default = ..., fields = ...)`",
            ));
        }
        let path = meta.path();
        let key = path
            .get_ident()
            .map_or_else(|| path.to_token_stream().to_string(), arg_name);
        if key == "name" {
            match meta {
                Meta::NameValue(nv) => name_override = Some(nv.value),
                Meta::List(list) => {
                    return Err(syn::Error::new_spanned(
                        list,
                        "story `name` is written `name = \"...\"`",
                    ));
                }
                Meta::Path(_) => unreachable!("handled above"),
            }
            continue;
        }
        if !params.contains(&key) {
            return Err(syn::Error::new_spanned(
                path,
                format!("`{key}` is not a parameter of this story"),
            ));
        }
        if configs.contains_key(&key) {
            return Err(syn::Error::new_spanned(
                path,
                format!("`{key}` is given twice"),
            ));
        }
        let config = match meta {
            Meta::NameValue(nv) => StoryArgConfig {
                default: Some(nv.value),
                seed: None,
                fields: None,
            },
            Meta::List(list) => parse_story_arg_list(&list)?,
            Meta::Path(_) => unreachable!("handled above"),
        };
        configs.insert(key, config);
    }
    Ok((name_override, configs))
}

fn story_impl(attr: TokenStream2, item: TokenStream2) -> syn::Result<TokenStream2> {
    let func: ItemFn = syn::parse2(item)?;
    let params: HashSet<String> = func.sig.inputs.iter().filter_map(param_name).collect();
    let (name_override, configs) = parse_story_entries(attr, &params)?;

    let fname = func.sig.ident.clone();
    let story_name: Expr = name_override.unwrap_or_else(|| {
        let s = fname.to_string();
        syn::parse_quote!(#s)
    });
    let description = doc_description(&func.attrs);

    let args = func
        .sig
        .inputs
        .iter()
        .map(|input| story_arg(input, &configs))
        .collect::<syn::Result<Vec<_>>>()?;
    let sig_lets = args.iter().map(|a| &a.sig_let);
    let get_lets = args.iter().map(|a| &a.get_let);
    let arg_entries = args.iter().map(|a| &a.entry);

    let body = &func.block;
    let source = body_source(&func);

    Ok(quote! {
        pub fn #fname() -> theoria::Story {
            #[allow(unused_imports)]
            use leptos::prelude::*;
            theoria::__private::log_panics();
            #(#sig_lets)*
            let __view = move || {
                #(#get_lets)*
                leptos::prelude::IntoAny::into_any(#body)
            };
            theoria::Story::__from_macro(
                #story_name,
                __view,
                ::std::vec![#(#arg_entries),*],
                #source,
                #description,
            )
        }
    })
}

fn param_name(input: &FnArg) -> Option<String> {
    let FnArg::Typed(pt) = input else {
        return None;
    };
    let Pat::Ident(pi) = &*pt.pat else {
        return None;
    };
    Some(arg_name(&pi.ident))
}

fn arg_name(ident: &Ident) -> String {
    ident.unraw().to_string()
}

/// What one story parameter adds to the generated constructor.
struct ArgTokens {
    /// Outside the view closure: the arg and the signal it feeds.
    sig_let: TokenStream2,
    /// Inside it: the parameter.
    get_let: TokenStream2,
    /// The `theoria::Arg` for the controls panel.
    entry: TokenStream2,
}

fn story_arg(input: &FnArg, configs: &HashMap<String, StoryArgConfig>) -> syn::Result<ArgTokens> {
    let FnArg::Typed(pt) = input else {
        return Err(syn::Error::new_spanned(
            input,
            "#[story] functions take no self",
        ));
    };
    let Pat::Ident(pi) = &*pt.pat else {
        return Err(syn::Error::new_spanned(
            &pt.pat,
            "#[story] args must be plain identifiers",
        ));
    };
    let ident = &pi.ident;
    let mutability = &pi.mutability;
    let name = arg_name(ident);
    if name == "name" {
        return Err(syn::Error::new_spanned(
            ident,
            "a #[story] parameter cannot be called `name`, which the attribute uses for the story's name",
        ));
    }
    let arg_ident = format_ident!("__arg_{}", ident);
    let read_ident = format_ident!("__read_{}", ident);
    let ty = &pt.ty;
    let label = type_label(ty);
    // Every use of the type is spanned on it, so a type with no `StoryArg`
    // impl is reported at the parameter, not at the attribute.
    let span = ty.span();
    let arg = quote_spanned!(span=> <#ty as theoria::StoryArg>);
    let config = configs.get(&name);
    let default = config.and_then(|c| c.default.as_ref()).map_or_else(
        || quote_spanned!(span=> <#arg::Value as ::core::default::Default>::default()),
        |given| {
            quote_spanned!(span=>
                <#arg::Init as ::core::convert::Into<#arg::Value>>::into(#given)
            )
        },
    );
    let seed = config.and_then(|c| c.seed.as_ref());
    let fields = config.and_then(|c| c.fields.as_ref());
    let build = match (seed, fields) {
        (Some(seed), Some((first, second))) => quote_spanned! {span=>
            <#arg::Value as theoria::__private::SeedPairArg>::arg_with_seed_and_fields(
                #name,
                #label,
                #default,
                #seed,
                (#first, #second),
            )
        },
        (Some(seed), None) => quote_spanned! {span=>
            <#arg::Value as theoria::__private::SeedArg>::arg_with_seed(
                #name,
                #label,
                #default,
                #seed,
            )
        },
        (None, Some((first, second))) => quote_spanned! {span=>
            <#arg::Value as theoria::__private::PairArg>::arg_with_fields(
                #name,
                #label,
                #default,
                (#first, #second),
            )
        },
        (None, None) => quote_spanned! {span=>
            <#arg::Value as theoria::__private::Plain>::arg(#name, #label, #default)
        },
    };
    Ok(ArgTokens {
        sig_let: quote_spanned! {span=>
            let (#read_ident, #arg_ident) = #build;
        },
        get_let: quote_spanned!(span=> let #mutability #ident: #ty = #arg::bind(#read_ident);),
        entry: quote!(#arg_ident),
    })
}

/// The type as the story wrote it, shown in the controls panel.
fn type_label(ty: &Type) -> String {
    join_tokens(quote!(#ty))
}

fn join_tokens(tokens: TokenStream2) -> String {
    let mut out = String::new();
    let mut after_word = false;
    for token in tokens {
        match token {
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::None => ("", ""),
                };
                out.push_str(open);
                out.push_str(&join_tokens(group.stream()));
                out.push_str(close);
                after_word = false;
            }
            TokenTree::Punct(punct) => {
                out.push(punct.as_char());
                if matches!(punct.as_char(), ',' | ';') {
                    out.push(' ');
                }
                after_word = false;
            }
            word @ (TokenTree::Ident(_) | TokenTree::Literal(_)) => {
                if after_word {
                    out.push(' ');
                }
                out.push_str(&word.to_string());
                after_word = true;
            }
        }
    }
    out
}

/// The doc-comment lines joined into a `Some("...")` / `None` expression.
fn doc_description(attrs: &[Attribute]) -> Expr {
    match doc_text(attrs) {
        Some(doc) => syn::parse_quote!(::std::option::Option::Some(#doc)),
        None => syn::parse_quote!(::std::option::Option::None),
    }
}

/// The doc-comment lines, trimmed and joined with newlines.
fn doc_text(attrs: &[Attribute]) -> Option<String> {
    let mut doc = String::new();
    for a in attrs {
        if a.path().is_ident("doc")
            && let Meta::NameValue(nv) = &a.meta
            && let Expr::Lit(syn::ExprLit {
                lit: Lit::Str(s), ..
            }) = &nv.value
        {
            if !doc.is_empty() {
                doc.push('\n');
            }
            doc.push_str(s.value().trim());
        }
    }
    (!doc.trim().is_empty()).then_some(doc)
}

/// How a field of a struct that derives `StoryArg` gets its value.
#[cfg_attr(test, derive(Debug, PartialEq))]
enum FieldKind {
    /// Through `theoria::__private::Field`, by its type.
    Typed,
    /// A `&'static str` drawn as a color.
    Color,
    /// No control: the start value, kept.
    Skip,
    /// A `&'static str` drawn as a number in a unit.
    Length(Length),
    /// A number drawn as a slider over a range.
    Range(Box<Range>),
    /// A `String` or `&'static str` drawn as a box of this many lines.
    Lines(u16),
}

/// A field's `#[story_arg(length(...))]`.
#[derive(Debug, PartialEq)]
struct Length {
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    unit: String,
}

/// `length(min = .., max = .., step = .., unit = "..")`, checked as far as
/// its literals allow, so a slider that could never be built does not
/// compile.
fn length(meta: &syn::meta::ParseNestedMeta, field: &str) -> syn::Result<Length> {
    let (mut min, mut max, mut step, mut unit) = (None, None, None, None);
    meta.parse_nested_meta(|inner| {
        let key = key(&inner.path);
        let slot = match key.as_str() {
            "min" => &mut min,
            "max" => &mut max,
            "step" => &mut step,
            "unit" => {
                let text: syn::LitStr = inner.value()?.parse()?;
                if unit.replace(text.value()).is_some() {
                    return Err(inner.error("`unit` is given twice"));
                }
                return Ok(());
            }
            _ => {
                return Err(inner.error(format!(
                    "`{}` is not a length option; expected `min`, `max`, `step`, or `unit`",
                    inner.path.to_token_stream(),
                )));
            }
        };
        let value: Expr = inner.value()?.parse()?;
        let number = number(&value)
            .filter(|number| number.is_finite())
            .ok_or_else(|| syn::Error::new_spanned(&value, format!("`{key}` is a number")))?;
        if slot.replace(number).is_some() {
            return Err(inner.error(format!("`{key}` is given twice")));
        }
        Ok(())
    })?;
    let unit = unit.filter(|unit| !unit.is_empty()).ok_or_else(|| {
        meta.error(format!(
            "`{field}` needs a `unit`, such as `unit = \"rem\"`"
        ))
    })?;
    if let (Some(min), Some(max)) = (min, max)
        && min > max
    {
        return Err(meta.error(format!("`{field}`'s min {min} is above its max {max}")));
    }
    if let Some(step) = step
        && step <= 0.0
    {
        return Err(meta.error(format!("`{field}`'s step {step} is not above zero")));
    }
    Ok(Length {
        min,
        max,
        step,
        unit,
    })
}

/// A field's `#[story_arg(range(...))]`, as expressions of the field's type.
#[cfg_attr(test, derive(Debug, PartialEq))]
struct Range {
    range: Expr,
    step: Option<Expr>,
}

/// `range(<range>)` or `range(<range>, step = <step>)`.
fn range(meta: &syn::meta::ParseNestedMeta, field: &str) -> syn::Result<Range> {
    let form = format!("`{field}`'s `range` is written `range(2.0..=6.0, step = 0.25)`");
    if !meta.input.peek(syn::token::Paren) {
        return Err(meta.error(form));
    }
    let content;
    syn::parenthesized!(content in meta.input);
    let options = content.parse_terminated(<Expr as syn::parse::Parse>::parse, Token![,])?;
    let mut options = options.into_iter();
    let range = match options.next() {
        Some(range) if !matches!(range, Expr::Assign(_)) => range,
        _ => return Err(meta.error(form)),
    };
    let step = match options.next() {
        None => None,
        Some(Expr::Assign(option)) if matches!(&*option.left, Expr::Path(path) if path.path.is_ident("step")) => {
            Some(*option.right)
        }
        Some(other) => return Err(syn::Error::new_spanned(other, form)),
    };
    if let Some(extra) = options.next() {
        return Err(syn::Error::new_spanned(extra, form));
    }
    Ok(Range { range, step })
}

/// The rows of `lines` or `lines = <rows>`, on the field called `field`.
fn lines(meta: &syn::meta::ParseNestedMeta, field: &str) -> syn::Result<u16> {
    if meta.input.peek(syn::token::Paren) {
        return Err(meta.error("`lines` is written `lines` or `lines = <rows>`"));
    }
    if !meta.input.peek(Token![=]) {
        return Ok(4);
    }
    let rows: Expr = meta.value()?.parse()?;
    let Expr::Lit(syn::ExprLit {
        lit: Lit::Int(rows),
        ..
    }) = &rows
    else {
        return Err(syn::Error::new_spanned(rows, "`lines` is a whole number"));
    };
    let rows = rows
        .base10_parse::<u16>()
        .map_err(|_| syn::Error::new_spanned(rows, "`lines` is at most 65535"))?;
    if rows == 0 {
        return Err(meta.error(format!("`{field}` needs one line or more")));
    }
    Ok(rows)
}

/// A number literal, negated or not.
fn number(expr: &Expr) -> Option<f64> {
    match expr {
        Expr::Lit(syn::ExprLit {
            lit: Lit::Float(lit),
            ..
        }) => lit.base10_parse().ok(),
        Expr::Lit(syn::ExprLit {
            lit: Lit::Int(lit), ..
        }) => lit.base10_parse().ok(),
        Expr::Unary(syn::ExprUnary {
            op: syn::UnOp::Neg(_),
            expr,
            ..
        }) => number(expr).map(|n| -n),
        _ => None,
    }
}

/// The `#[story_arg(...)]` options on a struct or enum, each with where it
/// was written.
#[derive(Default)]
struct ItemOptions {
    color: Option<Span>,
    /// Where an `Option` of the type starts its fields from `None`, and a
    /// `Vec` starts an item it adds.
    seed: Option<Expr>,
    /// Custom `fn(&Self) -> String` formatter for the panel's Copy box.
    copy: Option<syn::Path>,
}

/// An option's name, empty for a path that is not one identifier.
fn key(path: &syn::Path) -> String {
    path.get_ident()
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// The `#[story_arg(...)]` options on a struct or enum.
fn item_options(attrs: &[Attribute]) -> syn::Result<ItemOptions> {
    let mut found = ItemOptions::default();
    for attr in attrs.iter().filter(|a| a.path().is_ident("story_arg")) {
        attr.parse_nested_meta(|meta| {
            let span = meta.path.span();
            let key = key(&meta.path);
            match key.as_str() {
                "color" => {
                    if found.color.replace(span).is_some() {
                        return Err(meta.error("`color` is given twice"));
                    }
                }
                "seed" => {
                    if !meta.input.peek(Token![=]) {
                        return Err(meta.error("`seed` is written `seed = <value of the struct>`"));
                    }
                    let seed: Expr = meta.value()?.parse()?;
                    if found.seed.replace(seed).is_some() {
                        return Err(meta.error("`seed` is given twice"));
                    }
                }
                "copy" => {
                    if !meta.input.peek(Token![=]) {
                        return Err(meta.error("`copy` is written `copy = <path>`"));
                    }
                    let copy: syn::Path = meta.value()?.parse()?;
                    if found.copy.replace(copy).is_some() {
                        return Err(meta.error("`copy` is given twice"));
                    }
                }
                _ => {
                    return Err(meta.error(format!(
                        "`{}` is not a story_arg option here; expected `color`, `seed`, or `copy`",
                        meta.path.to_token_stream(),
                    )));
                }
            }
            Ok(())
        })?;
    }
    Ok(found)
}

/// Parsed `#[story_arg(...)]` options on a single field.
struct FieldOptions {
    kind: Option<(Span, FieldKind)>,
    display_name: Option<String>,
}

/// The `#[story_arg(...)]` options on the field called `field`.
/// Each field takes at most one control-kind option (`color`, `skip`, `length`,
/// `range`, `lines`), plus an optional `name = "..."` on a tuple variant's field.
fn field_options(attrs: &[Attribute], field: &str, named: bool) -> syn::Result<FieldOptions> {
    let mut slot: Option<(Span, &'static str, FieldKind)> = None;
    let mut display_name: Option<(Span, String)> = None;
    for attr in attrs.iter().filter(|a| a.path().is_ident("story_arg")) {
        attr.parse_nested_meta(|meta| {
            let span = meta.path.span();
            let key = key(&meta.path);
            if key == "name" {
                if named {
                    return Err(meta.error(format!(
                        "#[story_arg(name = ...)] is for a tuple variant's field, not `{field}`"
                    )));
                }
                let text: syn::LitStr = meta.value()?.parse()?;
                let value = text.value();
                if value.trim().is_empty() {
                    return Err(syn::Error::new_spanned(
                        text,
                        "a field's `name` cannot be blank",
                    ));
                }
                if display_name.replace((span, value)).is_some() {
                    return Err(meta.error("`name` is given twice"));
                }
                return Ok(());
            }
            let (name, kind) = match key.as_str() {
                "color" => ("color", FieldKind::Color),
                "skip" => ("skip", FieldKind::Skip),
                "length" => ("length", FieldKind::Length(length(&meta, field)?)),
                "range" => ("range", FieldKind::Range(Box::new(range(&meta, field)?))),
                "lines" => ("lines", FieldKind::Lines(lines(&meta, field)?)),
                _ => {
                    let expected = if named {
                        "`color`, `skip`, `length`, `range`, or `lines`"
                    } else {
                        "`color`, `skip`, `length`, `range`, `lines`, or `name`"
                    };
                    return Err(meta.error(format!(
                        "`{}` is not a story_arg option here; expected {expected}",
                        meta.path.to_token_stream(),
                    )));
                }
            };
            if let Some((_, prev, _)) = &slot {
                if *prev == name {
                    return Err(meta.error(format!("`{name}` is given twice")));
                }
                return Err(meta.error(format!("`{field}` cannot be both `{prev}` and `{name}`")));
            }
            slot = Some((span, name, kind));
            Ok(())
        })?;
    }
    if let (Some((name_span, _)), Some((_, _, FieldKind::Skip))) = (&display_name, &slot) {
        return Err(syn::Error::new(
            *name_span,
            format!("`{field}` cannot be both `skip` and `name`"),
        ));
    }
    Ok(FieldOptions {
        kind: slot.map(|(span, _, kind)| (span, kind)),
        display_name: display_name.map(|(_, value)| value),
    })
}

/// Whether `ty` is written `&'static str`.
fn is_static_str(ty: &Type) -> bool {
    let reference = match ty {
        Type::Reference(reference) => reference,
        Type::Group(group) => return is_static_str(&group.elem),
        Type::Paren(paren) => return is_static_str(&paren.elem),
        _ => return false,
    };
    reference.mutability.is_none()
        && reference
            .lifetime
            .as_ref()
            .is_some_and(|lifetime| lifetime.ident == "static")
        && matches!(&*reference.elem, Type::Path(path) if path.qself.is_none() && path.path.is_ident("str"))
}

/// Refuse generic parameters or a where clause on a derived type.
fn check_generics(input: &DeriveInput) -> syn::Result<()> {
    if !input.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &input.generics,
            "derive(StoryArg) takes a struct or enum with no generic parameters",
        ));
    }
    if let Some(clause) = &input.generics.where_clause {
        return Err(syn::Error::new_spanned(
            clause,
            "derive(StoryArg) takes a struct or enum with no where clause",
        ));
    }
    Ok(())
}

/// How one field gets its value, given the item's `#[story_arg(color)]`
/// option. Sets `colors_a_str` when the item option colors this field.
fn resolve_field_kind(
    field: &syn::Field,
    name: &str,
    every_str_a_color: Option<Span>,
    colors_a_str: &mut bool,
) -> syn::Result<(FieldKind, Option<String>)> {
    let opts = field_options(&field.attrs, name, field.ident.is_some())?;
    let kind = match opts.kind {
        Some((span, FieldKind::Color))
            if every_str_a_color.is_some() && is_static_str(&field.ty) =>
        {
            return Err(syn::Error::new(
                span,
                format!("`{name}` is already a color, from the item's #[story_arg(color)]"),
            ));
        }
        Some((_, kind)) => kind,
        None if every_str_a_color.is_some() && is_static_str(&field.ty) => {
            *colors_a_str = true;
            FieldKind::Color
        }
        None => FieldKind::Typed,
    };
    Ok((kind, opts.display_name))
}

/// How each field gets its value, from the struct's and the fields'
/// `#[story_arg(...)]` options.
fn field_kinds(
    input: &DeriveInput,
    fields: &Punctuated<syn::Field, Token![,]>,
) -> syn::Result<Vec<FieldKind>> {
    let ident = &input.ident;
    let every_str_a_color = item_options(&input.attrs)?.color;
    let mut kinds = Vec::new();
    let mut colors_a_str = false;
    for field in fields {
        let name = field.ident.as_ref().map_or_else(String::new, arg_name);
        let (kind, _) = resolve_field_kind(field, &name, every_str_a_color, &mut colors_a_str)?;
        kinds.push(kind);
    }
    if let Some(color) = every_str_a_color
        && !colors_a_str
    {
        return Err(syn::Error::new(
            color,
            format!("`{ident}` has no `&'static str` field to make a color"),
        ));
    }
    if kinds.iter().all(|kind| matches!(kind, FieldKind::Skip)) {
        return Err(syn::Error::new_spanned(
            ident,
            format!("`{ident}` has no field with a control"),
        ));
    }
    Ok(kinds)
}

/// The expression that builds one control-bearing field's `(Signal<T>, Arg)`.
fn field_build(
    name: &str,
    label: &str,
    ty: &Type,
    start: &Ident,
    kind: &FieldKind,
) -> TokenStream2 {
    match kind {
        FieldKind::Skip => unreachable!("skipped fields have no control"),
        FieldKind::Typed => quote_spanned!(ty.span()=>
            <#ty as theoria::__private::Field>::field(#name, #label, #start)
        ),
        FieldKind::Color => quote_spanned!(ty.span()=>
            <#ty as theoria::__private::ColorField>::color_field(#name, #label, #start)
        ),
        FieldKind::Length(Length {
            min,
            max,
            step,
            unit,
        }) => {
            let min = min.map(|min| quote!(.min(#min)));
            let max = max.map(|max| quote!(.max(#max)));
            let step = step.map(|step| quote!(.step(#step)));
            quote_spanned!(ty.span()=>
                <#ty as theoria::__private::LengthField>::length_field(
                    #name,
                    #label,
                    #start,
                    theoria::Bounded::new(0.0) #min #max #step,
                    #unit,
                )
            )
        }
        FieldKind::Range(slider) => {
            let (range, step) = (&slider.range, option(slider.step.as_ref()));
            quote_spanned!(ty.span()=>
                <#ty as theoria::__private::Number>::range_field(#name, #label, #start, #range, #step)
            )
        }
        FieldKind::Lines(rows) => quote_spanned!(ty.span()=>
            theoria::__private::lines_field::<#ty>(#name, #label, #start, #rows)
        ),
    }
}

/// `expr` as an `Option` in the expansion.
fn option(expr: Option<&Expr>) -> TokenStream2 {
    if let Some(expr) = expr {
        quote!(::core::option::Option::Some(#expr))
    } else {
        quote!(::core::option::Option::None)
    }
}

/// The statement that moves the numbers in `value`, a `&mut` to a field, to
/// ones their sliders hold, if the field can have any.
fn settle(name: &str, ty: &Type, kind: &FieldKind, value: &TokenStream2) -> Option<TokenStream2> {
    match kind {
        FieldKind::Typed => Some(quote_spanned!(ty.span()=>
            <#ty as theoria::__private::Field>::settle(#value);
        )),
        FieldKind::Range(slider) => {
            let (range, step) = (&slider.range, option(slider.step.as_ref()));
            Some(quote_spanned!(ty.span()=>
                <#ty as theoria::__private::Number>::range_settle(#value, #name, #range, #step);
            ))
        }
        FieldKind::Color | FieldKind::Skip | FieldKind::Length(_) | FieldKind::Lines(_) => None,
    }
}

/// Where a field of a variant the story did not start on starts.
fn unchosen_start(name: &str, ty: &Type, kind: &FieldKind) -> TokenStream2 {
    let default = quote_spanned!(ty.span()=> <#ty as ::core::default::Default>::default());
    match settle(name, ty, kind, &quote!(&mut __value)) {
        Some(settle) => quote!({
            let mut __value: #ty = #default;
            #settle
            __value
        }),
        None => default,
    }
}

/// Shared trait impls for a derived struct or enum.
fn story_arg_traits(
    ident: &Ident,
    label: &str,
    seed: Option<Expr>,
    copy: Option<syn::Path>,
    code_body: &TokenStream2,
    arg_body: &TokenStream2,
    settle_body: &TokenStream2,
) -> TokenStream2 {
    let seeded = seed.map(|seed| {
        let seed = quote_spanned!(seed.span()=> #seed);
        quote! {
            #[automatically_derived]
            impl theoria::__private::Seeded for #ident {
                fn seed() -> Self {
                    #seed
                }
            }
        }
    });
    let code_body = match copy {
        Some(path) => {
            let formatted = quote_spanned!(path.span()=>
                let __code: ::std::string::String = #path(self);
            );
            quote! {
                #formatted
                f.write_str(&__code)
            }
        }
        None => code_body.clone(),
    };
    quote! {
        #[automatically_derived]
        impl theoria::__private::Sealed for #ident {}

        #[automatically_derived]
        impl theoria::__private::Code for #ident {
            fn fmt_code(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                #code_body
            }
        }

        #[automatically_derived]
        impl theoria::__private::Struct for #ident {
            fn label() -> &'static str {
                #label
            }
        }

        #seeded

        #[automatically_derived]
        impl theoria::StoryArg for #ident {
            type Value = Self;
            type Init = Self;

            fn bind(signal: theoria::__private::Signal<Self>) -> Self {
                theoria::__private::read(signal)
            }
        }

        #[automatically_derived]
        impl theoria::__private::Signalable for #ident {}

        #[automatically_derived]
        impl theoria::__private::Plain for #ident {
            fn arg(
                __name: &'static str,
                __ty: &'static str,
                __start: Self,
            ) -> (theoria::__private::Signal<Self>, theoria::Arg) {
                #arg_body
            }

            fn settle(&mut self) {
                #settle_body
            }
        }
    }
}

fn story_arg_impl(input: &DeriveInput) -> syn::Result<TokenStream2> {
    check_generics(input)?;
    let opts = item_options(&input.attrs)?;
    match &input.data {
        Data::Struct(syn::DataStruct {
            fields: syn::Fields::Named(fields),
            ..
        }) => story_arg_struct(input, &fields.named, opts),
        Data::Enum(data) => story_arg_enum(input, data, opts),
        _ => Err(syn::Error::new_spanned(
            &input.ident,
            "derive(StoryArg) takes a struct with named fields or an enum",
        )),
    }
}

fn story_arg_struct(
    input: &DeriveInput,
    fields: &Punctuated<syn::Field, Token![,]>,
    opts: ItemOptions,
) -> syn::Result<TokenStream2> {
    let ident = &input.ident;
    let label = ident.to_string();
    let kinds = field_kinds(input, fields)?;

    let mut lets = Vec::new();
    let mut args = Vec::new();
    let mut values = Vec::new();
    let mut code_fields = Vec::new();
    let mut settles = Vec::new();
    for (index, (field, kind)) in fields.iter().zip(&kinds).enumerate() {
        let member = field.ident.as_ref().expect("a named field");
        let debug_name = member.to_string();
        // Named by position, not by the field, so a field the crate allows to
        // be camelCase does not give the derive a local that warns.
        let start = format_ident!("__start_{}", index);
        lets.push(quote!(let #start = ::core::clone::Clone::clone(&__start.#member);));
        if matches!(kind, FieldKind::Skip) {
            code_fields.push(quote!(.field(#debug_name, &self.#member)));
            values.push(quote!(#member: ::core::clone::Clone::clone(&#start)));
            continue;
        }
        let (name, label, ty) = (arg_name(member), type_label(&field.ty), &field.ty);
        let build = field_build(&name, &label, ty, &start, kind);
        settles.extend(settle(&name, ty, kind, &quote!(&mut self.#member)));
        code_fields.push(quote!(.field(#debug_name, &theoria::__private::AsCode(&self.#member))));
        let (read, arg) = (
            format_ident!("__read_{}", index),
            format_ident!("__arg_{}", index),
        );
        let described =
            doc_text(&field.attrs).map(|doc| quote!(let #arg = #arg.with_description(#doc);));
        lets.push(quote! {
            let (#read, #arg) = #build;
            #described
        });
        args.push(arg);
        values.push(quote!(#member: theoria::__private::read(#read)));
    }

    Ok(story_arg_traits(
        ident,
        &label,
        opts.seed,
        opts.copy,
        &quote!(f.debug_struct(#label)#(#code_fields)*.finish()),
        &quote! {
            #(#lets)*
            theoria::__private::group(__name, __ty, ::std::vec![#(#args),*], move || Self {
                #(#values),*
            })
        },
        &quote!(#(#settles)*),
    ))
}

/// One enum variant's codegen pieces: start-value unpacking, control
/// building, value reconstruction, and `Code` formatting.
struct VariantParts {
    decls: Vec<TokenStream2>,
    unpack_arm: TokenStream2,
    settle_arm: TokenStream2,
    lets: Vec<TokenStream2>,
    entry: TokenStream2,
    build_arm: TokenStream2,
    code_arm: TokenStream2,
}

fn refuse_variant_options(variant: &syn::Variant) -> syn::Result<()> {
    if let Some(attr) = variant
        .attrs
        .iter()
        .find(|a| a.path().is_ident("story_arg"))
    {
        return Err(syn::Error::new_spanned(
            attr,
            "#[story_arg(...)] goes on the enum or a variant's field, not on the variant",
        ));
    }
    Ok(())
}

fn enum_variant_parts(
    enum_label: &str,
    vi: usize,
    variant: &syn::Variant,
    every_str_a_color: Option<Span>,
    colors_a_str: &mut bool,
) -> syn::Result<VariantParts> {
    refuse_variant_options(variant)?;
    let v_ident = &variant.ident;
    let v_name = v_ident.to_string();
    let qualified = format!("{enum_label}::{v_name}");

    let mut decls = Vec::new();
    let mut unpack_pats = Vec::new();
    let mut unpack_sets = Vec::new();
    let mut settles = Vec::new();
    let mut lets = Vec::new();
    let mut v_args = Vec::new();
    let mut build_fields = Vec::new();
    let mut code_pats = Vec::new();
    let mut code_calls = Vec::new();

    for (fi, field) in variant.fields.iter().enumerate() {
        let name = field
            .ident
            .as_ref()
            .map_or_else(|| fi.to_string(), arg_name);
        let (kind, display_name) =
            resolve_field_kind(field, &name, every_str_a_color, colors_a_str)?;
        let ty = &field.ty;
        let slot = format_ident!("__slot_{vi}_{fi}");
        let pat = format_ident!("__f_{fi}");
        let start = format_ident!("__start_{vi}_{fi}");
        decls.push(
            quote!(let mut #slot: ::core::option::Option<#ty> = ::core::option::Option::None;),
        );
        unpack_sets.push(quote!(#slot = ::core::option::Option::Some(#pat);));
        settles.extend(settle(&name, ty, &kind, &quote!(#pat)));
        let default_expr = unchosen_start(&name, ty, &kind);
        lets.push(quote!(let #start: #ty = #slot.unwrap_or_else(|| #default_expr);));

        let code_val = if matches!(kind, FieldKind::Skip) {
            quote!(#pat)
        } else {
            quote!(&theoria::__private::AsCode(#pat))
        };

        let value_expr = if matches!(kind, FieldKind::Skip) {
            quote!(::core::clone::Clone::clone(&#start))
        } else {
            let label = type_label(ty);
            let build = field_build(&name, &label, ty, &start, &kind);
            let (read, arg) = (
                format_ident!("__read_{vi}_{fi}"),
                format_ident!("__arg_{vi}_{fi}"),
            );
            let described = doc_text(&field.attrs).map(|doc| quote!(.with_description(#doc)));
            let labelled = display_name.map(|label| quote!(.with_label(#label)));
            lets.push(quote! {
                let (#read, #arg) = #build;
                let #arg = #arg #described #labelled;
            });
            v_args.push(arg);
            quote!(theoria::__private::read(#read))
        };

        if let Some(member) = &field.ident {
            let debug_name = member.to_string();
            unpack_pats.push(quote!(#member: #pat));
            build_fields.push(quote!(#member: #value_expr));
            code_pats.push(quote!(#member: #pat));
            code_calls.push(quote!(.field(#debug_name, #code_val)));
        } else {
            unpack_pats.push(quote!(#pat));
            build_fields.push(value_expr);
            code_pats.push(quote!(#pat));
            code_calls.push(quote!(.field(#code_val)));
        }
    }

    let (pattern, build_arm, code_arm) = match &variant.fields {
        syn::Fields::Unit => (
            quote!(Self::#v_ident),
            quote!(#vi => Self::#v_ident),
            quote!(Self::#v_ident => f.write_str(#qualified)),
        ),
        syn::Fields::Unnamed(_) => (
            quote!(Self::#v_ident(#(#unpack_pats),*)),
            quote!(#vi => Self::#v_ident(#(#build_fields),*)),
            quote!(Self::#v_ident(#(#code_pats),*) => f.debug_tuple(#qualified)#(#code_calls)*.finish()),
        ),
        syn::Fields::Named(_) => (
            quote!(Self::#v_ident { #(#unpack_pats),* }),
            quote!(#vi => Self::#v_ident { #(#build_fields),* }),
            quote!(Self::#v_ident { #(#code_pats),* } => f.debug_struct(#qualified)#(#code_calls)*.finish()),
        ),
    };

    Ok(VariantParts {
        decls,
        unpack_arm: quote!(#pattern => { #(#unpack_sets)* #vi }),
        settle_arm: quote!(#pattern => { #(#settles)* }),
        lets,
        entry: quote!((#v_name, ::std::vec![#(#v_args),*])),
        build_arm,
        code_arm,
    })
}

fn story_arg_enum(
    input: &DeriveInput,
    data: &syn::DataEnum,
    opts: ItemOptions,
) -> syn::Result<TokenStream2> {
    let ident = &input.ident;
    let label = ident.to_string();
    if data.variants.is_empty() {
        return Err(syn::Error::new_spanned(
            ident,
            "derive(StoryArg) takes an enum with at least one variant",
        ));
    }

    let mut colors_a_str = false;
    let mut parts = Vec::with_capacity(data.variants.len());
    for (vi, variant) in data.variants.iter().enumerate() {
        parts.push(enum_variant_parts(
            &label,
            vi,
            variant,
            opts.color,
            &mut colors_a_str,
        )?);
    }
    if let Some(color) = opts.color
        && !colors_a_str
    {
        return Err(syn::Error::new(
            color,
            format!("`{ident}` has no `&'static str` field to make a color"),
        ));
    }

    let decls: Vec<_> = parts.iter().flat_map(|p| &p.decls).collect();
    let unpack_arms: Vec<_> = parts.iter().map(|p| &p.unpack_arm).collect();
    let settle_arms: Vec<_> = parts.iter().map(|p| &p.settle_arm).collect();
    let lets: Vec<_> = parts.iter().flat_map(|p| &p.lets).collect();
    let entries: Vec<_> = parts.iter().map(|p| &p.entry).collect();
    let build_arms: Vec<_> = parts.iter().map(|p| &p.build_arm).collect();
    let code_arms: Vec<_> = parts.iter().map(|p| &p.code_arm).collect();

    Ok(story_arg_traits(
        ident,
        &label,
        opts.seed,
        opts.copy,
        &quote! {
            match self {
                #(#code_arms,)*
            }
        },
        &quote! {
            #(#decls)*
            let __start_variant: usize = match __start {
                #(#unpack_arms,)*
            };
            #(#lets)*
            theoria::__private::variant(
                __name,
                __ty,
                __start_variant,
                ::std::vec![#(#entries),*],
                move |__selected| match __selected {
                    #(#build_arms,)*
                    _ => ::core::unreachable!("selected variant is in range"),
                },
            )
        },
        &quote! {
            match self {
                #(#settle_arms)*
            }
        },
    ))
}

/// The body's source text (braces stripped) as a string literal, for "show
/// code". Falls back to the token stream when span source text is unavailable.
fn body_source(func: &ItemFn) -> Expr {
    let raw = func
        .block
        .span()
        .source_text()
        .unwrap_or_else(|| quote!(#func).to_string());
    let s = raw
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .trim()
        .to_string();
    syn::parse_quote!(#s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;

    #[test]
    fn a_self_receiver_is_refused() {
        let err = story_impl(
            quote!(),
            quote! { fn bad(&self) -> impl IntoView { view! {} } },
        )
        .expect_err("a self receiver");
        assert!(err.to_string().contains("self"), "got: {err}");
    }

    #[test]
    fn a_doc_comments_lines_are_joined_with_newlines() {
        let f: ItemFn = syn::parse_quote! {
            /// First line.
            /// Second line.
            fn x() -> impl IntoView { view! {} }
        };
        assert_eq!(
            doc_text(&f.attrs).as_deref(),
            Some("First line.\nSecond line.")
        );
    }

    #[test]
    fn no_doc_comment_is_no_description() {
        let f: ItemFn = syn::parse_quote! { fn x() -> impl IntoView { view! {} } };
        assert_eq!(doc_text(&f.attrs), None);
    }

    #[test]
    fn a_type_label_has_no_spaces_inside_a_generic_type() {
        assert_eq!(type_label(&syn::parse_quote!(Signal<f64>)), "Signal<f64>");
        assert_eq!(
            type_label(&syn::parse_quote!(leptos::prelude::Signal<String>)),
            "leptos::prelude::Signal<String>"
        );
    }

    #[test]
    fn a_type_label_keeps_the_space_between_two_words() {
        assert_eq!(
            type_label(&syn::parse_quote!(Choice<&'static str>)),
            "Choice<&'static str>"
        );
    }

    #[test]
    fn a_type_label_puts_a_space_after_a_comma_or_semicolon() {
        assert_eq!(type_label(&syn::parse_quote!((f64, bool))), "(f64, bool)");
        assert_eq!(type_label(&syn::parse_quote!([f64; 3])), "[f64; 3]");
    }

    #[test]
    fn a_type_label_keeps_each_groups_delimiters() {
        assert_eq!(type_label(&syn::parse_quote!(Grid<{ N }>)), "Grid<{N}>");
        let undelimited = proc_macro2::Group::new(Delimiter::None, quote!(f64));
        assert_eq!(join_tokens(quote!(Signal<#undelimited>)), "Signal<f64>");
    }

    /// The error `#[story]` gives a story with `params`, which must be refused.
    fn refused_story(attr: TokenStream2, params: &TokenStream2) -> String {
        match story_impl(attr, quote! { fn x(#params) -> impl IntoView { view! {} } }) {
            Ok(out) => panic!("accepted; got:\n{out}"),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn a_default_for_a_parameter_the_story_lacks_is_refused_by_its_key() {
        let err = refused_story(quote!(widht = 12.0), &quote!(width: f64));
        assert!(err.contains("`widht`"), "got: {err}");
    }

    #[test]
    fn an_attribute_entry_with_no_value_is_refused_with_the_form_it_takes() {
        let err = refused_story(quote!(active), &quote!(active: bool));
        assert!(err.contains("`key = value`"), "got: {err}");
    }

    #[test]
    fn a_parameter_called_name_is_refused() {
        let err = refused_story(quote!(), &quote!(name: String));
        assert!(err.contains("`name`"), "got: {err}");
    }

    #[test]
    fn a_raw_identifier_parameter_is_named_without_its_prefix() {
        assert_eq!(
            param_name(&syn::parse_quote!(r#type: String)).as_deref(),
            Some("type")
        );
    }

    #[test]
    fn a_mut_parameter_is_accepted() {
        let arg = story_arg(&syn::parse_quote!(mut label: String), &HashMap::new());
        assert!(arg.is_ok(), "got: {:?}", arg.err().map(|e| e.to_string()));
    }

    /// The derive's error for `item`, which must be refused.
    fn refused(item: TokenStream2) -> String {
        match story_arg_impl(&syn::parse2(item).expect("a parsable item")) {
            Ok(out) => panic!("accepted; got:\n{out}"),
            Err(e) => e.to_string(),
        }
    }

    fn kinds(item: TokenStream2) -> Vec<FieldKind> {
        let input: DeriveInput = syn::parse2(item).expect("a parsable item");
        let Data::Struct(syn::DataStruct {
            fields: syn::Fields::Named(fields),
            ..
        }) = &input.data
        else {
            panic!("expected a struct with named fields");
        };
        field_kinds(&input, &fields.named).unwrap_or_else(|e| panic!("refused: {e}"))
    }

    #[test]
    fn the_derive_refuses_an_empty_enum() {
        let err = refused(quote!(
            enum Empty {}
        ));
        assert!(err.contains("at least one variant"), "got: {err}");
    }

    #[test]
    fn the_derive_refuses_a_union() {
        let err = refused(quote!(
            union Raw {
                a: u8,
            }
        ));
        assert!(err.contains("named fields or an enum"), "got: {err}");
    }

    #[test]
    fn the_derive_refuses_a_generic_enum() {
        let err = refused(quote!(
            enum Choice<T> {
                One(T),
            }
        ));
        assert!(err.contains("no generic parameters"), "got: {err}");
    }

    #[test]
    fn the_derive_refuses_story_arg_on_a_variant() {
        let err = refused(quote!(
            enum Code {
                #[story_arg(lines)]
                Text(String),
            }
        ));
        assert!(err.contains("not on the variant"), "got: {err}");
    }

    #[test]
    fn a_color_enum_with_no_str_field_is_refused() {
        let err = refused(quote!(
            #[story_arg(color)]
            enum Code {
                Plain,
                Text(String),
            }
        ));
        assert!(err.contains("no `&'static str` field"), "got: {err}");
    }

    #[test]
    fn a_color_field_in_a_color_enum_is_refused() {
        let err = refused(quote!(
            #[story_arg(color)]
            enum Swatch {
                Named(#[story_arg(color)] &'static str),
            }
        ));
        assert!(err.contains("`0` is already a color"), "got: {err}");
    }

    #[test]
    fn the_derive_refuses_a_tuple_struct() {
        let err = refused(quote!(
            struct Theme(&'static str);
        ));
        assert!(err.contains("named fields"), "got: {err}");
    }

    #[test]
    fn the_derive_refuses_a_generic_struct() {
        let err = refused(quote!(
            struct Theme<T> {
                ink: T,
            }
        ));
        assert!(err.contains("no generic parameters"), "got: {err}");
    }

    #[test]
    fn the_derive_refuses_a_where_clause() {
        let err = refused(quote!(
            struct Theme
            where
                u8: Copy,
            {
                ink: &'static str,
            }
        ));
        assert!(err.contains("no where clause"), "got: {err}");
    }

    #[test]
    fn an_unknown_field_option_is_refused_by_name() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(colour)]
                ink: &'static str,
            }
        ));
        assert!(err.contains("`colour`"), "got: {err}");
    }

    #[test]
    fn skip_on_the_struct_is_refused() {
        let err = refused(quote!(
            #[story_arg(skip)]
            struct Theme {
                ink: &'static str,
            }
        ));
        assert!(err.contains("`skip`"), "got: {err}");
    }

    #[test]
    fn an_option_given_twice_is_refused() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(skip, skip)]
                ink: &'static str,
                font: &'static str,
            }
        ));
        assert!(err.contains("twice"), "got: {err}");
    }

    #[test]
    fn seed_on_a_field_is_refused() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(seed = "#000")]
                ink: &'static str,
            }
        ));
        assert!(
            err.contains("`seed` is not a story_arg option here"),
            "got: {err}"
        );
    }

    #[test]
    fn a_seed_on_the_struct_is_accepted() {
        let input: DeriveInput = syn::parse2(quote!(
            #[story_arg(seed = DAY)]
            struct Theme {
                ink: &'static str,
            }
        ))
        .expect("a parsable item");
        let out = story_arg_impl(&input);
        assert!(out.is_ok(), "got: {:?}", out.err().map(|e| e.to_string()));
    }

    #[test]
    fn a_seed_given_twice_is_refused() {
        let err = refused(quote!(
            #[story_arg(seed = DAY, seed = NIGHT)]
            struct Theme {
                ink: &'static str,
            }
        ));
        assert!(err.contains("`seed` is given twice"), "got: {err}");
    }

    #[test]
    fn color_given_twice_on_the_struct_is_refused() {
        let err = refused(quote!(
            #[story_arg(color, color)]
            struct Theme {
                ink: &'static str,
            }
        ));
        assert!(err.contains("`color` is given twice"), "got: {err}");
    }

    #[test]
    fn a_seed_with_no_value_is_refused() {
        let err = refused(quote!(
            #[story_arg(seed)]
            struct Theme {
                ink: &'static str,
            }
        ));
        assert!(err.contains("`seed` is written `seed = "), "got: {err}");
    }

    #[test]
    fn copy_on_a_field_is_refused() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(copy = format_theme)]
                ink: &'static str,
            }
        ));
        assert!(
            err.contains("`copy` is not a story_arg option here"),
            "got: {err}"
        );
    }

    #[test]
    fn copy_given_twice_is_refused() {
        let err = refused(quote!(
            #[story_arg(copy = first, copy = second)]
            struct Theme {
                ink: &'static str,
            }
        ));
        assert!(err.contains("`copy` is given twice"), "got: {err}");
    }

    #[test]
    fn copy_with_no_value_is_refused() {
        let err = refused(quote!(
            #[story_arg(copy)]
            struct Theme {
                ink: &'static str,
            }
        ));
        assert!(err.contains("`copy` is written `copy = "), "got: {err}");
    }

    #[test]
    fn copy_with_a_non_path_is_refused() {
        let err = refused(quote!(
            #[story_arg(copy = "format_theme")]
            struct Theme {
                ink: &'static str,
            }
        ));
        assert!(err.contains("expected identifier"), "got: {err}");
    }

    #[test]
    fn a_skipped_color_is_refused_by_the_fields_name() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(color, skip)]
                ink: &'static str,
                font: &'static str,
            }
        ));
        assert!(
            err.contains("`ink` cannot be both `color` and `skip`"),
            "got: {err}"
        );
    }

    #[test]
    fn a_color_field_in_a_color_struct_is_refused_by_the_fields_name() {
        let err = refused(quote!(
            #[story_arg(color)]
            struct Theme {
                #[story_arg(color)]
                ink: &'static str,
            }
        ));
        assert!(err.contains("`ink` is already a color"), "got: {err}");
    }

    #[test]
    fn a_color_struct_with_no_str_field_is_refused() {
        let err = refused(quote!(
            #[story_arg(color)]
            struct Theme {
                ink: String,
            }
        ));
        assert!(err.contains("no `&'static str` field"), "got: {err}");
    }

    #[test]
    fn a_color_struct_whose_str_fields_are_all_skipped_is_refused() {
        let err = refused(quote!(
            #[story_arg(color)]
            struct Theme {
                #[story_arg(skip)]
                ink: &'static str,
                size: f64,
            }
        ));
        assert!(err.contains("no `&'static str` field"), "got: {err}");
    }

    #[test]
    fn color_on_a_string_field_in_a_color_struct_is_left_to_the_type_check() {
        let kinds = kinds(quote!(
            #[story_arg(color)]
            struct Theme {
                ink: &'static str,
                #[story_arg(color)]
                label: String,
            }
        ));
        assert_eq!(kinds, [FieldKind::Color, FieldKind::Color]);
    }

    #[test]
    fn a_color_struct_draws_only_its_str_fields_as_colors() {
        let kinds = kinds(quote!(
            #[story_arg(color)]
            struct Theme {
                ink: &'static str,
                label: String,
                #[story_arg(skip)]
                version: u32,
            }
        ));
        assert_eq!(kinds, [FieldKind::Color, FieldKind::Typed, FieldKind::Skip]);
    }

    #[test]
    fn without_options_every_field_is_drawn_by_its_type() {
        let kinds = kinds(quote!(
            struct Theme {
                ink: &'static str,
                label: String,
            }
        ));
        assert_eq!(kinds, [FieldKind::Typed, FieldKind::Typed]);
    }

    #[test]
    fn a_range_field_takes_any_expression_for_its_range_and_step() {
        let kinds = kinds(quote!(
            struct Gate {
                #[story_arg(range(Self::POST, step = STEP / 2.0))]
                post: f64,
                #[story_arg(range(0..=4))]
                flutes: u8,
            }
        ));
        assert_eq!(
            kinds,
            [
                FieldKind::Range(Box::new(Range {
                    range: syn::parse_quote!(Self::POST),
                    step: Some(syn::parse_quote!(STEP / 2.0)),
                })),
                FieldKind::Range(Box::new(Range {
                    range: syn::parse_quote!(0..=4),
                    step: None,
                })),
            ]
        );
    }

    #[test]
    fn a_range_in_another_form_is_refused_with_the_form_it_takes() {
        for option in [
            quote!(range),
            quote!(range()),
            quote!(range = 2.0..=6.0),
            quote!(range(step = 0.25)),
            quote!(range(2.0..=6.0, 0.25)),
            quote!(range(2.0..=6.0, steps = 0.25)),
            quote!(range(2.0..=6.0, step = 0.25, step = 0.5)),
        ] {
            let err = refused(quote!(
                struct Gate {
                    #[story_arg(#option)]
                    post: f64,
                }
            ));
            assert!(
                err.contains("`post`'s `range` is written `range(2.0..=6.0, step = 0.25)`"),
                "{option}: {err}"
            );
        }
    }

    #[test]
    fn a_range_beside_another_control_is_refused() {
        let err = refused(quote!(
            struct Gate {
                #[story_arg(range(0..=4), skip)]
                flutes: u8,
            }
        ));
        assert!(
            err.contains("`flutes` cannot be both `range` and `skip`"),
            "got: {err}"
        );
    }

    #[test]
    fn a_length_field_takes_its_bounds_step_and_unit() {
        let kinds = kinds(quote!(
            struct Theme {
                #[story_arg(length(min = 0, max = 2, step = 0.125, unit = "rem"))]
                radius: &'static str,
            }
        ));
        assert_eq!(
            kinds,
            [FieldKind::Length(Length {
                min: Some(0.0),
                max: Some(2.0),
                step: Some(0.125),
                unit: "rem".to_string(),
            })]
        );
    }

    #[test]
    fn a_length_needs_only_its_unit() {
        let kinds = kinds(quote!(
            struct Theme {
                #[story_arg(length(unit = "px"))]
                gap: &'static str,
            }
        ));
        assert_eq!(
            kinds,
            [FieldKind::Length(Length {
                min: None,
                max: None,
                step: None,
                unit: "px".to_string(),
            })]
        );
    }

    #[test]
    fn a_length_whose_min_is_its_max_is_a_length() {
        let kinds = kinds(quote!(
            struct Theme {
                #[story_arg(length(min = 1, max = 1, unit = "rem"))]
                radius: &'static str,
            }
        ));
        assert_eq!(
            kinds,
            [FieldKind::Length(Length {
                min: Some(1.0),
                max: Some(1.0),
                step: None,
                unit: "rem".to_string(),
            })]
        );
    }

    #[test]
    fn a_length_takes_a_negative_bound() {
        let kinds = kinds(quote!(
            struct Theme {
                #[story_arg(length(min = -1.5, unit = "em"))]
                indent: &'static str,
            }
        ));
        assert_eq!(
            kinds,
            [FieldKind::Length(Length {
                min: Some(-1.5),
                max: None,
                step: None,
                unit: "em".to_string(),
            })]
        );
    }

    #[test]
    fn a_length_in_a_color_struct_is_a_length() {
        let kinds = kinds(quote!(
            #[story_arg(color)]
            struct Theme {
                ink: &'static str,
                #[story_arg(length(unit = "rem"))]
                radius: &'static str,
            }
        ));
        assert!(
            matches!(&kinds[..], [FieldKind::Color, FieldKind::Length(_)]),
            "got: {kinds:?}"
        );
    }

    #[test]
    fn length_on_the_struct_is_refused() {
        let err = refused(quote!(
            #[story_arg(length(unit = "rem"))]
            struct Theme {
                radius: &'static str,
            }
        ));
        assert!(
            err.contains("`length` is not a story_arg option here"),
            "got: {err}"
        );
    }

    #[test]
    fn a_length_with_no_unit_is_refused_by_the_fields_name() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(min = 0, max = 2))]
                radius: &'static str,
            }
        ));
        assert!(err.contains("`radius` needs a `unit`"), "got: {err}");
    }

    #[test]
    fn a_length_whose_min_is_above_its_max_is_refused_by_the_fields_name() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(min = 2, max = 1, unit = "rem"))]
                radius: &'static str,
            }
        ));
        assert!(
            err.contains("`radius`'s min 2 is above its max 1"),
            "got: {err}"
        );
    }

    #[test]
    fn a_length_whose_step_is_not_above_zero_is_refused_by_the_fields_name() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(step = 0, unit = "rem"))]
                radius: &'static str,
            }
        ));
        assert!(
            err.contains("`radius`'s step 0 is not above zero"),
            "got: {err}"
        );
    }

    #[test]
    fn a_length_bound_that_is_not_a_number_is_refused() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(min = LOW, unit = "rem"))]
                radius: &'static str,
            }
        ));
        assert!(err.contains("`min` is a number"), "got: {err}");
    }

    #[test]
    fn an_unknown_length_key_is_refused_by_name() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(units = "rem"))]
                radius: &'static str,
            }
        ));
        assert!(err.contains("`units`"), "got: {err}");
    }

    #[test]
    fn a_length_bound_too_large_for_a_number_is_refused() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(max = 1e400, unit = "rem"))]
                radius: &'static str,
            }
        ));
        assert!(err.contains("`max` is a number"), "got: {err}");
    }

    #[test]
    fn a_length_with_an_empty_unit_is_refused_by_the_fields_name() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(unit = ""))]
                radius: &'static str,
            }
        ));
        assert!(err.contains("`radius` needs a `unit`"), "got: {err}");
    }

    #[test]
    fn a_length_given_twice_is_refused() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(unit = "rem"), length(unit = "px"))]
                radius: &'static str,
            }
        ));
        assert!(err.contains("`length` is given twice"), "got: {err}");
    }

    #[test]
    fn a_length_unit_given_twice_is_refused() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(unit = "rem", unit = "px"))]
                radius: &'static str,
            }
        ));
        assert!(err.contains("`unit` is given twice"), "got: {err}");
    }

    #[test]
    fn a_length_bound_given_twice_is_refused_by_its_key() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(length(min = 0, min = 1, unit = "rem"))]
                radius: &'static str,
            }
        ));
        assert!(err.contains("`min` is given twice"), "got: {err}");
    }

    #[test]
    fn a_length_that_is_also_a_color_is_refused_by_the_fields_name() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(color, length(unit = "rem"))]
                radius: &'static str,
            }
        ));
        assert!(
            err.contains("`radius` cannot be both `color` and `length`"),
            "got: {err}"
        );
    }

    #[test]
    fn a_skipped_length_is_refused_by_the_fields_name() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(skip, length(unit = "rem"))]
                radius: &'static str,
                ink: &'static str,
            }
        ));
        assert!(
            err.contains("`radius` cannot be both `skip` and `length`"),
            "got: {err}"
        );
    }

    #[test]
    fn a_lines_field_takes_its_rows() {
        let kinds = kinds(quote!(
            struct Tab {
                #[story_arg(lines = 6)]
                code: String,
            }
        ));
        assert_eq!(kinds, [FieldKind::Lines(6)]);
    }

    #[test]
    fn lines_without_a_number_is_four_rows() {
        let kinds = kinds(quote!(
            struct Tab {
                #[story_arg(lines)]
                code: String,
            }
        ));
        assert_eq!(kinds, [FieldKind::Lines(4)]);
    }

    #[test]
    fn a_lines_field_in_a_color_struct_is_lines() {
        let kinds = kinds(quote!(
            #[story_arg(color)]
            struct Tab {
                ink: &'static str,
                #[story_arg(lines)]
                code: &'static str,
            }
        ));
        assert_eq!(kinds, [FieldKind::Color, FieldKind::Lines(4)]);
    }

    #[test]
    fn lines_of_zero_is_refused_by_the_fields_name() {
        let err = refused(quote!(
            struct Tab {
                #[story_arg(lines = 0)]
                code: String,
            }
        ));
        assert!(err.contains("`code` needs one line or more"), "got: {err}");
    }

    #[test]
    fn lines_that_are_not_a_whole_number_are_refused() {
        let err = refused(quote!(
            struct Tab {
                #[story_arg(lines = "6")]
                code: String,
            }
        ));
        assert!(err.contains("`lines` is a whole number"), "got: {err}");
    }

    #[test]
    fn lines_in_parentheses_is_refused_with_the_form_it_takes() {
        let err = refused(quote!(
            struct Tab {
                #[story_arg(lines(6))]
                code: String,
            }
        ));
        assert!(
            err.contains("`lines` is written `lines` or `lines = <rows>`"),
            "got: {err}"
        );
    }

    #[test]
    fn lines_too_many_for_a_box_are_refused_with_the_most_it_takes() {
        let err = refused(quote!(
            struct Tab {
                #[story_arg(lines = 70000)]
                code: String,
            }
        ));
        assert!(err.contains("`lines` is at most 65535"), "got: {err}");
    }

    #[test]
    fn lines_given_twice_is_refused() {
        let err = refused(quote!(
            struct Tab {
                #[story_arg(lines, lines = 6)]
                code: String,
            }
        ));
        assert!(err.contains("`lines` is given twice"), "got: {err}");
    }

    #[test]
    fn lines_on_the_struct_is_refused() {
        let err = refused(quote!(
            #[story_arg(lines)]
            struct Tab {
                code: String,
            }
        ));
        assert!(
            err.contains("`lines` is not a story_arg option here"),
            "got: {err}"
        );
    }

    #[test]
    fn lines_with_another_option_is_refused_by_the_fields_name() {
        for (name, other) in [
            ("color", quote!(color)),
            ("skip", quote!(skip)),
            ("length", quote!(length(unit = "rem"))),
        ] {
            let err = refused(quote!(
                struct Tab {
                    #[story_arg(lines, #other)]
                    code: &'static str,
                }
            ));
            assert!(
                err.contains(&format!("`code` cannot be both `lines` and `{name}`")),
                "with {other}, got: {err}"
            );
        }
    }

    #[test]
    fn a_struct_with_every_field_skipped_is_refused() {
        let err = refused(quote!(
            struct Theme {
                #[story_arg(skip)]
                version: u32,
            }
        ));
        assert!(err.contains("no field with a control"), "got: {err}");
    }

    #[test]
    fn a_static_str_is_told_from_other_references() {
        let cases: [(Type, bool); 6] = [
            (syn::parse_quote!(&'static str), true),
            (syn::parse_quote!(&'static mut str), false),
            (syn::parse_quote!(&'a str), false),
            (syn::parse_quote!(&'static String), false),
            (syn::parse_quote!(String), false),
            (syn::parse_quote!((&'static str)), true),
        ];
        for (ty, expected) in cases {
            assert_eq!(is_static_str(&ty), expected, "{}", type_label(&ty));
        }
    }

    // How a `$t:ty` from `macro_rules!` arrives.
    #[test]
    fn a_static_str_in_an_undelimited_group_is_a_static_str() {
        let ty = Type::Group(syn::TypeGroup {
            attrs: Vec::new(),
            group_token: syn::token::Group::default(),
            elem: Box::new(syn::parse_quote!(&'static str)),
        });
        assert!(is_static_str(&ty));
    }

    #[test]
    fn a_blank_doc_comment_is_no_description() {
        assert_eq!(doc_text(&[syn::parse_quote!(#[doc = "  "])]), None);
    }

    #[test]
    fn a_parameter_that_is_a_pattern_is_rejected() {
        let arg = story_arg(&syn::parse_quote!((a, b): (bool, bool)), &HashMap::new());
        assert!(
            arg.is_err(),
            "a tuple pattern has no one name for its control"
        );
    }

    #[test]
    fn name_on_a_named_field_is_refused() {
        for (kind, input) in [
            (
                "struct field",
                quote!(
                    struct Tab {
                        #[story_arg(name = "title")]
                        label: String,
                    }
                ),
            ),
            (
                "enum struct variant field",
                quote!(
                    enum Code {
                        Custom {
                            #[story_arg(name = "title")]
                            label: String,
                        },
                    }
                ),
            ),
        ] {
            let err = refused(input);
            assert!(err.contains("tuple variant"), "{kind}: got: {err}");
        }
    }

    #[test]
    fn a_blank_field_name_is_refused() {
        let err = refused(quote!(
            enum Code {
                Text(#[story_arg(name = "  ")] String),
            }
        ));
        assert!(err.contains("blank"), "got: {err}");
    }

    #[test]
    fn a_duplicate_field_name_is_refused() {
        let err = refused(quote!(
            enum Code {
                Text(#[story_arg(name = "a", name = "b")] String),
            }
        ));
        assert!(err.contains("`name` is given twice"), "got: {err}");
    }

    #[test]
    fn field_name_with_skip_is_refused_in_either_order() {
        for (order, attr) in [
            ("name then skip", quote!(name = "code", skip)),
            ("skip then name", quote!(skip, name = "code")),
        ] {
            let err = refused(quote!(
                enum Code {
                    Text(#[story_arg(#attr)] String),
                }
            ));
            assert!(
                err.contains("cannot be both `skip` and `name`"),
                "{order}: got: {err}"
            );
        }
    }

    #[test]
    fn fields_with_wrong_shape_or_arity_is_refused() {
        let params = quote!(tabs: Vec<(&'static str, f64)>);
        for (case, attr) in [
            ("one element", quote!(tabs(fields = ("only",)))),
            ("three elements", quote!(tabs(fields = ("a", "b", "c")))),
            ("non-tuple", quote!(tabs(fields = "a"))),
        ] {
            let err = refused_story(attr, &params);
            assert!(err.contains("two"), "{case}: got: {err}");
        }
    }

    #[test]
    fn fields_with_non_string_element_is_refused() {
        let params = quote!(tabs: Vec<(&'static str, f64)>);
        let err = refused_story(quote!(tabs(fields = ("a", 1))), &params);
        assert!(err.contains("string literal"), "got: {err}");
    }

    #[test]
    fn fields_with_blank_name_is_refused() {
        let params = quote!(tabs: Vec<(&'static str, f64)>);
        let err = refused_story(quote!(tabs(fields = ("a", "  "))), &params);
        assert!(err.contains("blank"), "got: {err}");
    }

    #[test]
    fn empty_story_arg_list_is_refused() {
        let params = quote!(tabs: Vec<(&'static str, f64)>);
        let err = refused_story(quote!(tabs()), &params);
        assert!(err.contains("at least one entry"), "got: {err}");
    }

    #[test]
    fn duplicate_story_arg_options_are_refused() {
        let params = quote!(tabs: Vec<(&'static str, f64)>);
        for (opt, attr) in [
            (
                "fields",
                quote!(tabs(fields = ("a", "b"), fields = ("c", "d"))),
            ),
            ("default", quote!(tabs(default = vec![], default = vec![]))),
            ("seed", quote!(tabs(seed = ("a", 1.0), seed = ("b", 2.0)))),
        ] {
            let err = refused_story(attr, &params);
            assert!(
                err.contains(&format!("`{opt}` is given twice")),
                "{opt}: got: {err}"
            );
        }
    }

    #[test]
    fn duplicate_story_arg_entry_is_refused_in_either_order() {
        let params = quote!(tabs: Vec<(&'static str, f64)>);
        for (order, attr) in [
            (
                "value then list",
                quote!(tabs = vec![], tabs(fields = ("a", "b"))),
            ),
            (
                "list then value",
                quote!(tabs(fields = ("a", "b")), tabs = vec![]),
            ),
        ] {
            let err = refused_story(attr, &params);
            assert!(err.contains("`tabs` is given twice"), "{order}: got: {err}");
        }
    }

    #[test]
    fn unknown_story_arg_option_is_refused() {
        let params = quote!(tabs: Vec<(&'static str, f64)>);
        let err = refused_story(quote!(tabs(bogus = 1)), &params);
        assert!(err.contains("bogus"), "got: {err}");
    }

    #[test]
    fn story_name_as_option_list_is_refused() {
        let params = quote!(tabs: Vec<(&'static str, f64)>);
        let err = refused_story(quote!(name(default = "x")), &params);
        assert!(err.contains("name"), "got: {err}");
    }

    #[test]
    fn unknown_parameter_as_option_list_is_refused() {
        let params = quote!(tabs: Vec<(&'static str, f64)>);
        let err = refused_story(quote!(other(fields = ("a", "b"))), &params);
        assert!(err.contains("not a parameter"), "got: {err}");
    }
}
