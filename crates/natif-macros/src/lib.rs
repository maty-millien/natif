mod env;
mod texts;

use proc_macro::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Error, FnArg, Ident, ItemFn, LitStr, Pat, Result, Token, Type, parse_macro_input};

mod keyword {
    syn::custom_keyword!(protected);
}

struct Address {
    path: LitStr,
    protected: Option<keyword::protected>,
}

impl Parse for Address {
    fn parse(input: ParseStream) -> Result<Self> {
        let path = input.parse()?;
        let comma: Option<Token![,]> = input.parse()?;
        let protected = comma.map(|_| input.parse()).transpose()?;
        Ok(Self { path, protected })
    }
}

#[proc_macro]
pub fn env_value(name: TokenStream) -> TokenStream {
    let name = parse_macro_input!(name as LitStr);
    env::value(&name)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

#[proc_macro]
pub fn texts(folder: TokenStream) -> TokenStream {
    let folder = parse_macro_input!(folder as texts::Folder);
    texts::module(folder)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

#[proc_macro_attribute]
pub fn page(address: TokenStream, function: TokenStream) -> TokenStream {
    let address = parse_macro_input!(address as Address);
    let function = parse_macro_input!(function as ItemFn);
    expand(address, function)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand(
    Address { path, protected }: Address,
    mut function: ItemFn,
) -> Result<proc_macro2::TokenStream> {
    let protected = protected.map(|_| quote!(.protected()));
    let inputs = function.sig.inputs.iter().map(argument);
    let arguments = inputs.collect::<Result<Vec<_>>>()?;
    let address = path.value();
    let (base, query) = address.split_once('?').unwrap_or((&address, ""));
    let mut names: Vec<&str> = base.split('/').filter_map(name).collect();
    let (in_path, in_query) = arguments.split_at(names.len().min(arguments.len()));
    let fields = query.split('&').filter(|field| !field.is_empty());
    let fields = fields.map(|field| {
        let (key, value) = field.split_once('=')?;
        Some((key, name(value)?))
    });
    let fields: Option<(Vec<&str>, Vec<&str>)> = fields.collect();
    let (keys, values) = fields.unwrap_or_default();
    names.extend(values);
    let expected = arguments.iter().map(|(name, _)| name.to_string());
    if !address.starts_with('/') || !expected.eq(names) {
        let message = "the address must start with / and contain the arguments of the page, in the same order, like /recipes/{id} or /search?q={text}";
        return Err(Error::new(path.span(), message));
    }
    let in_path = in_path.iter().map(|(name, _)| name);
    let texts = in_query
        .iter()
        .map(|(name, is_optional)| match is_optional {
            true => quote!(#name.as_ref().map(::std::string::ToString::to_string)),
            false => quote!(Some(#name.to_string())),
        });
    let parsed = arguments.iter().enumerate();
    let parsed = parsed.map(|(index, (_, is_optional))| match is_optional {
        true => quote!(values[#index].as_ref().and_then(|value| value.parse().ok())),
        false => quote!(values[#index].as_ref()?.parse().ok()?),
    });
    let names = arguments.iter().map(|(name, _)| name);

    let visibility = std::mem::replace(&mut function.vis, syn::Visibility::Inherited);
    let name = std::mem::replace(
        &mut function.sig.ident,
        Ident::new("page_view", path.span()),
    );
    let inputs = &function.sig.inputs;
    Ok(quote! {
        #visibility fn #name(#inputs) -> ::natif::Page {
            #function
            ::natif::Page::new(
                format!(#base #(, #in_path = ::natif::encode(&#in_path))*),
                &[#((#keys, #texts)),*],
                move || page_view(#(::core::clone::Clone::clone(&#names)),*),
            )#protected
        }

        ::natif::submit! {
            ::natif::Route {
                path: #path,
                open: |values| Some(#name(#(#parsed),*)),
            }
        }
    })
}

fn name(part: &str) -> Option<&str> {
    part.strip_prefix('{')?.strip_suffix('}')
}

fn argument(input: &FnArg) -> Result<(Ident, bool)> {
    if let FnArg::Typed(input) = input
        && let Pat::Ident(pattern) = &*input.pat
    {
        let is_optional = matches!(&*input.ty, Type::Path(kind)
            if kind.path.segments.last().is_some_and(|last| last.ident == "Option"));
        return Ok((pattern.ident.clone(), is_optional));
    }
    Err(Error::new_spanned(
        input,
        "a page only takes simple arguments",
    ))
}
