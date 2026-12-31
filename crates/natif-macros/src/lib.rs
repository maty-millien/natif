use proc_macro::TokenStream;
use quote::quote;
use syn::{Error, FnArg, Ident, ItemFn, LitStr, Pat, Result, parse_macro_input};

#[proc_macro_attribute]
pub fn page(path: TokenStream, function: TokenStream) -> TokenStream {
    let path = parse_macro_input!(path as LitStr);
    let function = parse_macro_input!(function as ItemFn);
    expand(path, function)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand(path: LitStr, mut function: ItemFn) -> Result<proc_macro2::TokenStream> {
    let arguments = function
        .sig
        .inputs
        .iter()
        .map(argument)
        .collect::<Result<Vec<_>>>()?;
    let address = path.value();
    let names: Vec<&str> = address
        .split('/')
        .filter_map(|part| part.strip_prefix('{')?.strip_suffix('}'))
        .collect();
    if !address.starts_with('/') || !arguments.iter().map(Ident::to_string).eq(names) {
        let message = "the address must start with / and contain the arguments of the page, in the same order, like /recipes/{id}";
        return Err(Error::new(path.span(), message));
    }

    let visibility = std::mem::replace(&mut function.vis, syn::Visibility::Inherited);
    let name = std::mem::replace(
        &mut function.sig.ident,
        Ident::new("page_view", path.span()),
    );
    let inputs = &function.sig.inputs;
    let indexes = 0..arguments.len();
    Ok(quote! {
        #visibility fn #name(#inputs) -> ::natif::Page {
            #function
            ::natif::Page::new(
                format!(#path #(, #arguments = ::natif::encode(&#arguments))*),
                move || page_view(#(::core::clone::Clone::clone(&#arguments)),*),
            )
        }

        ::natif::submit! {
            ::natif::Route {
                path: #path,
                open: |values| Some(#name(#(values[#indexes].parse().ok()?),*)),
            }
        }
    })
}

fn argument(input: &FnArg) -> Result<Ident> {
    if let FnArg::Typed(input) = input
        && let Pat::Ident(pattern) = &*input.pat
    {
        return Ok(pattern.ident.clone());
    }
    Err(Error::new_spanned(
        input,
        "a page only takes simple arguments",
    ))
}
