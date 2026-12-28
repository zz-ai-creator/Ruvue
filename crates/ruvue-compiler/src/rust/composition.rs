use super::*;
use oxc_allocator::Allocator;
use oxc_ast::ast::Expression as E;
use ruvue_view::Target;
use syn::UseTree;

impl Module {
    /// Split the call before resolving bindings. Explicit component contracts
    /// take precedence. Only native root attributes may cross the boundary.
    pub(crate) fn root_attributes(&self, n: &mut UiNode) -> Vec<Attribute> {
        let (forward, local) = std::mem::take(&mut n.attributes)
            .into_iter()
            .partition(|a| match a.role {
                Role::Class | Role::Style => true,
                Role::Event => {
                    let event = a.emit_name();
                    !self.emits.contains_key(&kebab(event))
                        && (event.starts_with('[')
                            || ruvue_web::events::Kind::parse(event).is_some())
                }
                Role::Literal | Role::Binding => {
                    matches!(a.name.as_str(), "class" | "v-show")
                        || (!self.props.contains_key(&kebab(&a.name).replace('-', "_"))
                            && crate::elements::root_attribute(&a.name))
                }
                _ => false,
            });
        n.attributes = local;
        forward
    }

    pub(super) fn import(&mut self, tree: &UseTree) -> Result<()> {
        let UseTree::Path(root) = tree else {
            return Ok(());
        };
        let UseTree::Path(views) = &*root.tree else {
            return Ok(());
        };
        if views.ident != "views" || matches!(root.ident.to_string().as_str(), "self" | "super") {
            return Ok(());
        }
        fn collect(m: &mut Module, t: &UseTree, dep: &str) -> Result<()> {
            let (name, alias) = match t {
                UseTree::Name(n) => (n.ident.to_string(), n.ident.to_string()),
                UseTree::Rename(n) => (n.ident.to_string(), n.rename.to_string()),
                UseTree::Group(g) => {
                    for i in &g.items {
                        collect(m, i, dep)?;
                    }
                    return Ok(());
                }
                _ => {
                    return Err(Error::new(
                        m.offset,
                        "Import explicit sibling component names",
                    ));
                }
            };
            let name = if dep == "crate" {
                name
            } else {
                format!("{dep}::{name}")
            };
            if m.imports.insert(alias, name).is_some() {
                return Err(Error::new(m.offset, "Duplicate component alias"));
            }
            Ok(())
        }
        collect(self, &views.tree, &root.ident.to_string())
    }
    pub(crate) fn parse_expr(&self, s: &str, at: usize) -> Result<Expr> {
        let arena = Allocator::default();
        self.expression(&template::parse(&arena, s.trim(), at)?, at, 0)
    }
    pub(crate) fn check(&self, expr: &Expr, ty: Type, at: usize) -> Result<()> {
        let found = expr.ty(&self.types()).map_err(|e| Error::new(at, e))?;
        if found != ty {
            return Err(Error::new(at, format!("Expected {ty:?}, got {found:?}")));
        }
        Ok(())
    }
    fn writable(&self, name: &str, ty: Type, at: usize) -> Result<Target> {
        if self.slot_value(name.trim(), at)?.is_some() {
            return Err(Error::new(at, "Scoped slot data is read-only"));
        }
        if let Some(Expr::Local(column, found)) = self.local(name.trim())
            && let Some(row) = self.row_at(column)
        {
            let column = column - row.offset;
            let each = self.plan.slots[row.slot].each.as_ref().unwrap();
            if column >= row.fields.len()
                || row.fields[column].projected.is_some()
                || each.key == column
                || found != ty
            {
                return Err(Error::new(
                    at,
                    "A row model requires a writable non-key field of matching type",
                ));
            }
            return Ok(Target::Column {
                list: row.slot,
                column,
            });
        }
        let key = unqualify(name.trim());
        if !self.current().writes.contains(key) || self.field(key, at)?.1 != ty {
            return Err(Error::new(
                at,
                format!("v-model requires a writable {ty:?} field: {name}"),
            ));
        }
        Ok(Target::Field(self.field(key, at)?.0))
    }
    pub(crate) fn lazy_assignment(&mut self, setup: &mut Setup, a: &Attribute) -> Result<String> {
        let target = self.writable(&a.value, Type::String, a.byte)?;
        let value = Expr::Local(self.local_count(), Type::String);
        let key = format!("__rvTextModel{}", self.plan.events.len());
        Ok(self.insert_event(setup, key, String::new(), vec![value], Some(target), None))
    }
    pub(crate) fn model(&mut self, setup: &mut Setup, a: &Attribute, ty: Type) -> Result<String> {
        if !self.scope.rows.is_empty() {
            return Err(Error::new(a.byte, "Use a row action for repeated input"));
        }
        let i = self.writable(&a.value, ty, a.byte)?;
        Ok(self.push(
            setup,
            Slot {
                site: self.scope.site,
                guard: self.scope.guard,
                expr: self.parse_expr(&a.value, a.byte)?,
                ty,
                write: Some(i),
                mount: None,
                each: None,
            },
            value_type(ty),
        ))
    }
    pub(crate) fn adapter_listener(
        &mut self,
        setup: &mut Setup,
        wrapper: Setup,
        symbol: String,
        fields: Option<&'static [(&'static str, Type)]>,
        choice: bool,
    ) -> String {
        let module = self.plan.sites[self.scope.site].module;
        let script = if module == 0 {
            &mut *self
        } else {
            &mut self.modules[module - 1]
        };
        // Use the same event projection and control hooks as standalone scripts.
        // This wrapper lives in the setup closure of the module owning the listener.
        script.adapter_dynamic_fields |= wrapper.dynamic_event_helper;
        script
            .adapter
            .as_mut()
            .expect("script listener owner")
            .push_str(&wrapper.code);
        script.script_args.insert(symbol.clone(), vec![]);
        // The event kind is only known on dispatch. Do not freeze the operand
        // count to the initial binding, or leak the row locals to the script.
        let Some(fields) = fields else {
            let key = format!("rvOnScriptDynamic{}", self.plan.events.len());
            return self.insert_event(setup, key, symbol, vec![], None, None);
        };
        let locals = self.local_count();
        let editor = fields == ruvue_view::event_binding::EDITOR_INPUT;
        let value = matches!(fields, [("target.value", _)]);
        let reserve_choice = choice || editor || value;
        let extra = if reserve_choice {
            ruvue_view::event_binding::CHOICE_FIELDS
        } else {
            &[]
        };
        let args = fields
            .iter()
            .chain(editor.then_some(&("isInputEvent", Type::Bool)))
            .chain(extra)
            .chain(reserve_choice.then_some(&("target.type", Type::String)))
            .chain(ruvue_view::event_binding::COMMON)
            .enumerate()
            .map(|(i, (_, ty))| Expr::Local(locals + i, *ty))
            .collect();
        let previous = self
            .scope
            .native_fields
            .replace(if choice { extra } else { fields });
        let key = self.register_projection(setup, symbol, args, None, None, true);
        self.scope.native_fields = previous;
        key
    }
    fn register(
        &mut self,
        setup: &mut Setup,
        name: String,
        args: Vec<Expr>,
        assign: Option<Target>,
        next: Option<String>,
    ) -> String {
        self.register_projection(setup, name, args, assign, next, false)
    }
    fn register_projection(
        &mut self,
        setup: &mut Setup,
        name: String,
        args: Vec<Expr>,
        assign: Option<Target>,
        next: Option<String>,
        script_listener: bool,
    ) -> String {
        // One native dispatch projects operands for the entire call sequence.
        // A serialized path also fills the live handle's reserved operand.
        let action = self.current().actions.get(&name);
        let tail = next.as_deref().unwrap_or("");
        let prefix = if script_listener {
            "rvOnScript"
        } else if !self.scope.common_event
            || action.is_none_or(|a| {
                a.event_path.is_some() || (a.event_index.is_some() && a.live_event.is_none())
            })
            || (next.is_some() && !tail.starts_with("rvOnScalar") && !tail.starts_with("rvOnLive"))
        {
            "rvOn"
        } else if action.is_some_and(|a| a.live_event.is_some()) || tail.starts_with("rvOnLive") {
            "rvOnLive"
        } else {
            "rvOnScalar"
        };
        // Delegated editor listeners reserve typed slots even for a descendant
        // whose input is a plain Event. Keep the common snapshot at a fixed offset.
        let projection = match self.scope.native_fields {
            Some(fields)
                if prefix == "rvOnScript" && fields == ruvue_view::event_binding::CHOICE_FIELDS =>
            {
                "Choice"
            }
            Some(fields) if fields == ruvue_view::event_binding::EDITOR_INPUT => "Editor",
            Some([("target.value", _)]) if self.scope.common_event || prefix == "rvOnScript" => {
                "Value"
            }
            _ => "",
        };
        let key = format!("{prefix}{projection}{}", self.plan.events.len());
        self.insert_event(setup, key, name, args, assign, next)
    }
    fn insert_event(
        &mut self,
        setup: &mut Setup,
        key: String,
        name: String,
        args: Vec<Expr>,
        assign: Option<Target>,
        next: Option<String>,
    ) -> String {
        self.plan.events.insert(
            key.clone(),
            Event {
                prevent_default: false,
                stop_propagation: false,
                site: self.scope.site,
                list: self.scope.rows.last().map(|r| r.slot),
                name,
                args,
                assign,
                next,
            },
        );
        setup.functions.insert(key.clone(), vec![]);
        key
    }
    pub(crate) fn handler(
        &mut self,
        setup: &mut Setup,
        src: &str,
        payload: &[Type],
        at: usize,
    ) -> Result<String> {
        if self.scope.common_event && src.contains(';') {
            use oxc_span::{GetSpan, SourceType};
            let arena = Allocator::default();
            let parsed = oxc_parser::Parser::new(&arena, src, SourceType::mjs()).parse();
            if !parsed.diagnostics.is_empty()
                || !parsed.program.directives.is_empty()
                || parsed.program.body.len() > 16
            {
                return Err(Error::new(at, "Expected up to 16 inline event calls"));
            }
            let mut chain = None;
            for statement in parsed.program.body.iter().rev() {
                let oxc_ast::ast::Statement::ExpressionStatement(statement) = statement else {
                    return Err(Error::new(at, "Expected an inline event call"));
                };
                if !matches!(statement.expression, E::CallExpression(_)) {
                    return Err(Error::new(at, "Use explicit calls in a listener sequence"));
                }
                let span = statement.expression.span();
                let id = self.single_handler(
                    setup,
                    span.source_text(src),
                    payload,
                    at + span.start as usize,
                    chain,
                )?;
                chain = Some(id);
            }
            return chain.ok_or_else(|| Error::new(at, "Empty event listener"));
        }
        self.single_handler(setup, src, payload, at, None)
    }
    fn single_handler(
        &mut self,
        setup: &mut Setup,
        src: &str,
        payload: &[Type],
        at: usize,
        next: Option<String>,
    ) -> Result<String> {
        let arena = Allocator::default();
        let expr = template::parse(&arena, src.trim(), at)?;
        let bad = || {
            Error::new(
                at,
                format!("Expected a registered Rust action, found {src}"),
            )
        };
        let (name, arguments) = match &expr {
            E::Identifier(id) => (id.name.as_str(), None),
            E::CallExpression(call) if !call.optional && call.type_arguments.is_none() => {
                let E::Identifier(id) = &call.callee else {
                    return Err(bad());
                };
                (id.name.as_str(), Some(&call.arguments))
            }
            _ => return Err(bad()),
        };
        let expected = if let Some(params) = self.current().script_args.get(name) {
            params
                .iter()
                .enumerate()
                .map(|(i, ty)| {
                    Ok(Some(match ty.as_str() {
                        "string" => Ok(Type::String),
                        "bool" => Ok(Type::Bool),
                        "int" => Ok(Type::Int),
                        "float" => Ok(payload
                            .get(i)
                            .copied()
                            .filter(|t| matches!(t, Type::F32 | Type::Int))
                            .unwrap_or(Type::F64)),
                        "_" if arguments.is_some() => return Ok(None),
                        "_" => payload.get(i).copied().ok_or_else(bad),
                        _ => Err(bad()),
                    }?))
                })
                .collect::<Result<Vec<_>>>()?
        } else {
            self.current()
                .actions
                .get(name)
                .ok_or_else(bad)?
                .args
                .iter()
                .copied()
                .map(Some)
                .collect()
        };
        let snapshot = self.current().actions.get(name).and_then(|a| a.event_index);
        let live_type = self
            .current()
            .actions
            .get(name)
            .and_then(|a| a.live_event.clone());
        let live = live_type.as_deref();
        if let (Some(provided), Some(requested)) = (self.scope.event_interface, live)
            && !provided
                .split('|')
                .any(|actual| ruvue_web::events::listener_accepts(actual, requested))
        {
            return Err(Error::new(
                at,
                format!("Expected {provided} or Event, found {requested}"),
            ));
        }
        if let Some((index, ty)) = &self.scope.forwarded {
            if arguments.is_none()
                && (snapshot != Some(*index)
                    || !matches!(live,Some(actual) if actual==ty || actual=="Event"))
            {
                return Err(Error::new(
                    at,
                    format!("Expected {ty} at component argument {}", index + 1),
                ));
            }
            if let Some(args) = arguments
                && *index == 0
            {
                for (i, a) in args.iter().enumerate() {
                    if matches!(a.as_expression(),Some(E::Identifier(id)) if id.name=="$event")
                        && (snapshot != Some(i)
                            || !matches!(live,Some(actual) if actual==ty || actual=="Event"))
                    {
                        return Err(Error::new(
                            at,
                            "Component $event must be received as its declared DOM event type",
                        ));
                    }
                }
            }
        }
        if snapshot.is_some()
            && !self.scope.common_event
            && (live.is_none() || self.scope.forwarded.is_none())
        {
            return Err(Error::new(at, "Event requires a native Event listener"));
        }
        let args = if let Some(args) = arguments {
            self.scope.payload = payload.first().copied();
            let args = args
                .iter()
                .enumerate()
                .map(|(i,a)|{
                    let expr=a.as_expression().ok_or_else(bad)?;
                    if snapshot==Some(i){
                        if !matches!(expr,E::Identifier(id) if id.name=="$event"){
                            return Err(Error::new(at,"Pass $event to the Event parameter"));
                        }
                        if !self.scope.common_event && live.is_some() {
                            if !matches!(&self.scope.forwarded,Some((0,ty)) if Some(ty.as_str())==live || live==Some("Event")){return Err(bad())}
                            return Ok(Expr::Local(self.local_count(),Type::String));
                        }
                        return self.local("$event.composedPath()").ok_or_else(bad);
                    }
                    if self.scope.common_event && matches!(expr,E::Identifier(id) if id.name=="$event"){
                        return Err(Error::new(at,"Use an Event parameter for $event or project a scalar field"));
                    }
                    let path_arg=self.current().actions.get(name).and_then(|a|a.event_path)==Some(i);
                    let path_call=matches!(expr,E::CallExpression(c) if !c.optional && c.arguments.is_empty() && c.type_arguments.is_none() && path(&c.callee).as_deref()==Some("$event.composedPath"));
                    if path_arg || path_call {
                        if path_arg && path_call && self.scope.common_event {
                            return self.local("$event.composedPath()").ok_or_else(bad);
                        }
                        return Err(Error::new(at,"Pass $event.composedPath() to an EventPath parameter of a native listener"));
                    }
                    self.expression(expr,at,0)
                })
                .collect::<Result<Vec<_>>>()?;
            self.scope.payload = None;
            args
        } else if self.scope.common_event && !self.current().script_args.contains_key(name) {
            if snapshot != Some(0) || expected.len() != 1 {
                return Err(Error::new(
                    at,
                    "A native Rust method listener requires one Event parameter. Use an explicit call for other arguments",
                ));
            }
            vec![self.local("$event.composedPath()").ok_or_else(bad)?]
        } else {
            payload
                .iter()
                .enumerate()
                .take(expected.len())
                .map(|(i, t)| Expr::Local(self.local_count() + i, *t))
                .collect()
        };
        if expected.len() != args.len() {
            return Err(Error::new(
                at,
                format!("{name} requires {} arguments", expected.len()),
            ));
        }
        if let Some(index) = self
            .current()
            .actions
            .get(name)
            .and_then(|action| action.form_data)
            && !(self
                .scope
                .native_fields
                .is_some_and(|fields| fields.first().is_some_and(|(key, _)| *key == "formData"))
                && matches!(args.get(index),Some(Expr::Local(i,Type::String)) if *i==self.local_count()))
        {
            return Err(Error::new(
                at,
                "Pass $event.formData to the FormData argument of a formdata listener",
            ));
        }
        if let Some(index)=self.current().actions.get(name).and_then(|action|action.drag_data)
            && !self.scope.native_fields.is_some_and(|fields|fields.iter().enumerate().any(|(slot,(field,_))|*field=="dataTransfer" && matches!(args.get(index),Some(Expr::Local(i,Type::String)) if *i==self.local_count()+slot))){
            return Err(Error::new(at,"Pass $event.dataTransfer to the DataTransfer parameter of a drag listener"));
        }
        for (expr, ty) in args.iter().zip(expected) {
            if let Some(ty) = ty {
                self.check(expr, ty, at)?;
            } else {
                expr.ty(&self.types()).map_err(|e| Error::new(at, e))?;
            }
        }
        Ok(self.register(setup, name.into(), args, None, next))
    }
    pub(crate) fn choice(&mut self, n: &mut UiNode, setup: &mut Setup) -> Result<()> {
        if !self.scope.rows.is_empty()
            && matches!(n.tag.as_str(), "input" | "textarea")
            && !matches!(n.attribute("type"), Some("checkbox" | "radio"))
            && let Some(a) = n.attribute_node("v-model")
        {
            let target = self.writable(&a.value, Type::String, a.byte)?;
            let value = a.value.clone();
            let event = self.register(
                setup,
                String::new(),
                vec![Expr::Local(self.local_count(), Type::String)],
                Some(target),
                None,
            );
            n.attributes.retain(|a| a.spelling != "v-model");
            n.attributes.extend([
                attr(":value", &value, n.byte),
                attr("@input", &event, n.byte),
            ]);
            return Ok(());
        }
        let Some(role) = n
            .attribute("type")
            .filter(|_| n.tag == "input")
            .filter(|t| matches!(*t, "checkbox" | "radio"))
            .or_else(|| (n.tag == "switch").then_some("switch"))
            .map(str::to_owned)
        else {
            return Ok(());
        };
        let radio = role == "radio";
        let semantic_role = if role == "checkbox" && n.attribute("role") == Some("switch") {
            n.attributes.retain(|a| a.name != "role");
            "switch"
        } else {
            role.as_str()
        };
        if matches!(role.as_str(), "checkbox" | "radio")
            && let Some(a) = n.attribute_node(":checked")
        {
            if n.attribute_node("v-model").is_some() || n.attribute_node("checked").is_some() {
                return Err(Error::new(a.byte, "Use a single choice state source"));
            }
            let checked = attr(":aria-checked", &a.value, a.byte);
            n.attributes.retain(|a| a.spelling != ":checked");
            lower_choice(n, &role, radio);
            n.attributes
                .extend([attr("role", semantic_role, n.byte), checked]);
            return Ok(());
        }
        if role != "switch"
            && let Some(a) = n.attributes.iter_mut().find(|a| a.spelling == "checked")
        {
            a.name = "$defaultValue".into();
            a.spelling = a.name.clone();
            a.role = Role::DefaultAction;
            a.value = "checked".into();
        }
        let a = n
            .attribute_node("v-model")
            .ok_or_else(|| Error::new(n.byte, "Expected v-model on choice"))?;
        let (t, expr, assign) = if radio {
            // Object v-bind is expanded after parsing, so a second :value can
            // come from a different spelling on the original element.
            let mut values = n
                .attributes
                .iter()
                .filter(|attr| matches!(attr.spelling.as_str(), "value" | ":value"));
            let expected = "Expected exactly one radio value or :value";
            let v = values.next().ok_or_else(|| Error::new(n.byte, expected))?;
            if let Some(duplicate) = values.next() {
                return Err(Error::new(duplicate.byte, expected));
            }
            let (value, source) = if v.role == Role::Literal {
                (
                    Expr::Const(Scalar::String(v.value.clone())),
                    format!("{:?}", v.value),
                )
            } else {
                (self.parse_expr(&v.value, v.byte)?, v.value.clone())
            };
            let ty = value.ty(&self.types()).map_err(|e| Error::new(v.byte, e))?;
            if !matches!(ty, Type::String | Type::Int) {
                return Err(Error::new(v.byte, "Radio :value requires a string or i32"));
            }
            (ty, format!("{} === ({source})", a.value), value)
        } else {
            if let Some(v) = n.attribute_node(":value") {
                return Err(Error::new(
                    v.byte,
                    "Checkbox and switch use a boolean v-model. Only radio accepts a bound choice value",
                ));
            }
            (
                Type::Bool,
                a.value.clone(),
                Expr::Not(Box::new(self.parse_expr(&a.value, a.byte)?)),
            )
        };
        let i = self.writable(&a.value, t, a.byte)?;
        let handler = self.register(setup, String::new(), vec![assign], Some(i), None);
        if radio {
            // Group by the model owner, not by the individual option's loop.
            let site = self.scope.site;
            let group = match i {
                Target::ToggleDisclosure(..) | Target::Select(..) => unreachable!(),
                Target::Field(field) => format!("{}:{site}:f{field}", self.plan.sites[site].depth),
                Target::Column { list, column } => {
                    let depth = self
                        .scope
                        .rows
                        .iter()
                        .position(|row| row.slot == list)
                        .ok_or_else(|| Error::new(a.byte, "Missing radio row owner"))?
                        + 1;
                    format!("{depth}:{site}:r{list}x{column}")
                }
            };
            n.attributes.push(attr(":$radio", &group, n.byte));
        }
        n.attributes
            .retain(|a| !matches!(a.spelling.as_str(), "v-model" | ":value"));
        lower_choice(n, &role, radio);
        n.attributes.extend([
            attr("role", semantic_role, n.byte),
            attr(":aria-checked", &expr, n.byte),
            Attribute {
                role: Role::DefaultAction,
                ..attr("@click", &handler, n.byte)
            },
        ]);
        Ok(())
    }
    pub(crate) fn begin_loop(&mut self, n: &mut UiNode, setup: &mut Setup) -> Result<()> {
        let Flow::For {
            item,
            index,
            source,
        } = &mut n.flow
        else {
            return Ok(());
        };
        if !template::ident(item) || index.as_ref().is_some_and(|i| !template::ident(i)) {
            return Err(Error::new(n.byte, "Expected row and index identifiers"));
        }
        let (field, fields) = if let Some((field, fields)) = self.list(source) {
            (field, fields.to_vec())
        } else {
            let count = self.parse_expr(source, n.byte)?;
            self.check(&count, Type::Int, n.byte)?;
            (
                ListSource::Range(count),
                vec![Column {
                    projected: None,
                    name: String::new(),
                    ty: Type::Int,
                    children: vec![],
                }],
            )
        };
        let parent = self.scope.rows.last().map(|r| r.slot);
        let offset = self.local_count();
        let a = n
            .attributes
            .iter_mut()
            .find(|a| a.spelling == ":key")
            .ok_or_else(|| Error::new(n.byte, "v-for requires :key"))?;
        if index.as_deref() == Some(a.value.trim()) {
            return Err(Error::new(
                a.byte,
                "Use a stable row key instead of the index",
            ));
        }
        let field_count = fields.len();
        let slot = self.plan.slots.len();
        let row = Loop {
            offset,
            slot,
            fields,
            alias: item.clone(),
            site: self.scope.site,
            index: index.take(),
        };
        if self.has_slot_name(&row.alias)
            || row.index.as_deref().is_some_and(|i| self.has_slot_name(i))
        {
            return Err(Error::new(
                a.byte,
                "Row alias conflicts with scoped slot data",
            ));
        }
        self.scope.rows.push(row);
        let key = self.parse_expr(&a.value, a.byte)?;
        let key = match key {
            Expr::Local(column, Type::String | Type::Int)
                if (offset..offset + field_count).contains(&column) =>
            {
                column - offset
            }
            _ => return Err(Error::new(a.byte, "Key must be a string or i32 row field")),
        };
        let guard = self.scope.guard.take();
        *source = self.push(
            setup,
            Slot {
                site: self.scope.site,
                guard: guard.filter(|_| parent.is_none()),
                expr: Expr::Const(Scalar::String(String::new())),
                ty: Type::String,
                write: None,
                mount: None,
                each: Some(Each {
                    source: field,
                    parent,
                    offset,
                    parent_guard: guard.filter(|_| parent.is_some()),
                    key,
                    columns: vec![],
                }),
            },
            ValueType::String,
        );
        a.value = format!("{item}.rvKey");
        Ok(())
    }
    pub(crate) fn site(
        &mut self,
        n: &UiNode,
        setup: &mut Setup,
        module: usize,
        spread: Option<(usize, &mut Vec<Attribute>)>,
    ) -> Result<usize> {
        let parent = self.scope.site;
        let child = &self.modules[module - 1];
        let occurrence = self
            .plan
            .sites
            .iter()
            .filter(|s| {
                s.parent == parent
                    && s.module == module
                    && !s.keyed
                    && s.depth == self.scope.rows.len()
            })
            .count();
        let identity = format!(
            "{}/{}:{}:{}",
            self.plan.sites[parent].identity,
            module,
            self.scope.rows.len(),
            n.attribute("key")
                .map_or_else(|| occurrence.to_string(), |v| format!("key{}={v}", v.len()))
        );
        if self.plan.sites.iter().any(|s| s.identity == identity) {
            return Err(Error::new(n.byte, "Duplicate component key"));
        }
        let mut site = Site {
            module,
            parent,
            identity,
            keyed: n.attribute("key").is_some(),
            props: vec![],
            context: vec![],
            script_context: vec![],
            script_payloads: Default::default(),
            script_parent: if child.adapter.is_some() {
                self.scope
                    .hosts
                    .iter()
                    .rev()
                    .copied()
                    .chain([0])
                    .find(|&host| {
                        let module = self.plan.sites[host].module;
                        if module == 0 {
                            self.adapter.is_some()
                        } else {
                            self.modules[module - 1].adapter.is_some()
                        }
                    })
            } else {
                None
            },
            reference: None,
            models: Default::default(),
            model_events: Default::default(),
            local_models: Default::default(),
            listeners: Default::default(),
            depth: self.scope.rows.len(),
        };
        let ancestors = || {
            self.scope.hosts.iter().rev().copied().chain([0]).map(|id| {
                let provider = if id == 0 {
                    &*self
                } else {
                    &self.modules[self.plan.sites[id].module - 1]
                };
                (id, provider)
            })
        };
        // Bridge only the Rust portion between this instance and the nearest
        // script ancestor. That ancestor already owns its inherited context.
        if child.adapter.is_some() {
            let mut keys = BTreeSet::new();
            for (host, provider) in ancestors().take_while(|(_, p)| p.adapter.is_none()) {
                for (index, (field, (ty, _))) in provider.reads.iter().enumerate() {
                    if let Some(key) = field.strip_prefix("provide_")
                        && provider.getters.contains(field)
                        && !matches!(ty, Type::Rows | Type::Strings | Type::StringPairs)
                        && keys.insert(key)
                    {
                        site.script_context.push(key.to_owned());
                        site.context
                            .push(ruvue_view::ContextSource::Provider(host, index));
                    }
                }
            }
        }
        for (name, ty) in &child.inject {
            let getter = format!("provide_{name}");
            let Some((host, source, field)) = ancestors().find_map(|(id, provider)| {
                if provider.adapter.is_some() {
                    provider
                        .script_providers
                        .get(name)
                        .map(|f| (id, provider, f.as_deref()))
                } else {
                    provider.getters.contains(&getter).then_some((
                        id,
                        provider,
                        Some(getter.as_str()),
                    ))
                }
            }) else {
                if child.optional.contains(name) {
                    site.context.push(ruvue_view::ContextSource::Absent(*ty));
                    continue;
                }
                return Err(Error::new(
                    n.byte,
                    format!("Missing context provider {getter}"),
                ));
            };
            let field = field.ok_or_else(|| {
                Error::new(n.byte, format!("Expected a scalar ref for context {name}"))
            })?;
            if source.reads[field].0 != *ty {
                return Err(Error::new(
                    n.byte,
                    format!("Wrong context type for {getter}"),
                ));
            }
            site.context.push(ruvue_view::ContextSource::Provider(
                host,
                source.reads.keys().position(|k| k == field).unwrap(),
            ));
        }
        let mut props = BTreeMap::new();
        if let Some((owner, attrs)) = spread {
            self.scope.site = owner;
            for a in std::mem::take(attrs) {
                let key = kebab(&a.name).replace('-', "_");
                let Some((port, (_, &ty))) = child
                    .props
                    .iter()
                    .enumerate()
                    .find(|(_, (k, _))| **k == key)
                else {
                    attrs.push(a);
                    continue;
                };
                if a.role != Role::Binding || child.models.contains(&key) {
                    attrs.push(a);
                    continue;
                }
                let name = a.value.trim();
                let (field, actual) = if child.optional.contains(&key) {
                    self.field(&format!("$optional.{name}"), a.byte)
                        .or_else(|_| self.field(name, a.byte))?
                } else {
                    self.field(name, a.byte)?
                };
                if ty != actual {
                    return Err(Error::new(a.byte, "Scoped slot prop type mismatch"));
                }
                site.context.push(ruvue_view::ContextSource::SlotProp {
                    port,
                    site: owner,
                    field,
                });
                props.insert(key, Expr::Const(Scalar::Absent(ty)));
            }
            self.scope.site = parent;
        }
        let mut handlers = vec![];
        let mut explicit_models = Vec::new();
        let explicit_update = |key: &str| {
            let event = format!("update-{}", key.replace('_', "-"));
            let ty = *child.props.get(key)?;
            let (_, args) = child.emits.get(&event)?;
            (args.as_slice() == [ty]).then_some(event)
        };
        for a in &n.attributes {
            if a.name == "key" || matches!(a.role, Role::Condition | Role::Repeat) {
                continue;
            }
            if a.role == Role::Reference {
                let owner = self.current();
                if owner.adapter.is_some() {
                    if !owner.script_refs.contains(&a.value) {
                        return Err(Error::new(
                            a.byte,
                            "Declare the component ref with useTemplateRef",
                        ));
                    }
                } else if !owner.refs.contains_key(&a.value) {
                    return Err(Error::new(a.byte, "Declare component refs in struct Refs"));
                }
                if owner
                    .refs
                    .get(&a.value)
                    .is_some_and(|(_, fields)| fields != &child.exposed)
                {
                    return Err(Error::new(
                        a.byte,
                        "Reference snapshot must match child Exposed fields",
                    ));
                }
                if site.depth != self.plan.sites[parent].depth {
                    return Err(Error::new(
                        a.byte,
                        "Repeated component refs require a row-local owner",
                    ));
                }
                if site.reference.replace(a.value.clone()).is_some()
                    || self
                        .plan
                        .sites
                        .iter()
                        .any(|s| s.parent == parent && s.reference.as_ref() == Some(&a.value))
                {
                    return Err(Error::new(a.byte, "Duplicate Rust component ref"));
                }
                continue;
            }
            if a.role == Role::Event {
                let declared = a.emit_name();
                if let Some(model) = declared.strip_prefix("update:") {
                    let key = kebab(model).replace('-', "_");
                    if !child.models.contains(&key) && explicit_update(&key).is_none() {
                        return Err(Error::new(
                            a.byte,
                            "An automatic @update event requires a matching Models field or scalar Props field with a matching Update emit",
                        ));
                    }
                    handlers.push((
                        a,
                        format!("update-{}", key.replace('_', "-")),
                        vec![child.props[&key]],
                    ));
                    continue;
                }
                let event = kebab(declared);
                let (_, args) = child
                    .emits
                    .get(&event)
                    .ok_or_else(|| Error::new(a.byte, format!("Unknown event {}", a.name)))?;
                let mut payload = args.clone();
                // Array-form defineEmits declares names only. A bare Rust
                // listener supplies the scalar contract for this site, never
                // for the compiled module or for an explicitly typed tuple.
                if child.script_untyped_events.contains(&event)
                    && let Some(action) = self.current().actions.get(a.value.trim())
                    && !action.args.is_empty()
                {
                    payload.clone_from(&action.args);
                    site.script_payloads.insert(event.clone(), payload.clone());
                }
                handlers.push((a, event, payload));
                continue;
            }
            let key = if a.role == Role::Model && a.name.is_empty() {
                "model_value".to_string()
            } else {
                kebab(&a.name).replace('-', "_")
            };
            let ty = *child
                .props
                .get(&key)
                .ok_or_else(|| Error::new(a.byte, format!("Unknown prop {key} on {}. Declare a scalar Props field or use a supported root attribute", n.tag)))?;
            let value = match a.role {
                Role::Model if child.models.contains(&key) => {
                    let target = self.writable(&a.value, ty, a.byte)?;
                    let field = child.port_field(&key);
                    site.models.insert(field, target);
                    self.parse_expr(&a.value, a.byte)?
                }
                Role::Model if explicit_update(&key).is_some() => {
                    let target = self.writable(&a.value, ty, a.byte)?;
                    explicit_models.push((explicit_update(&key).unwrap(), target, ty));
                    self.parse_expr(&a.value, a.byte)?
                }
                // Bound numeric literals take their type from the declared prop.
                // Do not coerce expressions or writable model references.
                Role::Binding
                    if matches!(ty, Type::F32 | Type::F64)
                        && a.value.trim().parse::<f64>().is_ok_and(f64::is_finite) =>
                {
                    let number = a.value.trim().parse::<f64>().unwrap();
                    if ty == Type::F32 {
                        if !(number as f32).is_finite() {
                            return Err(Error::new(a.byte, "Expected finite f32"));
                        }
                        Expr::Const(Scalar::F32(number as f32))
                    } else {
                        Expr::Const(Scalar::F64(number))
                    }
                }
                Role::Binding
                    if child.optional.contains(&key)
                        && self.local(a.value.trim()).is_none()
                        && let Ok((field, _)) =
                            self.field(&format!("$optional.{}", a.value.trim()), a.byte) =>
                {
                    Expr::Read(field)
                }
                Role::Binding
                    if ty == Type::Strings
                        && self.local(a.value.trim()).is_none()
                        && let Ok((field, _)) =
                            self.field(&format!("$strings.{}", a.value.trim()), a.byte) =>
                {
                    Expr::Read(field)
                }
                Role::Binding => self.parse_expr(&a.value, a.byte)?,
                Role::Literal if matches!(ty, Type::Strings | Type::StringPairs) => {
                    return Err(Error::new(
                        a.byte,
                        "Bind a typed collection rather than a literal",
                    ));
                }
                Role::Literal if !child.models.contains(&key) => Expr::Const(match ty {
                    Type::String => Scalar::String(a.value.clone()),
                    Type::F32 => Scalar::F32(
                        a.value
                            .parse()
                            .map_err(|_| Error::new(a.byte, "Expected f32"))?,
                    ),
                    Type::F64 => Scalar::F64(
                        a.value
                            .parse()
                            .map_err(|_| Error::new(a.byte, "Expected f64"))?,
                    ),
                    Type::Bool if a.value.is_empty() => Scalar::Bool(true),
                    Type::Bool => Scalar::Bool(
                        a.value
                            .parse()
                            .map_err(|_| Error::new(a.byte, "Expected boolean"))?,
                    ),
                    _ => Scalar::Int(
                        a.value
                            .parse()
                            .map_err(|_| Error::new(a.byte, "Expected i32"))?,
                    ),
                }),
                _ => {
                    return Err(Error::new(
                        a.byte,
                        "Use v-model for Models and attributes for Props",
                    ));
                }
            };
            self.check(&value, ty, a.byte)?;
            if props.insert(key, value).is_some() {
                return Err(Error::new(a.byte, "Duplicate prop"));
            }
        }
        for k in child.props.keys() {
            site.props.push(
                props
                    .remove(k)
                    .or_else(|| {
                        child
                            .optional
                            .contains(k)
                            .then(|| Expr::Const(Scalar::Absent(child.props[k])))
                    })
                    .ok_or_else(|| Error::new(n.byte, format!("Missing prop {k}")))?,
            );
        }
        for key in &child.models {
            let field = child.port_field(key);
            let event = format!("update-{}", key.replace('_', "-"));
            if let Some((_, args)) = child.emits.get(&event)
                && args.as_slice() != [child.props[key]]
            {
                return Err(Error::new(
                    n.byte,
                    format!("{event} must carry one matching model value"),
                ));
            }
            let listener = handlers.iter().any(|(_, name, _)| name == &event);
            let port = child.props.keys().position(|k| k == key).unwrap();
            if !site.models.contains_key(&field)
                && (!listener || matches!(site.props[port], Expr::Const(Scalar::Absent(_))))
            {
                site.local_models.insert(field, port);
            }
            site.model_events.insert(event, field);
        }
        for (a, name, args) in handlers {
            if let Some(action) = self.current().actions.get(a.value.trim())
                && action.event_record.as_ref() != self.modules[module - 1].event_records.get(&name)
            {
                return Err(Error::new(
                    a.byte,
                    "Component event record fields must match the emitted record",
                ));
            }
            // Bare Rust component methods consume the entire emitted tuple.
            // Explicit calls can ignore it or project its first argument via $event.
            if let Some(action) = self.current().actions.get(a.value.trim())
                && action.args.len() != args.len()
            {
                return Err(Error::new(
                    a.byte,
                    format!(
                        "Component event {name} supplies {} arguments. Use an explicit call to select arguments",
                        args.len()
                    ),
                ));
            }
            self.scope.forwarded = self.modules[module - 1].forwarded.get(&name).cloned();
            let crate::event_binding::EmitModifiers {
                once,
                prevent,
                stop,
            } = a
                .emit_modifiers(matches!(self.scope.forwarded, Some((0, _))))
                .map_err(|reason| Error::new(a.byte, reason))?;
            let handler = self.handler(setup, &a.value, &args, a.byte)?;
            if prevent || stop {
                let event = self
                    .plan
                    .events
                    .get_mut(&handler)
                    .ok_or_else(|| Error::new(a.byte, "Expected component event handler"))?;
                event.prevent_default = prevent;
                event.stop_propagation = stop;
            }
            let name = if once { format!("{name}.once") } else { name };
            if site.listeners.insert(name, handler).is_some() {
                return Err(Error::new(a.byte, "Duplicate Rust component listener"));
            }
            self.scope.forwarded = None;
        }
        // Explicit Props remain read-only. Lower v-model to a parent assignment
        // before its optional observer, leaving standalone props untouched.
        for (event, target, ty) in explicit_models {
            let next = site.listeners.remove(&event);
            let handler = self.register(
                setup,
                String::new(),
                vec![Expr::Local(self.local_count(), ty)],
                Some(target),
                next,
            );
            site.listeners.insert(event, handler);
        }
        let id = self.plan.sites.len();
        self.plan.sites.push(site);
        self.push(
            setup,
            Slot {
                site: parent,
                guard: self.scope.guard,
                expr: Expr::Const(Scalar::Bool(true)),
                ty: Type::Bool,
                write: None,
                mount: Some(id),
                each: None,
            },
            ValueType::Bool,
        );
        Ok(id)
    }
}
fn lower_choice(n: &mut UiNode, role: &str, radio: bool) {
    n.tag = "div".into();
    if role != "switch" {
        let class = if radio {
            "rvRadioDefault"
        } else {
            "rvCheckboxDefault"
        };
        if let Some(a) = n.attributes.iter_mut().find(|a| a.spelling == "class") {
            a.value = format!("{class} {}", a.value)
        } else {
            n.attributes.push(attr("class", class, n.byte));
        }
    }
}
fn attr(key: &str, value: &str, byte: usize) -> Attribute {
    let (role, name) = match key.as_bytes()[0] {
        b'@' => (Role::Event, &key[1..]),
        b':' => (Role::Binding, &key[1..]),
        _ => (Role::Literal, key),
    };
    Attribute {
        role,
        name: name.into(),
        value: value.into(),
        spelling: key.into(),
        byte,
    }
}
pub(crate) fn value_type(t: Type) -> ValueType {
    match t {
        Type::String => ValueType::String,
        Type::Bool => ValueType::Bool,
        Type::Int => ValueType::Int,
        Type::F32 | Type::F64 => ValueType::Float,
        Type::Strings => ValueType::List(Box::new(ValueType::String)),
        Type::StringPairs | Type::Rows => ValueType::List(Box::new(ValueType::Inferred)),
    }
}
/// Register the entire import graph independently of which tags are mounted.
pub fn load_children(c: &mut Component, path: &Path, resolver: &Resolver) -> Result<()> {
    let Some(root) = &mut c.rust else {
        return Ok(());
    };
    root.path = path.to_owned();
    if !root.inject.is_empty() {
        return Err(Error::new(
            root.offset,
            "An application root cannot require Inject",
        ));
    }
    if !root.props.is_empty() {
        return Err(Error::new(
            root.offset,
            "An application root cannot require Props or Models",
        ));
    }
    load_library(c, path, resolver)
}
fn identify_module(module: &mut Module, resolver: &Resolver) -> Result<()> {
    use sha2::{Digest, Sha256};
    let owner = resolver
        .package(&module.path)
        .map_err(|e| Error::new(module.offset, e))?;
    let path = module
        .path
        .strip_prefix(&owner.root)
        .unwrap_or(&module.path)
        .to_string_lossy()
        .replace('\\', "/");
    let mut hash = Sha256::new();
    hash.update(&owner.rust_identity);
    hash.update([0]);
    hash.update(path);
    // The view binds to a module and its declared ABI. The linked library
    // symbol additionally guards against stale generated implementations.
    module.view_identity = format!("module_{:x}", hash.clone().finalize());
    hash.update([0]);
    hash.update(module.source.replace("\r\n", "\n"));
    module.factory = format!("__factory_{:x}", hash.finalize());
    Ok(())
}

pub fn load_library(c: &mut Component, path: &Path, resolver: &Resolver) -> Result<()> {
    let Some(root) = &mut c.rust else {
        return Ok(());
    };
    root.path = path.to_owned();
    identify_module(root, resolver)?;
    let mut files = BTreeMap::from([(path.to_owned(), 0usize)]);
    let mut pending = root
        .imports
        .values()
        .map(|n| (0usize, n.clone()))
        .collect::<BTreeSet<_>>();
    while let Some((owner, name)) = pending.pop_first() {
        let parent = if owner == 0 {
            &*root
        } else {
            &root.modules[owner - 1]
        };
        let dir = parent.path.parent().unwrap_or(Path::new("."));
        let (file, library) = if parent.adapter.is_some() && !name.contains("::") {
            (
                resolver
                    .resolve(dir, ResourceKind::Component, &name)
                    .map_err(|e| Error::new(parent.offset, e))?,
                String::new(),
            )
        } else if let Some((dep, public)) = name.split_once("::") {
            let package = resolver
                .package(dir)
                .map_err(|e| Error::new(parent.offset, e))?;
            let alias = package
                .rust_names
                .iter()
                .find_map(|(alias, key)| (key == dep).then_some(alias.as_str()))
                .unwrap_or(dep);
            let spec = ComponentImport {
                alias: None,
                imported: Some(public.into()),
                source: alias.into(),
                byte: parent.offset,
            };
            let file = resolver
                .component(dir, &spec)
                .map_err(|e| Error::new(parent.offset, e))?;
            let library = if parent.library.is_empty() {
                format!("::{dep}")
            } else {
                parent.library.clone()
            };
            (file, library)
        } else {
            let child = ["rv", "vue", "ruvue"]
                .into_iter()
                .map(|ext| format!("./{name}.{ext}"))
                .find(|file| dir.join(file).is_file())
                .ok_or_else(|| {
                    Error::new(parent.offset, format!("Missing sibling component {name}"))
                })?;
            (
                resolver
                    .resolve(dir, ResourceKind::Component, &child)
                    .map_err(|e| Error::new(parent.offset, e))?,
                parent.library.clone(),
            )
        };
        let id = files.get(&file).copied().unwrap_or(root.modules.len() + 1);
        let target = if owner == 0 {
            &mut *root
        } else {
            &mut root.modules[owner - 1]
        };
        if id != 0 {
            target.module_ids.insert(name, id);
        }
        if files.insert(file.clone(), id).is_some() {
            continue;
        }
        let dir = file.parent().unwrap();
        let src =
            std::fs::read_to_string(&file).map_err(|e| Error::new(root.offset, e.to_string()))?;
        let mut component = compile_with_resolver(&src, dir, resolver).map_err(|mut e| {
            if e.file.is_none() {
                e.file = Some(file.clone())
            }
            e
        })?;
        if component.rust.is_none()
            && (!component.setup.code.trim().is_empty()
                || !component.setup.component_imports.is_empty()
                || !component.setup.interface.properties.is_empty())
        {
            super::adapter::adapt(&mut component, dir, resolver, true).map_err(|mut e| {
                e.file = Some(file.clone());
                e
            })?;
        }
        let mut m = match component.rust.take() {
            Some(m) => m,
            None if component.setup.code.trim().is_empty()
                && component.setup.component_imports.is_empty() =>
            {
                Module::default()
            }
            _ => {
                return Err(Error::new(
                    root.offset,
                    format!("Expected a Rust or static child: {}", file.display()),
                ));
            }
        };
        pending.extend(m.imports.values().map(|n| (id, n.clone())));
        c.setup.files.extend(component.setup.files);
        c.setup.files.push(file.clone());
        c.imported_apis.insert(file.clone(), component.api);
        m.path = file;
        m.library = library;
        identify_module(&mut m, resolver)?;
        component.root.root = false;
        fn mark(node: &mut UiNode, id: usize, path: &Path) {
            node.scopes = vec![id];
            // Byte offsets of inline styles are unique only within one file.
            for a in &mut node.attributes {
                if a.spelling.starts_with("$inline") {
                    a.value.push_str(&format!("x{id}"));
                }
            }
            if node.tag == "img" {
                node.origin = Some(path.into());
            }
            for child in &mut node.children {
                mark(child, id, path);
            }
        }
        mark(&mut component.root, id, &m.path);
        m.template = Some(component.root);
        let source = std::sync::Arc::new(m.path.clone());
        for mut rule in component.styles {
            rule.component_source = Some(source.clone());
            if rule.class.starts_with("!rvInline") {
                rule.class.push_str(&format!("x{id}"));
            }
            if rule.scope.is_some() {
                rule.scope = Some(id);
            }
            c.styles.push(rule);
        }
        root.modules.push(m);
    }
    Ok(())
}

impl Module {
    pub fn disclosure_bindings(&mut self, setup: &mut Setup, initial: bool) -> (String, String) {
        let id = self.plan.slots.len();
        let open = self.push(
            setup,
            Slot {
                site: self.scope.site,
                guard: self.scope.guard,
                expr: Expr::Disclosure(id, initial),
                ty: Type::Bool,
                write: None,
                mount: None,
                each: None,
            },
            ValueType::Bool,
        );
        setup.interface.properties.get_mut(&open).unwrap().access = Access::Private;
        let toggle = self.register(
            setup,
            String::new(),
            vec![],
            Some(Target::ToggleDisclosure(id)),
            None,
        );
        (open, toggle)
    }
    pub fn select_bindings(
        &mut self,
        setup: &mut Setup,
        model: &str,
        data: Vec<(String, String, bool)>,
        default: Option<usize>,
        (routed, named, controlled): (bool, bool, bool),
        at: usize,
    ) -> Result<SelectBindings> {
        use ruvue_view::{SelectAction::*, Selection};
        let base = model
            .strip_prefix("rvView")
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|i| self.plan.slots.get(i))
            .cloned()
            .ok_or_else(|| Error::new(at, "Expected a Rust select model"))?;
        let field = if controlled {
            let Expr::Read(field) = base.expr else {
                return Err(Error::new(at, "Expected a string field for select :value"));
            };
            field
        } else if let Some(Target::Field(field)) = base.write {
            field
        } else {
            return Err(Error::new(at, "Expected writable select field"));
        };
        let slot = self.plan.slots.len();
        let initial = default.map(|i| data[i].0.clone());
        let mut bind = |read, ty| {
            self.push(
                setup,
                Slot {
                    expr: Expr::Select {
                        field,
                        slot,
                        read,
                        initial: initial.clone(),
                    },
                    ty,
                    write: None,
                    ..base.clone()
                },
                value_type(ty),
            )
        };
        let shown = bind(Selection::Label(data.clone()), Type::String);
        // Project the live selection, including reset and capture-stopped changes.
        // Only the first, empty-valued direct option is a placeholder.
        let validity = bind(
            Selection::Validity(
                data.iter()
                    .enumerate()
                    .filter(|(i, o)| *i != 0 || !o.0.is_empty())
                    .map(|(_, o)| o.0.clone())
                    .collect(),
            ),
            Type::String,
        );
        let entry = named.then(|| {
            bind(
                Selection::Entry(data.iter().filter(|o| !o.2).map(|o| o.0.clone()).collect()),
                Type::String,
            )
        });
        let open = bind(Selection::Open, Type::Bool);
        let proposal = routed.then(|| {
            let selection = if controlled {
                Selection::ControlledProposal(data.iter().map(|v| v.0.clone()).collect())
            } else {
                Selection::Proposal
            };
            bind(selection, Type::String)
        });
        let selected = data
            .into_iter()
            .map(|(v, _, _)| bind(Selection::Selected(v), Type::Bool))
            .collect::<Vec<_>>();
        setup.interface.properties.get_mut(&open).unwrap().access = Access::Private;
        let selection = proposal.map(|field| {
            let mut finish = |accept| {
                let key = self.register(
                    setup,
                    String::new(),
                    vec![],
                    Some(Target::Select(
                        slot,
                        if controlled { Restore } else { Apply(accept) },
                    )),
                    None,
                );
                self.plan.events.get_mut(&key).unwrap().site = base.site;
                key
            };
            [field, finish(true), finish(false)]
        });
        let mut action = |a| {
            let key = self.register(
                setup,
                String::new(),
                vec![],
                Some(Target::Select(slot, a)),
                if matches!(a, Reset(_)) {
                    None
                } else {
                    selection.as_ref().map(|s| s[1].clone())
                },
            );
            self.plan.events.get_mut(&key).unwrap().site = base.site;
            key
        };
        let events = [
            ("click", Toggle),
            ("keydown.down.prevent", Next),
            ("keydown.right.prevent", Next),
            ("keydown.up.prevent", Previous),
            ("keydown.left.prevent", Previous),
            ("keydown.page-up.prevent", PageUp),
            ("keydown.page-down.prevent", PageDown),
            ("keydown.home.prevent", First),
            ("keydown.end.prevent", Last),
            ("keydown.tab", Close),
        ]
        .into_iter()
        .map(|(k, a)| (k, action(a)))
        .collect();
        let options = selected
            .into_iter()
            .enumerate()
            .map(|(i, s)| (s, action(Pick(i))))
            .collect();
        Ok(SelectBindings {
            entry,
            validity,
            reset: action(Reset(default)),
            open,
            shown,
            events,
            options,
            close: action(Close),
            selection,
        })
    }
}
