use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{
    Data, DeriveInput, Expr, Fields, Lit, LitInt, Type,
    parse_macro_input,
    punctuated::Punctuated,
    Token,
};

/// Derives `HasVertexLayout` for a struct.
///
/// Fields annotated with `#[location(N)]` are included as vertex attributes.
/// Format is inferred from the Rust type (`f32`, `[f32; 3]`, `u32`, etc.).
/// Stride is `size_of::<Self>()` and offsets use `offset_of!`.
///
/// Struct-level `#[vertex_binding(N)]` or `#[vertex_binding(N, Instance)]` sets
/// the binding index and input rate (default: binding 0, Vertex rate).
///
/// The struct must be `#[repr(C)]` for offsets to be well-defined.
#[proc_macro_derive(VertexInput, attributes(location, vertex_binding))]
pub fn derive_vertex_input(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_vertex_input(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_vertex_input(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let name = &input.ident;

    let graphics = find_graphics_path();
    let (binding_idx, rate_tokens) = parse_vertex_binding_attr(&input.attrs, &graphics);

    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new_spanned(name, "VertexInput only supports structs"));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new_spanned(name, "VertexInput only supports structs with named fields"));
    };

    let mut attribute_entries: Vec<TokenStream2> = Vec::new();

    for field in &fields.named {
        let location = field.attrs.iter().find_map(|attr| {
            if attr.path().is_ident("location") {
                let lit: LitInt = attr.parse_args().ok()?;
                lit.base10_parse::<u32>().ok()
            } else {
                None
            }
        });

        let Some(location) = location else { continue };

        // Named fields always carry an ident.
        let Some(field_name) = field.ident.as_ref() else { continue };
        let format = type_to_format(&field.ty, &graphics).ok_or_else(|| {
            syn::Error::new_spanned(&field.ty, format!(
                "VertexInput: unsupported type for field `{field_name}`. \
                 Supported: f32, u32, i32, [f32/u32/i32; 2..=4]"
            ))
        })?;

        attribute_entries.push(quote! {
            .attribute(
                #location,
                #binding_idx,
                #format,
                ::std::mem::offset_of!(#name, #field_name) as u32,
            )
        });
    }

    let stride = quote! { ::std::mem::size_of::<#name>() as u32 };

    Ok(quote! {
        impl #graphics::prelude::HasVertexLayout for #name {
            fn vertex_layout() -> #graphics::prelude::VertexLayout {
                #graphics::prelude::VertexLayout::builder()
                    .binding(#binding_idx, #stride, #rate_tokens)
                    #(#attribute_entries)*
                    .build()
            }
        }
    })
}

/// Finds the path to the `gpu` crate in the consuming crate's dependency
/// tree. Checks for a direct `gpu` dep first, then falls back to
/// `rvulk::gpu` (since `rvulk` re-exports `gpu`).
fn find_graphics_path() -> TokenStream2 {
    use proc_macro_crate::{FoundCrate, crate_name};

    match crate_name("gpu") {
        Ok(FoundCrate::Itself) => quote! { crate },
        Ok(FoundCrate::Name(name)) => {
            let ident = syn::Ident::new(&name, proc_macro2::Span::call_site());
            quote! { ::#ident }
        }
        Err(_) => {
            // `gpu` is not a direct dep — try `rvulk`, which re-exports it
            if let Ok(FoundCrate::Name(name)) = crate_name("rvulk") {
                let ident = syn::Ident::new(&name, proc_macro2::Span::call_site());
                quote! { ::#ident::gpu }
            } else { quote! { ::gpu } }
        }
    }
}

fn parse_vertex_binding_attr(attrs: &[syn::Attribute], graphics: &TokenStream2) -> (u32, TokenStream2) {
    for attr in attrs {
        if !attr.path().is_ident("vertex_binding") {
            continue;
        }

        let Ok(args) = attr.parse_args_with(
            Punctuated::<Expr, Token![,]>::parse_terminated
        ) else {
            continue;
        };

        let mut args = args.iter();

        let binding = args.next()
            .and_then(|e| if let Expr::Lit(el) = e { Some(&el.lit) } else { None })
            .and_then(|l| if let Lit::Int(li) = l { li.base10_parse().ok() } else { None })
            .unwrap_or(0u32);

        let rate = args.next()
            .and_then(|e| if let Expr::Path(ep) = e { Some(&ep.path) } else { None })
            .filter(|p| p.is_ident("Instance")).map_or_else(|| quote! { #graphics::prelude::VertexInputRate::Vertex }, |_| quote! { #graphics::prelude::VertexInputRate::Instance });

        return (binding, rate);
    }
    (0, quote! { #graphics::prelude::VertexInputRate::Vertex })
}

fn type_to_format(ty: &Type, graphics: &TokenStream2) -> Option<TokenStream2> {
    match ty {
        Type::Path(tp) if tp.qself.is_none() => {
            match tp.path.get_ident().map(std::string::ToString::to_string).as_deref() {
                Some("f32") => Some(quote! { #graphics::prelude::VertexFormat::Float }),
                Some("u32") => Some(quote! { #graphics::prelude::VertexFormat::Uint }),
                Some("i32") => Some(quote! { #graphics::prelude::VertexFormat::Int }),
                _ => None,
            }
        }
        Type::Array(ta) => {
            let scalar = type_to_scalar(&ta.elem)?;
            let len = match &ta.len {
                Expr::Lit(el) => match &el.lit {
                    Lit::Int(li) => li.base10_parse::<usize>().ok()?,
                    _ => return None,
                },
                _ => return None,
            };
            Some(match (scalar, len) {
                ("f32", 2) => quote! { #graphics::prelude::VertexFormat::Vec2 },
                ("f32", 3) => quote! { #graphics::prelude::VertexFormat::Vec3 },
                ("f32", 4) => quote! { #graphics::prelude::VertexFormat::Vec4 },
                ("u32", 2) => quote! { #graphics::prelude::VertexFormat::UVec2 },
                ("u32", 3) => quote! { #graphics::prelude::VertexFormat::UVec3 },
                ("u32", 4) => quote! { #graphics::prelude::VertexFormat::UVec4 },
                ("i32", 2) => quote! { #graphics::prelude::VertexFormat::IVec2 },
                ("i32", 3) => quote! { #graphics::prelude::VertexFormat::IVec3 },
                ("i32", 4) => quote! { #graphics::prelude::VertexFormat::IVec4 },
                _ => return None,
            })
        }
        _ => None,
    }
}

fn type_to_scalar(ty: &Type) -> Option<&'static str> {
    match ty {
        Type::Path(tp) if tp.qself.is_none() => {
            match tp.path.get_ident().map(std::string::ToString::to_string).as_deref() {
                Some("f32") => Some("f32"),
                Some("u32") => Some("u32"),
                Some("i32") => Some("i32"),
                _ => None,
            }
        }
        _ => None,
    }
}
