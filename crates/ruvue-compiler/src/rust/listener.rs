//! Compile a separate entry for live listeners with nested DOM activations.
//! Rust retains lexical scopes, branch joins and loop progress across each poll.
use super::Module;
use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use syn::visit_mut::VisitMut;
use syn::{Expr, FnArg, ImplItem, Item, Pat, Type};

impl Module {
    pub fn listener_source(&self) -> (Cow<'_, str>, BTreeSet<String>) {
        let mut emitting = BTreeSet::new();
        let source = &self.source;
        if (!source.contains("click") && !source.contains("dispatch_event"))
            || !self.actions.values().any(|a| a.live_event.is_some())
        {
            return (Cow::Borrowed(source), emitting);
        }
        let Ok(file) = syn::parse_file(source) else {
            return (Cow::Borrowed(source), emitting);
        };
        let mut edits = Vec::new();
        let mut helpers = Helpers::default();
        for item in &file.items {
            if let Item::Impl(i) = item
                && super::state(&i.self_ty)
                && i.trait_.is_none()
            {
                for member in &i.items {
                    if let ImplItem::Fn(f) = member
                        && helper_nodes(f).is_some()
                    {
                        helpers.methods.insert(f.sig.ident.to_string(), f.clone());
                    }
                }
            }
        }
        for item in file.items {
            let Item::Impl(i) = item else { continue };
            if !super::state(&i.self_ty) || i.trait_.is_some() {
                continue;
            }
            for member in i.items {
                let ImplItem::Fn(f) = member else { continue };
                let Some(a) = self.actions.get(&f.sig.ident.to_string()) else {
                    continue;
                };
                if a.live_event.is_none() || f.sig.receiver().is_none_or(|r| r.mutability.is_none())
                {
                    continue;
                }
                let name = f.sig.ident.to_string();
                let offset = f.block.brace_token.span.close().byte_range().end;
                let start = f
                    .to_token_stream()
                    .into_iter()
                    .next()
                    .unwrap()
                    .span()
                    .byte_range()
                    .start;
                if let Some(method) = live_method(f, self, &mut helpers) {
                    // A template-only dispatch expression cannot also be called
                    // as an ordinary method while State is mutably borrowed.
                    let begin = if helpers.live_only.contains(&name) {
                        start
                    } else {
                        offset
                    };
                    emitting.insert(name);
                    edits.push((begin..offset, method));
                }
            }
        }
        if edits.is_empty() {
            return (Cow::Borrowed(source), emitting);
        }
        for (name, output) in helpers.generated {
            let Some((offset, body)) = output else {
                continue;
            };
            // An ordinary Rust method cannot call a listener-only dispatch.
            // Replace that helper and its callers, keeping click-only helpers
            // callable outside listeners. A live entry already owns its range.
            let begin = if helpers.live_only.contains(&name) && !emitting.contains(&name) {
                helpers.methods[&name]
                    .to_token_stream()
                    .into_iter()
                    .next()
                    .unwrap()
                    .span()
                    .byte_range()
                    .start
            } else {
                offset
            };
            edits.push((begin..offset, body));
        }
        let mut output = source.clone();
        edits.sort_by_key(|e| e.0.start);
        for (range, value) in edits.into_iter().rev() {
            output.replace_range(range, &value)
        }
        (Cow::Owned(output), emitting)
    }
}
fn tasks_name(arg: &FnArg) -> Option<&syn::Ident> {
    let FnArg::Typed(p) = arg else { return None };
    let Pat::Ident(id) = p.pat.as_ref() else {
        return None;
    };
    let Type::Reference(reference) = p.ty.as_ref() else {
        return None;
    };
    let Type::Path(path) = reference.elem.as_ref() else {
        return None;
    };
    (path.path.segments.last()?.ident == "Tasks").then_some(&id.ident)
}
fn call<'a>(expr: &'a Expr, method: &str) -> Option<&'a Expr> {
    let Expr::MethodCall(c) = expr else {
        return None;
    };
    (c.method == method).then_some(&c.receiver)
}
fn unwrap(expr: &Expr) -> Option<&Expr> {
    call(expr, "unwrap").or_else(|| call(expr, "expect"))
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Event,
    Target,
    OptionalTarget,
    TargetPath,
    Document,
    Children,
    Node,
    Optional,
    List,
    Query,
    QueryAll,
}

// Lower only inherent helpers reached through self. Their typed DOM inputs
// establish provenance even when a handle has crossed a method boundary.
fn helper_nodes(f: &syn::ImplItemFn) -> Option<Vec<(syn::Ident, Origin)>> {
    let sig = &f.sig;
    if sig.receiver()?.reference.is_none()
        || sig.asyncness.is_some()
        || sig.unsafety.is_some()
        || sig.constness.is_some()
        || !sig.generics.params.is_empty()
        || sig.inputs.iter().filter_map(tasks_name).count() > 1
    {
        return None;
    }
    let mut nodes = Vec::new();
    for a in sig.inputs.iter().skip(1) {
        let FnArg::Typed(t) = a else { return None };
        let ty = match &*t.ty {
            Type::Reference(r) => &*r.elem,
            ty => ty,
        };
        if let Type::Path(path) = ty
            && path.qself.is_none()
            && {
                let mut ids = path.path.segments.iter().rev().map(|s| &s.ident);
                ids.next()? == "Element"
                    && ids.next().is_some_and(|i| i == "web")
                    && ids
                        .next()
                        .is_none_or(|i| i == "ruvue" || i == "ruvue_runtime")
                    && ids.next().is_none()
            }
        {
            let Pat::Ident(id) = &*t.pat else { return None };
            nodes.push((id.ident.clone(), Origin::Node));
        }
    }
    (!nodes.is_empty() || sig.inputs.iter().any(|a| tasks_name(a).is_some())).then_some(nodes)
}

#[derive(Default)]
struct Helpers {
    live_only: BTreeSet<String>,
    methods: BTreeMap<String, syn::ImplItemFn>,
    generated: BTreeMap<String, Option<(usize, String)>>,
}
impl Helpers {
    // Only the current listener's Tasks can be recovered from the frame.
    // Passing any other expression must preserve its evaluation and identity.
    fn arguments(&self, call: &syn::ExprMethodCall, tasks: &syn::Ident) -> Option<Option<usize>> {
        let f = self.methods.get(&call.method.to_string())?;
        let index = f
            .sig
            .inputs
            .iter()
            .skip(1)
            .position(|a| tasks_name(a).is_some());
        if let Some(i) = index
            && !matches!(call.args.get(i),Some(Expr::Path(p)) if p.path.is_ident(tasks))
        {
            return None;
        }
        Some(index)
    }
    fn lower(&mut self, name: &str) -> bool {
        if let Some(done) = self.generated.get(name) {
            return done.is_some();
        }
        let Some(mut f) = self.methods.get(name).cloned() else {
            return false;
        };
        self.generated.insert(name.to_owned(), None);
        let tasks = f
            .sig
            .inputs
            .iter()
            .find_map(tasks_name)
            .cloned()
            .unwrap_or_else(|| syn::parse_quote!(__rv_tasks));
        let offset = f.block.brace_token.span.close().byte_range().end;
        let mut lower = Lower {
            entry: name.to_owned(),
            nodes: helper_nodes(&f).unwrap(),
            tasks: tasks.clone(),
            enabled: true,
            changed: false,
            helpers: self,
        };
        lower.visit_block_mut(&mut f.block);
        let changed = lower.changed;
        let output=changed.then(||{
            f.sig.ident=quote::format_ident!("__rv_helper_{}",f.sig.ident);
            f.sig.asyncness=Some(Default::default());
            f.sig.inputs=f.sig.inputs.into_iter().filter(|a|tasks_name(a).is_none()).collect();
            f.sig.inputs[0]=syn::parse_quote!(__rv_frame:&mut super::ruvue_runtime::tasks::listener::Frame<Self>);
            let body=f.block;
            f.block=syn::parse_quote!({
                #[allow(unused_assignments,unused_variables)]
                let (mut __rv_state,mut #tasks)=__rv_frame.parts();
                #body
            });
            (offset,f.to_token_stream().to_string())
        });
        self.generated.insert(name.to_owned(), output);
        changed
    }
}

// Only the binding drives the generated method during a live DOM listener.
// Ordinary entry points survive unless they require listener-only dispatch.
fn live_method(mut m: syn::ImplItemFn, module: &Module, helpers: &mut Helpers) -> Option<String> {
    // A listener need not expose the scheduler to activate its DOM target.
    // The generated entry alone borrows the mounted instance's task slot.
    let explicit = m.sig.inputs.iter().find_map(tasks_name).cloned();
    let implicit = explicit.is_none();
    let tasks = explicit.unwrap_or_else(|| syn::parse_quote!(__rv_implicit_tasks));
    let nodes = m
        .sig
        .inputs
        .iter()
        .filter_map(|arg| {
            let FnArg::Typed(p) = arg else { return None };
            super::dom_type(&p.ty)?;
            let Pat::Ident(name) = &*p.pat else {
                return None;
            };
            Some((name.ident.clone(), Origin::Event))
        })
        .collect();
    let mut lower = Lower {
        entry: m.sig.ident.to_string(),
        helpers,
        tasks: tasks.clone(),
        nodes,
        changed: false,
        enabled: true,
    };
    lower.visit_block_mut(&mut m.block);
    if !lower.changed {
        return None;
    }
    let name = &m.sig.ident;
    let finish = quote::format_ident!("__rv_finish_{name}");
    m.sig.ident = quote::format_ident!("__rv_live_{name}");
    let mut capture = TokenStream::new();
    let mut borrow = TokenStream::new();
    for arg in &mut m.sig.inputs {
        if matches!(arg, FnArg::Receiver(_)) {
            *arg =
                syn::parse_quote!(__rv_slot:&mut super::ruvue_runtime::tasks::listener::Slot<Self>);
        } else if tasks_name(arg).is_some() {
            *arg = syn::parse_quote!(__rv_tasks:&mut Option<Tasks<Self>>);
        } else if let FnArg::Typed(param) = arg
            && let Type::Reference(reference) = &*param.ty
            && let Type::Path(path) = &*reference.elem
            && let Pat::Ident(name) = &*param.pat
        {
            let id = &name.ident;
            let snapshot = snapshot(module, path.path.get_ident()?, id)?;
            capture.extend(quote::quote! {let #id=#snapshot;});
            borrow.extend(quote::quote! {let #id=&#id;});
        }
    }
    if implicit {
        m.sig.inputs.insert(
            1,
            syn::parse_quote!(__rv_tasks:&mut Option<super::ruvue_runtime::tasks::Tasks<Self>>),
        );
    }
    let body = m.block;
    let finish_value = match &m.sig.output {
        syn::ReturnType::Default => quote::quote! {let ()=__rv_value; Ok(Vec::new())},
        _ => quote::quote! {binding::#finish(__rv_value)},
    };
    m.sig.output = syn::parse_quote!(-> binding::Returned);
    m.block = syn::parse_quote!({
        #capture
        super::ruvue_runtime::tasks::listener::run(__rv_slot,__rv_tasks,move |mut __rv_frame| async move {
            let __rv_value=async {let __rv_frame=&mut __rv_frame;
                #[allow(unused_assignments,unused_variables)]
                let (mut __rv_state,mut #tasks)=__rv_frame.parts();
                #borrow
                #body
            }.await;
            #finish_value
        })
    });
    Some(m.to_token_stream().to_string())
}

// DOM reentry cannot keep a reference into Instance. Copy only parameters
// listed in this signature, without requiring Clone on user record types.
fn snapshot(module: &Module, ty: &syn::Ident, id: &syn::Ident) -> Option<TokenStream> {
    if ty == "Refs" {
        let entries = module.refs.iter().map(|(key, (record, fields))| {
            let field = quote::format_ident!("r#{}", key);
            let record = quote::format_ident!("{}", record);
            let members = fields.keys().map(|k| {
                let member = quote::format_ident!("r#{}", k);
                quote::quote! {#member:item.#member.clone()}
            });
            quote::quote! {#field:#id.#field.as_ref().map(|item|#record{#(#members),*})}
        });
        return Some(quote::quote! {#ty {#(#entries),*}});
    }
    let names = match ty.to_string().as_str() {
        "Props" | "Models" => module
            .props
            .keys()
            .filter(|key| module.models.contains(*key) == (ty == "Models"))
            .collect::<Vec<_>>(),
        "Inject" => module.inject.keys().collect(),
        _ => return None,
    };
    let entries = names.into_iter().map(|key| {
        let field = quote::format_ident!("r#{}", key);
        quote::quote! {#field:#id.#field.clone()}
    });
    Some(quote::quote! {#ty{#(#entries),*}})
}

struct Lower<'a> {
    entry: String,
    helpers: &'a mut Helpers,
    tasks: syn::Ident,
    nodes: Vec<(syn::Ident, Origin)>,
    enabled: bool,
    changed: bool,
}
impl Lower<'_> {
    fn shadow(&mut self, tokens: TokenStream) {
        for token in tokens {
            match token {
                TokenTree::Group(g) => self.shadow(g.stream()),
                TokenTree::Ident(id) => {
                    self.nodes.retain(|(name, _)| *name != id);
                    if id == self.tasks {
                        self.enabled = false;
                    }
                }
                _ => {}
            }
        }
    }
    fn scope(&mut self, f: impl FnOnce(&mut Self)) {
        let old = (self.nodes.clone(), self.enabled);
        f(self);
        (self.nodes, self.enabled) = old;
    }
    // Infer only handles rooted in the listener host. Keep Option and Result
    // distinct so a local wrapper with its own click() never becomes a node.
    fn origin(&self, e: &Expr) -> Option<Origin> {
        self.origin_in(e, &self.nodes)
    }

    fn origin_in(&self, e: &Expr, bindings: &[(syn::Ident, Origin)]) -> Option<Origin> {
        use Origin::*;
        match e {
            Expr::Path(p) => bindings
                .iter()
                .rev()
                .find(|(id, _)| p.path.is_ident(id))
                .map(|(_, kind)| *kind),
            Expr::Paren(p) => self.origin_in(&p.expr, bindings),
            Expr::Reference(r) if r.mutability.is_none() => self.origin_in(&r.expr, bindings),
            Expr::Index(i) if matches!(&*i.index, Expr::Lit(l) if matches!(l.lit,syn::Lit::Int(_))) => {
                match self.origin_in(&i.expr, bindings)? {
                    List => Some(Node),
                    TargetPath => Some(Target),
                    _ => None,
                }
            }
            Expr::MethodCall(c) => {
                if let Some(Expr::Path(p)) = call(&c.receiver, "host")
                    && c.method == "document"
                    && p.path.is_ident(&self.tasks)
                {
                    return Some(Document);
                }
                let base = self.origin_in(&c.receiver, bindings)?;
                // A projection may return an optional element without letting
                // the element, or its argument name, escape the closure.
                // Do not lower clicks *inside* closures or infer a block result.
                if c.method == "and_then" && c.args.len() == 1 {
                    let input = match base {
                        OptionalTarget => Target,
                        Optional => Node,
                        _ => return None,
                    };
                    let Expr::Closure(f) = &c.args[0] else {
                        return None;
                    };
                    let Pat::Ident(arg) = f.inputs.first()? else {
                        return None;
                    };
                    if f.inputs.len() != 1
                        || arg.subpat.is_some()
                        || arg.ident == self.tasks
                        || !matches!(&*f.body, Expr::MethodCall(_))
                    {
                        return None;
                    }
                    let mut inner = bindings.to_vec();
                    inner.push((arg.ident.clone(), input));
                    return self
                        .origin_in(&f.body, &inner)
                        .filter(|kind| matches!(kind, Optional | OptionalTarget));
                }
                if unwrap(e).is_some() {
                    return match base {
                        OptionalTarget => Some(Target),
                        Optional => Some(Node),
                        Query => Some(Optional),
                        QueryAll => Some(List),
                        _ => None,
                    };
                }
                match (base, c.method.to_string().as_str()) {
                    (kind, "clone") => Some(kind),
                    (Event, "target") if c.args.is_empty() => Some(Target),
                    (Event, "current_target" | "related_target" | "submitter" | "source")
                        if c.args.is_empty() =>
                    {
                        Some(OptionalTarget)
                    }
                    (Event, "composed_path") if c.args.is_empty() => Some(TargetPath),
                    (TargetPath, "first" | "last") if c.args.is_empty() => Some(OptionalTarget),
                    (Target, "as_element") if c.args.is_empty() => Some(Optional),
                    (Node, "owner_document") if c.args.is_empty() => Some(Document),
                    (
                        Node,
                        "parent_element"
                        | "first_element_child"
                        | "last_element_child"
                        | "previous_element_sibling"
                        | "next_element_sibling",
                    ) if c.args.is_empty() => Some(Optional),
                    (Node, "children") if c.args.is_empty() => Some(Children),
                    (Children, "item" | "named_item") if c.args.len() == 1 => Some(Optional),
                    (Children, "iter") if c.args.is_empty() => Some(List),
                    (List, "first" | "last") if c.args.is_empty() => Some(Optional),
                    (Document, "active_element") if c.args.is_empty() => Some(Optional),
                    (Document, "get_element_by_id") => Some(Optional),
                    (Document | Node, "query_selector") | (Node, "closest") => Some(Query),
                    (Document | Node, "query_selector_all") => Some(QueryAll),
                    _ => None,
                }
            }
            _ => None,
        }
    }
    fn bind(&mut self, pat: &Pat, kind: Option<Origin>) {
        self.shadow(pat.to_token_stream());
        let Some(kind) = kind else { return };
        match pat {
            Pat::Ident(id) if id.subpat.is_none() && id.by_ref.is_none() => {
                self.nodes.push((id.ident.clone(), kind))
            }
            Pat::Type(t) => {
                // A borrowed element may have coerced to a business trait object.
                let mut ty = t.ty.as_ref();
                loop {
                    ty = match ty {
                        syn::Type::Reference(r) => &r.elem,
                        syn::Type::Paren(p) => &p.elem,
                        syn::Type::Group(g) => &g.elem,
                        syn::Type::TraitObject(_) => return,
                        _ => break,
                    };
                }
                self.bind(&t.pat, Some(kind));
            }
            Pat::TupleStruct(p) if p.elems.len() == 1 => {
                let child = match kind {
                    Origin::OptionalTarget if p.path.is_ident("Some") => Origin::Target,
                    Origin::Optional if p.path.is_ident("Some") => Origin::Node,
                    Origin::Query if p.path.is_ident("Ok") => Origin::Optional,
                    Origin::QueryAll if p.path.is_ident("Ok") => Origin::List,
                    _ => return,
                };
                self.bind(&p.elems[0], Some(child))
            }
            _ => {}
        }
    }
    fn condition(&mut self, cond: &mut Expr) {
        if let Expr::Binary(b) = cond
            && matches!(b.op, syn::BinOp::And(_))
        {
            // A successful let-chain binds names for the rest of the chain.
            self.condition(&mut b.left);
            self.condition(&mut b.right);
        } else if let Expr::Let(b) = cond {
            let lookup = self.origin(&b.expr);
            self.visit_expr_mut(&mut b.expr);
            self.bind(&b.pat, lookup);
        } else {
            self.visit_expr_mut(cond);
        }
    }
}
impl VisitMut for Lower<'_> {
    fn visit_item_mut(&mut self, _: &mut Item) {}
    fn visit_block_mut(&mut self, b: &mut syn::Block) {
        self.scope(|v| syn::visit_mut::visit_block_mut(v, b))
    }
    fn visit_local_mut(&mut self, l: &mut syn::Local) {
        let lookup = l.init.as_ref().and_then(|init| self.origin(&init.expr));
        syn::visit_mut::visit_local_mut(self, l);
        self.bind(&l.pat, lookup)
    }
    fn visit_expr_match_mut(&mut self, m: &mut syn::ExprMatch) {
        let lookup = self.origin(&m.expr);
        self.visit_expr_mut(&mut m.expr);
        for a in &mut m.arms {
            self.scope(|v| {
                v.bind(&a.pat, lookup);
                if let Some((_, guard)) = &mut a.guard {
                    v.condition(guard)
                }
                v.visit_expr_mut(&mut a.body)
            })
        }
    }
    fn visit_expr_if_mut(&mut self, i: &mut syn::ExprIf) {
        self.scope(|v| {
            v.condition(&mut i.cond);
            v.visit_block_mut(&mut i.then_branch)
        });
        if let Some((_, other)) = &mut i.else_branch {
            self.visit_expr_mut(other)
        }
    }
    fn visit_expr_while_mut(&mut self, w: &mut syn::ExprWhile) {
        self.scope(|v| {
            v.condition(&mut w.cond);
            v.visit_block_mut(&mut w.body)
        })
    }
    fn visit_expr_for_loop_mut(&mut self, f: &mut syn::ExprForLoop) {
        let element = match self.origin(&f.expr) {
            Some(Origin::List) => Some(Origin::Node),
            Some(Origin::TargetPath) => Some(Origin::Target),
            _ => None,
        };
        self.visit_expr_mut(&mut f.expr);
        self.scope(|v| {
            v.bind(&f.pat, element);
            v.visit_block_mut(&mut f.body)
        })
    }
    fn visit_expr_closure_mut(&mut self, c: &mut syn::ExprClosure) {
        self.scope(|v| {
            v.enabled = false;
            v.visit_expr_mut(&mut c.body)
        })
    }
    fn visit_expr_async_mut(&mut self, a: &mut syn::ExprAsync) {
        self.scope(|v| {
            v.enabled = false;
            v.visit_block_mut(&mut a.block)
        })
    }
    fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
        m.tokens = remap(m.tokens.clone());
    }
    fn visit_expr_mut(&mut self, e: &mut Expr) {
        if let Expr::Path(p) = e
            && p.path.is_ident("self")
        {
            p.path = syn::parse_quote!(__rv_state);
            return;
        }
        if self.enabled
            && let Expr::MethodCall(c) = e
            && matches!(&*c.receiver,Expr::Path(p) if p.path.is_ident("self"))
            && c.attrs.is_empty()
            && c.turbofish.is_none()
            && let Some(task_slot) = self.helpers.arguments(c, &self.tasks)
            && self.helpers.lower(&c.method.to_string())
        {
            for arg in &mut c.args {
                self.visit_expr_mut(arg);
            }
            let args: Vec<_> = c
                .args
                .iter()
                .enumerate()
                .filter_map(|(i, arg)| (Some(i) != task_slot).then_some(arg))
                .collect();
            let slots: Vec<_> = (0..args.len()).map(syn::Index::from).collect();
            if self.helpers.live_only.contains(&c.method.to_string()) {
                self.helpers.live_only.insert(self.entry.clone());
            }
            let method = quote::format_ident!("__rv_helper_{}", c.method);
            let tasks = &self.tasks;
            let values = args.iter();
            *e = syn::parse_quote!({
                let __rv_args=(#(#values,)*);
                let __rv_result=Self::#method(__rv_frame,#(__rv_args.#slots),*).await;
                (__rv_state,#tasks)=__rv_frame.parts();
                let _=(&__rv_state, &#tasks);
                __rv_result
            });
            self.changed = true;
            return;
        }
        if self.enabled
            && let Expr::MethodCall(c) = e
            && c.method == "dispatch_event"
            && c.args.len() == 1
            && c.attrs.is_empty()
            && c.turbofish.is_none()
            && self.origin(&c.receiver) == Some(Origin::Node)
        {
            self.visit_expr_mut(&mut c.receiver);
            self.visit_expr_mut(&mut c.args[0]);
            let target = &c.receiver;
            let event = &c.args[0];
            let tasks = &self.tasks;
            *e = syn::parse_quote!({
                let __rv_target = super::ruvue_runtime::web::Element::clone(&(#target));
                let __rv_event = #event;
                let __rv_outcome = __rv_frame.dispatch_event(__rv_target, __rv_event).await;
                (__rv_state, #tasks) = __rv_frame.parts();
                let _ = (&__rv_state, &#tasks);
                __rv_outcome
            });
            self.helpers.live_only.insert(self.entry.clone());
            self.changed = true;
            return;
        }
        if self.enabled
            && let Expr::MethodCall(c) = e
            && c.method == "click"
            && c.args.is_empty()
            && c.attrs.is_empty()
            && self.origin(&c.receiver) == Some(Origin::Node)
        {
            self.visit_expr_mut(&mut c.receiver);
            let name = &c.receiver;
            let tasks = &self.tasks;
            *e = syn::parse_quote!({
                // Evaluate the receiver once while State and Tasks are still
                // borrowed. Only the owned element crosses the suspension.
                let __rv_target=super::ruvue_runtime::web::Element::clone(&(#name));
                __rv_frame.click(__rv_target).await;
                (__rv_state,#tasks)=__rv_frame.parts();
                let _=(&__rv_state, &#tasks);
            });
            self.changed = true;
            return;
        }
        syn::visit_mut::visit_expr_mut(self, e)
    }
}
fn remap(tokens: TokenStream) -> TokenStream {
    let mut it = tokens.into_iter().peekable();
    let mut result = TokenStream::new();
    while let Some(t) = it.next() {
        let r = match t {
            TokenTree::Group(g) => {
                TokenTree::Group(proc_macro2::Group::new(g.delimiter(), remap(g.stream())))
            }
            TokenTree::Ident(id)
                if id == "self"
                    && !matches!(it.peek(),Some(TokenTree::Punct(p)) if p.as_char()==':') =>
            {
                TokenTree::Ident(quote::format_ident!("__rv_state"))
            }
            other => other,
        };
        result.extend([r]);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn emit(body: &str) -> String {
        let src = format!(
            "struct State {{ value:bool }} impl State {{ fn go(&mut self, event:Event, tasks:&mut Tasks<Self>) {{ {body} }} }}"
        );
        let m = Module::parse(
            "lang=\"rust\"",
            &src,
            0,
            std::path::Path::new("."),
            &crate::Resolver::default(),
        )
        .unwrap();
        let (out, _) = m.listener_source();
        syn::parse_file(&out).unwrap();
        if out.contains("__rv_live_go") {
            out.split_once("__rv_live_go").unwrap().1.replace(' ', "")
        } else {
            out.into_owned()
        }
    }
    #[test]
    fn custom_dispatch_releases_state_only_for_typed_template_targets() {
        let output = emit(
            r#"
            let port = tasks.host().document().get_element_by_id("port").unwrap();
            let sent = port.dispatch_event(CustomEvent::new("notify", self.detail(), EventInit::default()));
            self.value = sent.unwrap();
        "#,
        );
        assert_eq!(output.matches("__rv_frame.dispatch_event(").count(), 1);
        assert_eq!(output.matches("__rv_state.detail()").count(), 1);
        let (_, resumed) = output.split_once(".await;").unwrap();
        assert!(
            resumed.find("__rv_frame.parts()").unwrap() < resumed.find("__rv_state.value").unwrap()
        );
        for body in [
            "let n=event.target().as_element().unwrap();n.dispatch_event(name,detail,true);",
            "let n=UserWidget::new();n.dispatch_event(payload);",
            "let n=event.target().as_element().unwrap();let f=||n.dispatch_event(payload);",
        ] {
            assert!(!emit(body).contains("__rv_frame"));
        }
    }

    #[test]
    fn live_targets_and_active_elements_preserve_provenance() {
        let out = emit(
            r#"
            let Some(item) = tasks.host().document().active_element() else { return };
            if let Ok(Some(input)) = item.query_selector(".selector input") { input.click(); }
            item.click();
            let Some(node) = event.target().as_element() else { return };
            node.click();
            { let event=Widget::new(); event.target().as_element().unwrap().click(); }
        "#,
        );
        assert_eq!(out.matches("__rv_frame.click(").count(), 3);
        assert!(out.contains("event.target().as_element().unwrap().click()"));
    }

    #[test]
    fn nested_targets_survive_projections_and_borrowed_indices() {
        let out = emit(
            r##"
            let node=event.current_target().and_then(|t| t.as_element())
                .and_then(|n| n.next_element_sibling()).unwrap();
            node.click();
            let items=tasks.host().document().query_selector_all("#box").unwrap();
            let first=&items[0];
            first.click();
            event.composed_path()[0].as_element().unwrap().click();
            tasks.host().document().get_element_by_id(&self.id()).unwrap().click();
            "##,
        );
        assert_eq!(out.matches("__rv_frame.click(__rv_target)").count(), 4);
        assert_eq!(out.matches("__rv_state.id()").count(), 1);
        let (_, tail) = out.split_once("__rv_state.id()").unwrap();
        assert!(tail.contains("__rv_frame.click(__rv_target)"));
    }

    #[test]
    fn node_provenance_does_not_escape_a_closure_or_a_collection() {
        for body in [
            "let n=event.current_target().and_then(|t| t.widget()).unwrap(); n.click();",
            "let n=event.target().as_element().and_then(|el| Widget::find(el)).unwrap(); n.click();",
            "let n=event.target().as_element().and_then(|el| {Some(Widget(el))}).unwrap(); n.click();",
            "let n=&widgets[0]; n.click();",
            "let list=tasks.host().document().query_selector_all(sel).unwrap(); let n: &(dyn Widget)=&list[0]; n.click();",
            "let n=tasks.host().document().query_selector_all(sel).unwrap(); let s=&n[..]; s.click();",
            "let t=Widget::new(); let n=event.current_target().and_then(|t| t.as_element()); t.click();",
        ] {
            assert!(emit(body).contains(body), "{body}");
        }
    }

    #[test]
    fn event_targets_preserve_identity_through_dom_traversal() {
        let out = emit(
            r#"
            let Some(current) = event.current_target() else { return };
            let trigger = current.as_element().unwrap();
            let parent = trigger.parent_element().unwrap();
            trigger.next_element_sibling().unwrap().click();
            parent.children().named_item("box").unwrap().click();
            for node in parent.children().iter() { node.click(); }
            parent.owner_document().get_element_by_id("box").unwrap().click();
            if let Some(t) = event.current_target() && let Some(n) = t.as_element() { n.click(); }
            for t in event.composed_path() { if let Some(n) = t.as_element() { n.click(); } }
            { let event = Widget::new(); event.current_target().unwrap().as_element().unwrap().click(); }
            { let parent = Widget::new(); parent.children().item(0).unwrap().click(); }
            "#,
        );
        assert_eq!(out.matches("__rv_frame.click(").count(), 6);
        assert!(out.contains("event.current_target().unwrap().as_element().unwrap().click()"));
        assert!(out.contains("parent.children().item(0).unwrap().click()"));
    }

    #[test]
    fn implicit_task_slot_is_private_to_the_generated_listener() {
        let method = syn::parse_quote! {
            fn run(&mut self, e:KeyboardEvent) {
                let Some(node)=e.target().as_element() else { return };
                node.click();
                assert!(self.value);
            }
        };
        let out = live_method(method, &Module::default(), &mut Helpers::default()).unwrap();
        let entry = syn::parse_str::<syn::ImplItemFn>(&out).unwrap();
        assert_eq!(entry.sig.inputs.len(), 3);
        assert_eq!(out.matches("__rv_frame . click").count(), 1);
    }

    #[test]
    fn emitted_returns_do_not_rewrite_inner_closures_or_ordinary_methods() {
        let method = syn::parse_quote! {
            fn run(&mut self, event:Event, tasks:&mut Tasks<Self>)->Vec<Emit>{
                let f=|| {return 3;};
                if f()==0 {return vec![];}
                let el=tasks.host().document().get_element_by_id("port").unwrap();
                el.click();
                if self.value {vec![Emit::Value(event)]} else {vec![]}
            }
        };
        let output = live_method(method, &Module::default(), &mut Helpers::default()).unwrap();
        syn::parse_str::<syn::ImplItemFn>(&output).unwrap();
        assert!(output.contains("return 3"));
        assert_eq!(output.matches("__rv_finish_run").count(), 1);
        assert_eq!(output.matches("__rv_frame . click").count(), 1);
        assert!(
            live_method(
                syn::parse_quote! {
                    fn helper(&mut self,event:Event,tasks:&mut Tasks<Self>)->Emit{
                        let b=Widget::new(); b.click(); Emit::Value(event)
                    }
                },
                &Module::default(),
                &mut Helpers::default()
            )
            .is_none()
        );
    }
    #[test]
    fn helper_reuses_only_the_current_listener_tasks() {
        let mut helpers = Helpers::default();
        let helper: syn::ImplItemFn = syn::parse_quote! {
            fn activate(&mut self,label:String,ctx:&mut Tasks<Self>){
                let el=ctx.host().document().get_element_by_id(&label).unwrap();
                el.click();
            }
        };
        assert!(helper_nodes(&helper).is_some());
        helpers.methods.insert("activate".into(), helper);
        let method: syn::ImplItemFn = syn::parse_quote! {
            fn run(&mut self,event:Event,tasks:&mut Tasks<Self>){
                self.activate(name(),tasks);
                self.activate(other_name(),different_tasks());
                self.activate(last(),tasks);
            }
        };
        let src = live_method(method, &Module::default(), &mut helpers)
            .unwrap()
            .replace(' ', "");
        assert_eq!(src.matches("__rv_helper_activate(").count(), 2);
        assert_eq!(src.matches("different_tasks()").count(), 1);
        assert!(src.contains("__rv_state.activate(other_name(),different_tasks())"));
        let lowered = &helpers.generated["activate"].as_ref().unwrap().1;
        let f: syn::ImplItemFn = syn::parse_str(lowered).unwrap();
        assert_eq!(f.sig.inputs.len(), 2);
        assert_eq!(lowered.matches("__rv_frame . click").count(), 1);
    }
    #[test]
    fn helper_elements_require_the_web_module() {
        let f: syn::ImplItemFn = syn::parse_quote!(
            fn run(
                &self,
                a: &web::Element,
                b: &ruvue::web::Element,
                c: &business::Element,
                d: &business::web::Element,
                e: &Element,
            ) {
            }
        );
        let nodes = super::helper_nodes(&f).unwrap();
        assert_eq!(
            nodes.iter().map(|n| n.0.to_string()).collect::<Vec<_>>(),
            ["a", "b"]
        );
    }
    #[test]
    fn custom_dispatch_replaces_only_listener_dependent_helpers() {
        let src = r#"
        struct State { value: bool }
        impl State {
            fn send(&mut self, node: &web::Element, payload: CustomEvent) {
                let sent = node.dispatch_event(payload);
                self.value = sent.unwrap();
            }
            fn forward(&mut self, node: &web::Element, payload: CustomEvent) {
                self.send(node, payload);
            }
            fn ordinary(&mut self, node: &web::Element) { node.click(); }
            fn go(&mut self, event: Event) {
                let n = event.target().as_element().unwrap();
                self.forward(&n, CustomEvent::new("notify", String::new(), EventInit::default()));
                self.ordinary(&n);
            }
        }"#;
        let m = Module::parse(
            "lang=\"rust\"",
            src,
            0,
            std::path::Path::new("."),
            &crate::Resolver::default(),
        )
        .unwrap();
        let (output, entries) = m.listener_source();
        syn::parse_file(&output).unwrap();
        assert!(entries.contains("go"));
        let compact = output.split_whitespace().collect::<String>();
        for name in ["send", "forward", "go"] {
            assert!(!compact.contains(&format!("fn{name}(")));
        }
        assert!(compact.contains("fnordinary("));
        assert!(compact.contains("fn__rv_helper_ordinary("));
        assert!(compact.contains("fn__rv_helper_forward("));
        assert!(compact.contains("fn__rv_helper_send("));
        assert_eq!(compact.matches("__rv_frame.dispatch_event(").count(), 1);
        assert!(!compact.contains("node.dispatch_event("));
    }
    #[test]
    fn direct_dom_calls_release_the_state_borrow() {
        let out = emit(
            r##"let name="按钮"; let b=tasks.host().document().query_selector("#go").unwrap().expect(name);
            b.click(); assert!(self.value); b.click(); self.value=false;
            assert_eq!("self.value","self.value");"##,
        );
        assert_eq!(out.matches("__rv_frame.click(").count(), 2);
        assert!(out.contains("assert!(__rv_state.value)"));
        assert!(out.contains("__rv_state.value=false"));
        assert!(out.contains("assert_eq!(\"self.value\",\"self.value\")"));
    }
    #[test]
    fn nested_if_keeps_the_outer_join_on_both_routes() {
        let out = emit(
            r#"if let Some(node)=tasks.host().document().get_element_by_id("id") {
            node.click();
            if self.value {node.click(); self.value=false;}
        }
        self.value=true;"#,
        );
        // The two resumed arms and the ordinary no-click path all rejoin.
        assert_eq!(out.matches("__rv_state.value=true").count(), 1);
        assert!(out.contains("ifletSome(node)"));
        assert_eq!(out.matches("__rv_frame.click(").count(), 2);
    }
    #[test]
    fn match_guard_bindings_reach_only_the_guard_and_its_arm() {
        let out = emit(
            r#"let node=event.target().as_element().unwrap();
            match () {
                () if let Some(node)=Widget::get() => node.click(),
                () if let Some(typed)=event.target().as_element() && self.value => {
                    let _=typed.dispatch_event(request);
                },
                _ => node.click(),
            }
            node.click();"#,
        );
        assert_eq!(out.matches("__rv_frame.click(").count(), 2);
        assert_eq!(out.matches("__rv_frame.dispatch_event(").count(), 1);
        assert!(out.contains("=>node.click(),"));
    }

    #[test]
    fn match_bindings_are_local_to_their_arm() {
        let out = emit(
            r#"let node=tasks.host().document().get_element_by_id("x").unwrap();
            match tasks.host().document().get_element_by_id("y") {
                Some(button) if self.value => {button.click(); self.value=false;},
                _ => {node.click();}
            }
            match Widget::get() {Some(node) => {node.click(); self.value=true;}, _=>{}}
            self.value=true;"#,
        );
        assert_eq!(out.matches("__rv_frame.click(").count(), 2);
        assert!(out.contains("node.click();__rv_state.value=true;"));
    }
    #[test]
    fn loops_keep_one_copy_of_the_tail_and_respect_iteration_bindings() {
        let out = emit(
            r#"let b=tasks.host().document().get_element_by_id("x").unwrap();
            for b in widgets { b.click(); }
            for i in 0..5 { if i==1 {continue} b.click(); if self.value {break} }
            while self.value {b.click();}
            loop {b.click(); break;}
            self.value=true;"#,
        );
        assert_eq!(out.matches("__rv_frame.click(").count(), 3);
        assert_eq!(out.matches("__rv_state.value=true").count(), 1);
        assert!(out.contains("forbinwidgets{b.click();}"));
        assert!(out.contains("continue"));
        assert!(out.contains("break"));
    }
    #[test]
    fn handles_follow_document_aliases_patterns_and_iteration() {
        let out = emit(
            r#"let d=tasks.host().document();
        let Some(node)=d.get_element_by_id("x") else{return};
        let alias=node.clone();alias.click();
        if let Ok(Some(item))=alias.closest("button"){item.click();}
        for item in d.query_selector_all("button").unwrap(){item.click();}
        d.get_element_by_id("x").unwrap().click();"#,
        );
        assert_eq!(out.matches("__rv_frame.click(").count(), 4);
    }
    #[test]
    fn unrelated_calls_and_shadowed_bindings_are_preserved() {
        for body in [
            "let b=Widget::new(); b.click(); self.value=false;",
            "let b=tasks.host().document().get_element_by_id(\"x\").unwrap(); let b=Widget(b); b.click(); self.value=false;",
            "let d=tasks.host().document(); let d=Widget(d); d.get_element_by_id(0).unwrap().click();",
            "for b in widgets {b.click();}",
        ] {
            assert!(emit(body).contains(body));
        }
    }
}
