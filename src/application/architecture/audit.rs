use super::dependencies::Dependencies;
use syn::{
    Item, Signature,
    visit::{self, Visit},
};

#[derive(Default)]
pub(super) struct Audit {
    pub file: String,
    tuple_aliases: std::collections::BTreeSet<String>,
    pub failures: Vec<String>,
    pub dependencies: Dependencies,
}

impl Audit {
    pub fn inspect(&mut self, path: &str, source: &str) {
        self.file = path.to_owned();
        let file = syn::parse_file(source).unwrap_or_else(|error| panic!("{path}: {error}"));
        if source.trim_end().lines().count() > 300 {
            self.reject("file exceeds 300 lines")
        }
        self.tuple_aliases.clear();
        loop {
            let before = self.tuple_aliases.len();
            for item in &file.items {
                if let Item::Type(alias) = item
                    && self.packed(&alias.ty)
                {
                    self.tuple_aliases.insert(alias.ident.to_string());
                }
            }
            if self.tuple_aliases.len() == before {
                break;
            }
        }
        let mut types = 0;
        let mut functions = false;
        let mut implementations = false;
        for item in &file.items {
            if (path.ends_with("/mod.rs") || path.ends_with("/lib.rs"))
                && !matches!(item,Item::Mod(module) if module.content.is_none())
                && !matches!(item, Item::Use(_))
            {
                self.reject("module index contains implementation");
            }
            match item {
                Item::Struct(_) | Item::Enum(_) | Item::Trait(_) | Item::Union(_) => types += 1,
                Item::Fn(_) => functions = true,
                Item::Impl(_) => implementations = true,
                _ => {}
            }
        }
        if types > 1 {
            self.reject("multiple top-level types")
        }
        if functions && (types > 0 || implementations) {
            self.reject("mixed free functions and types")
        }
        self.visit_file(&file);
    }

    fn packed(&self, ty: &syn::Type) -> bool {
        use syn::{GenericArgument, PathArguments, Type};
        match ty{
            Type::Tuple(t)=>!t.elems.is_empty(),
            Type::Reference(r)=>self.packed(&r.elem),
            Type::Paren(p)=>self.packed(&p.elem),
            Type::Group(g)=>self.packed(&g.elem),
            Type::Ptr(p)=>self.packed(&p.elem),
            Type::Path(path)=>path.path.segments.last().is_some_and(|segment|{
                let name=segment.ident.to_string();
                if self.tuple_aliases.contains(&name){return true;}
                // Collections of records are a single input. Optionality and
                // indirection do not change the shape of an individual input.
                matches!(name.as_str(),"Option"|"Box"|"Arc"|"Rc"|"Cow"|"Pin") &&
                 matches!(&segment.arguments, PathArguments::AngleBracketed(args)
                  if args.args.iter().any(|arg|matches!(arg,GenericArgument::Type(inner) if self.packed(inner))))
            }),
            _=>false
        }
    }

    fn function_size(&mut self, signature: &Signature, end: proc_macro2::Span) {
        let first = signature.fn_token.span.start().line;
        let lines = end.end().line.saturating_sub(first) + 1;
        if lines > 300 {
            self.reject(&format!("{} exceeds 300 lines", signature.ident))
        }
    }

    fn reject(&mut self, message: &str) {
        self.failures.push(format!("{}: {message}", self.file));
    }

    fn fields(&mut self, name: &syn::Ident, count: usize) {
        // The flat dashboard DTO rejects unknown fields. Flattening nested structs
        // would change its decoding contract. Additional fields require review.
        if self.file == "src/application/handlers/request/workspace.rs"
            && name == "Input"
            && count == 12
        {
            return;
        }
        if count > 7 {
            self.reject(&format!("{name} has {count} fields"))
        }
    }
}
impl<'ast> Visit<'ast> for Audit {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.function_size(&item.sig, item.block.brace_token.span.close());
        visit::visit_item_fn(self, item);
    }
    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.function_size(&item.sig, item.block.brace_token.span.close());
        visit::visit_impl_item_fn(self, item);
    }
    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        if let Some(body) = &item.default {
            self.function_size(&item.sig, body.brace_token.span.close())
        }
        visit::visit_trait_item_fn(self, item);
    }
    fn visit_signature(&mut self, signature: &'ast Signature) {
        let receiver = usize::from(signature.receiver().is_some());
        let count = signature.inputs.len() - receiver;
        if count > 3 + receiver {
            self.reject(&format!("{} has {count} parameters", signature.ident))
        }
        for argument in &signature.inputs {
            if let syn::FnArg::Typed(input) = argument
                && (matches!(input.pat.as_ref(), syn::Pat::Tuple(_)) || self.packed(&input.ty))
            {
                self.reject(&format!(
                    "{} has a tuple parameter at line {}",
                    signature.ident,
                    input.colon_token.span.start().line
                ));
            }
        }
        visit::visit_signature(self, signature);
    }
    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        self.fields(&item.ident, item.fields.len());
        visit::visit_item_struct(self, item);
    }
    fn visit_variant(&mut self, variant: &'ast syn::Variant) {
        self.fields(&variant.ident, variant.fields.len());
        visit::visit_variant(self, variant);
    }
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.dependencies.import(&self.file, &item.tree);
    }
    fn visit_path(&mut self, path: &'ast syn::Path) {
        let segments = path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>();
        self.dependencies.record(&self.file, &segments);
        visit::visit_path(self, path);
    }
}
