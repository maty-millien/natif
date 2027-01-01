use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::{env, fs};

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Error, Ident, LitStr, Result, Token};
use toml::{Table, Value};

mod keyword {
    syn::custom_keyword!(default);
}

const FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];
const COUNT: &str = "count";

pub struct Folder {
    path: LitStr,
    default: LitStr,
}

impl Parse for Folder {
    fn parse(input: ParseStream) -> Result<Self> {
        let path = input.parse()?;
        input.parse::<Token![,]>()?;
        input.parse::<keyword::default>()?;
        input.parse::<Token![=]>()?;
        let default = input.parse()?;
        Ok(Self { path, default })
    }
}

struct Language {
    name: String,
    file: String,
    path: String,
    texts: BTreeMap<String, Text>,
    words: BTreeMap<String, String>,
}

struct Text {
    choice: Option<String>,
    forms: BTreeMap<String, Pieces>,
}

struct Pieces {
    format: String,
    names: Vec<String>,
}

impl Text {
    fn arguments(&self) -> Vec<&str> {
        let other = self.forms.get("other").into_iter();
        let forms = other.chain(self.forms.values());
        let names = forms.flat_map(|form| form.names.iter().map(String::as_str));
        let mut seen = BTreeSet::new();
        let all = self.choice.as_deref().into_iter().chain(names);
        all.filter(|name| seen.insert(*name)).collect()
    }
}

pub fn module(Folder { path, default }: Folder) -> Result<TokenStream> {
    let fail = |message: String| Error::new(path.span(), message);
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let folder = path.value();
    let files = fs::read_dir(root.join(&folder))
        .map_err(|error| fail(format!("the folder {folder} cannot be read: {error}")))?;
    let mut languages = vec![];
    for file in files.flatten() {
        let file = file.path();
        if file
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            languages.push(Language::read(&folder, &file).map_err(fail)?);
        }
    }
    languages.sort_by(|a, b| a.name.cmp(&b.name));
    let base = languages
        .iter()
        .find(|language| language.name == default.value());
    let base = base.ok_or_else(|| fail(format!("{folder}/{}.toml is missing", default.value())))?;
    let problems: Vec<String> = languages
        .iter()
        .flat_map(|language| language.differences(base))
        .collect();
    if !problems.is_empty() {
        return Err(fail(problems.join("\n")));
    }

    let functions = base
        .texts
        .iter()
        .map(|(key, text)| function(key, text, &languages));
    let functions = functions
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(fail)?;
    let words = languages.iter().flat_map(|language| {
        let name = &language.name;
        language.words.iter().map(move |(word, text)| {
            let word = identifier(word)?;
            Ok(quote!((#name, ::natif::words::#word.name, #text)))
        })
    });
    let words = words
        .collect::<std::result::Result<Vec<_>, String>>()
        .map_err(fail)?;
    let module = folder.rsplit('/').next().unwrap_or_default();
    let module = identifier(module).map_err(fail)?;
    let names = languages.iter().map(|language| &language.name);
    let paths = languages.iter().map(|language| &language.path);
    Ok(quote! {
        #[allow(dead_code)]
        pub mod #module {
            const LANGUAGES: &[&str] = &[#(#names),*];
            const DEFAULT: &str = #default;
            #(const _: &[u8] = ::core::include_bytes!(#paths);)*

            ::natif::submit! {
                ::natif::Texts {
                    languages: LANGUAGES,
                    default: DEFAULT,
                    words: &[#(#words),*],
                }
            }

            #(#functions)*
        }
    })
}

impl Language {
    fn read(folder: &str, path: &std::path::Path) -> std::result::Result<Self, String> {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let file = format!("{folder}/{name}.toml");
        let text = fs::read_to_string(path).map_err(|error| format!("{file}: {error}"))?;
        let table: Table = text.parse().map_err(|error| format!("{file}: {error}"))?;
        let (mut texts, mut words) = (BTreeMap::new(), BTreeMap::new());
        for (key, value) in table {
            let place = |problem: String| format!("{file}: {key} {problem}");
            match value {
                Value::Table(table) if key == "natif" => {
                    for (word, text) in table {
                        let text = text
                            .as_str()
                            .ok_or(format!("{file}: {word} must be a text"))?;
                        words.insert(word, text.into());
                    }
                }
                value => {
                    let text = read_text(value).map_err(place)?;
                    texts.insert(key, text);
                }
            }
        }
        Ok(Self {
            name: name.into(),
            file,
            path: path.to_string_lossy().into(),
            texts,
            words,
        })
    }

    fn differences(&self, base: &Self) -> Vec<String> {
        let (file, known) = (&self.file, &base.file);
        let mut problems = vec![];
        for (key, expected) in &base.texts {
            let Some(text) = self.texts.get(key) else {
                problems.push(format!("{file}: {key} is missing"));
                continue;
            };
            let sorted = |text: &Text| text.arguments().into_iter().map(String::from).collect();
            let (own, wanted): (BTreeSet<String>, BTreeSet<String>) =
                (sorted(text), sorted(expected));
            if own != wanted || text.choice != expected.choice {
                let list = |names: BTreeSet<String>| {
                    let names: Vec<_> = names.iter().map(|name| format!("{{{name}}}")).collect();
                    if names.is_empty() {
                        "nothing".into()
                    } else {
                        names.join(", ")
                    }
                };
                let (own, wanted) = (list(own), list(wanted));
                problems.push(format!(
                    "{file}: {key} uses {own}, but {known} uses {wanted}"
                ));
            }
        }
        let extra = self
            .texts
            .keys()
            .filter(|key| !base.texts.contains_key(*key));
        problems.extend(extra.map(|key| format!("{file}: {key} is not in {known}")));
        problems
    }
}

fn read_text(value: Value) -> std::result::Result<Text, String> {
    let mut table = match value {
        Value::String(text) => {
            let forms = [("other".to_string(), pieces(&text)?)].into();
            return Ok(Text {
                choice: None,
                forms,
            });
        }
        Value::Table(table) => table,
        _ => return Err("must be a text or a table".into()),
    };
    let by = table.remove("by");
    let choice = match &by {
        Some(by) => by.as_str().ok_or("needs a text after by")?,
        None => COUNT,
    };
    let mut forms = BTreeMap::new();
    for (form, text) in &table {
        if by.is_none() && !FORMS.contains(&form.as_str()) {
            let known = FORMS.join(", ");
            return Err(format!(
                "has an unknown form, {form}. The forms are {known}"
            ));
        }
        let text = text.as_str().ok_or(format!("needs a text after {form}"))?;
        forms.insert(form.clone(), pieces(text)?);
    }
    if !forms.contains_key("other") {
        return Err("needs the form other".into());
    }
    Ok(Text {
        choice: Some(choice.into()),
        forms,
    })
}

fn pieces(text: &str) -> std::result::Result<Pieces, String> {
    let (mut format, mut names, mut rest) = (String::new(), vec![], text);
    while let Some(start) = rest.find(['{', '}']) {
        let (before, after) = rest.split_at(start);
        format += before;
        if after.starts_with("{{") || after.starts_with("}}") {
            format += &after[..2];
            rest = &after[2..];
            continue;
        }
        let end = after.find('}').filter(|end| *end > 0);
        let end = end.ok_or("has a brace alone. Write {{ or }} to show one")?;
        let name = &after[1..end];
        identifier(name)?;
        let index = names.iter().position(|known| known == name);
        let index = index.unwrap_or_else(|| {
            names.push(name.to_string());
            names.len() - 1
        });
        format += &format!("{{{index}}}");
        rest = &after[end + 1..];
    }
    format += rest;
    Ok(Pieces { format, names })
}

fn identifier(name: &str) -> std::result::Result<Ident, String> {
    let ident = syn::parse_str::<Ident>(name);
    let raw = || syn::parse_str::<Ident>(&format!("r#{name}"));
    let ident = ident.or_else(|_| raw());
    let mut ident = ident.map_err(|_| {
        format!("{name:?} cannot be a name. Use letters, digits and _, and start with a letter")
    })?;
    ident.set_span(Span::call_site());
    Ok(ident)
}

fn function(
    key: &str,
    text: &Text,
    languages: &[Language],
) -> std::result::Result<TokenStream, String> {
    let name = identifier(key)?;
    let is_count = |argument: &str| argument == COUNT && text.choice.as_deref() == Some(COUNT);
    let arguments = text.arguments().into_iter().map(|argument| {
        let name = identifier(argument)?;
        Ok(match is_count(argument) {
            true => quote!(#name: impl ::natif::Numeric),
            false => quote!(#name: impl ::core::fmt::Display),
        })
    });
    let arguments = arguments.collect::<std::result::Result<Vec<_>, String>>()?;
    let written = |pieces: &Pieces| {
        let format = &pieces.format;
        let values = pieces.names.iter().map(|argument| {
            let name = identifier(argument)?;
            Ok(match is_count(argument) {
                true => quote!(::natif::number(#name)),
                false => quote!(#name),
            })
        });
        let values = values.collect::<std::result::Result<Vec<_>, String>>()?;
        Ok::<_, String>(quote!(::std::format!(#format, #(#values),*)))
    };
    let mut arms = vec![];
    for language in languages {
        let text = &language.texts[key];
        let other = written(&text.forms["other"])?;
        let mut body = other.clone();
        if let Some(choice) = &text.choice {
            let choice = identifier(choice)?;
            let forms = text.forms.iter().filter(|(form, _)| *form != "other");
            let forms = forms.map(|(form, pieces)| {
                let written = written(pieces)?;
                Ok(quote!(#form => #written,))
            });
            let forms = forms.collect::<std::result::Result<Vec<_>, String>>()?;
            let chosen = match is_count(&choice.to_string()) {
                true if text.forms.contains_key("zero") => quote! {
                    match ::natif::Numeric::to_f64(#choice) {
                        0.0 => ::std::string::String::from("zero"),
                        _ => ::natif::plural(#choice),
                    }
                },
                true => quote!(::natif::plural(#choice)),
                false => quote!(::std::string::ToString::to_string(&#choice)),
            };
            body = quote! {
                match #chosen.as_str() {
                    #(#forms)*
                    _ => #other,
                }
            };
        }
        let name = &language.name;
        arms.push(quote!(#name => #body,));
    }
    Ok(quote! {
        pub fn #name(#(#arguments),*) -> ::std::string::String {
            match ::natif::language_among(LANGUAGES, DEFAULT) {
                #(#arms)*
                _ => ::core::unreachable!(),
            }
        }
    })
}
