mod env;
mod texts;

use proc_macro::TokenStream;
use quote::{quote, quote_spanned};
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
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
        let path = input.parse().map_err(|error| {
            Error::new(error.span(), "a page needs an address: #[page(\"/home\")]")
        })?;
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

struct Argument {
    name: Ident,
    kind: Type,
    is_optional: bool,
}

fn expand(
    Address { path, protected }: Address,
    mut function: ItemFn,
) -> Result<proc_macro2::TokenStream> {
    let protected = protected.map(|_| quote!(.protected()));
    let inputs = function.sig.inputs.iter().map(argument);
    let arguments = inputs.collect::<Result<Vec<_>>>()?;
    let address = path.value();
    let fail = |message: String| Error::new(path.span(), message);
    if !address.starts_with('/') {
        return Err(fail(format!(
            "the address must start with /: \"/{address}\""
        )));
    }
    let (base, query) = address.split_once('?').unwrap_or((&address, ""));
    let mut names: Vec<&str> = base.split('/').filter_map(name).collect();
    let (in_path, in_query) = arguments.split_at(names.len().min(arguments.len()));
    let mut keys = vec![];
    for field in query.split('&').filter(|field| !field.is_empty()) {
        let field = field
            .split_once('=')
            .and_then(|(key, value)| Some((key, name(value)?)));
        let (key, value) = field.ok_or_else(|| {
            fail("after ?, write each value like tab={tab}, with & between them".into())
        })?;
        keys.push(key);
        names.push(value);
    }
    for argument in &arguments {
        let name = argument.name.to_string();
        if !names.contains(&name.as_str()) {
            let message = format!(
                "{name} is not in the address: add /{{{name}}} or ?{name}={{{name}}} to {address:?}"
            );
            return Err(Error::new(argument.name.span(), message));
        }
    }
    let is_known = |name: &str| arguments.iter().any(|argument| argument.name == name);
    if let Some(name) = names.iter().find(|name| !is_known(name)) {
        return Err(fail(format!(
            "{{{name}}} needs an argument of the function, such as {name}: String"
        )));
    }
    if !arguments
        .iter()
        .map(|argument| argument.name.to_string())
        .eq(names.iter().copied())
    {
        let order = names.join(", ");
        return Err(fail(format!(
            "write the arguments of the function in the order of the address: {order}"
        )));
    }
    let in_path_names = in_path.iter().map(|argument| &argument.name);
    let in_path_texts = in_path.iter().map(|Argument { name, kind, .. }| {
        quote_spanned!(kind.span()=> ::natif::PageValue::write(&#name))
    });
    let texts = in_query.iter().map(|argument| {
        let Argument { name, kind, is_optional } = argument;
        match is_optional {
            true => quote_spanned!(kind.span()=> #name.as_ref().map(::natif::PageValue::write)),
            false => quote_spanned!(kind.span()=> ::core::option::Option::Some(::natif::PageValue::write(&#name))),
        }
    });
    let parsed = arguments.iter().enumerate().map(|(index, argument)| {
        let Argument {
            kind, is_optional, ..
        } = argument;
        let read = quote_spanned!(kind.span()=> ::natif::PageValue::read);
        match is_optional {
            true => quote!(values[#index].as_ref().and_then(|value| #read(value))),
            false => quote!(#read(values[#index].as_ref()?)?),
        }
    });
    let copies = arguments.iter().map(
        |Argument {
             name,
             kind,
             is_optional,
         }| match is_optional {
            true => quote_spanned!(kind.span()=> #name.as_ref().map(::natif::PageValue::again)),
            false => quote_spanned!(kind.span()=> ::natif::PageValue::again(&#name)),
        },
    );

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
                format!(#base #(, #in_path_names = ::natif::encode(#in_path_texts))*),
                &[#((#keys, #texts)),*],
                move || page_view(#(#copies),*),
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

fn argument(input: &FnArg) -> Result<Argument> {
    let FnArg::Typed(input) = input else {
        return Err(Error::new_spanned(input, "a page cannot take self"));
    };
    let Pat::Ident(pattern) = &*input.pat else {
        return Err(Error::new_spanned(
            &input.pat,
            "give this argument one name, as in id: u64",
        ));
    };
    if let Type::Reference(_) = &*input.ty {
        let message =
            "a page keeps its arguments: use String instead of &str, or the type without &";
        return Err(Error::new_spanned(&input.ty, message));
    }
    let is_optional = matches!(&*input.ty, Type::Path(kind)
        if kind.path.segments.last().is_some_and(|last| last.ident == "Option"));
    Ok(Argument {
        name: pattern.ident.clone(),
        kind: (*input.ty).clone(),
        is_optional,
    })
}
