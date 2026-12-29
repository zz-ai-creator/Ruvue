//! Specialization of the shared emitter for serial, software-only previews.
//! Runs before appending user code. Desktop watch keeps its candidate projection.
pub(super) fn specialize(mut host: String, load: &mut String) -> String {
    let start = load.find("static DOCUMENT:").unwrap();
    let end = load.find("// Drop the document guard").unwrap();
    load.replace_range(start..end, include_str!("offline.inc"));
    *load=load.replace("// @symbols","")
        .replace("type Output=&'static str;","type Output=&'d str;")
        .replace("{symbol(self)}","{self}")
        .replace("title: &'static str","title: String")
        .replace("title:symbol(&data.title)","title:data.title")
        .replace("ViewTable<&'static str>", "ViewTable<String>")
        .replace("tags:table(data.nodes.iter().map(|n|symbol(&n.tag)))","tags:table(data.nodes.iter().map(|n|n.tag.clone()))")
        .replace("fn development_title()->&'static str {document().title}","")
        .replace("adapter: Option<String>","adapter: Option<std::sync::Arc<str>>")
        .replace("adapter:bridge.adapter,","adapter:bridge.adapter.map(Into::into),")
        .replace("table(bridge.slots.iter().map(Bind::bind))","bridge.slots.into()")
        .replace("table(bridge.arrays.iter().map(Bind::bind))","bridge.arrays.into()")
        .replace("HashMap<&'static str, &'static str>", "HashMap<String,String>")
        .replace("handlers.insert(symbol(s),symbol(&name))","handlers.insert(s.to_owned(),name)")
        .replace("fn handler(name: &str) -> &'static str {\n    document().handlers[name]","fn handler(name: &str) -> String {\n    document().handlers[name].clone()")
        .replace("fn main() {",r#"fn main() {
            if std::env::args().nth(1).as_deref()==Some("--offline-batch") {
                if let Err(error)=offline_batch(){eprintln!("{error}"); std::process::exit(2)}
                return
            }"#)
        .replace("fn templates() -> ViewTable<Template> {\n    let doc=document();","fn templates(doc:&Document) -> ViewTable<Template<'_>> {")
        .replace("template(node,blocks", "template(doc,node,blocks")
        .replace("fn template(node:&rvui::Node,block:std::rc::Rc<TemplateBlock>)->Template{","fn template<'d>(doc:&'d Document,node:&'d rvui::Node,block:std::rc::Rc<TemplateBlock<'d>>)->Template<'d>{")
        .replace("    let doc=document();\n    let source=node.", "    let source=node.")
        .replace("let key=symbol(key);","let key=key.clone();")
        .replace("src: image.literal.bind()", "src: image.literal.clone()");
    // Borrow all template strings from the input, including nested binding tables.
    let first = host.find("struct Template {").unwrap();
    let last = host[first..].find("fn radio_owner").unwrap() + first;
    let template = host[first..last]
        .replace("&'static str", "&'d str")
        .replace("struct Template {", "struct Template<'d> {")
        .replace("struct TemplateBlock {", "struct TemplateBlock<'d> {")
        .replace(
            "std::rc::Rc<TemplateBlock>",
            "std::rc::Rc<TemplateBlock<'d>>",
        )
        .replace(
            "impl std::ops::Deref for Template {",
            "impl<'d> std::ops::Deref for Template<'d> {",
        )
        .replace(
            "type Target=TemplateBlock;",
            "type Target=TemplateBlock<'d>;",
        )
        .replace("->&TemplateBlock {", "->&TemplateBlock<'d> {");
    host.replace_range(first..last, &template);
    host.replace("impl Template {", "impl Template<'_> {")
        // Preview documents can be replaced between requests. Only edited
        // keys need to survive the borrow of the document or the live tree.
        .replace(
            "fn set_scalar(&mut self, name: &'static str,",
            "fn set_scalar(&mut self, name: &str,",
        )
        .replace("scalars: Vec<&'static str>", "scalars: Vec<String>")
        .replace(".scalars.push(name);", ".scalars.push(name.to_owned());")
        .replace(
            "for &path in &changes.scalars {",
            "for path in changes.scalars.iter().map(String::as_str) {",
        )
        .replace(
            "set_scalar(document().slots[index],",
            "set_scalar(&document().slots[index],",
        )
        // The preview owns borrowed class names. Share only the style proof
        // and read the actual field from the occurrence on each paint.
        .replace(
            "let class=t.class_fields.first().copied();",
            "let class=None;",
        )
        .replace(
            "let classes = match slot.class {",
            "let classes = match t.class_fields.first().copied() {",
        )
        .replace("struct Live {", "struct Live<'d> {")
        .replace("impl Live {", "impl<'d> Live<'d> {")
        .replace("ViewTable<Template>", "ViewTable<Template<'d>>")
        .replace("struct FlatRows {", "struct FlatRows<'d> {")
        .replace("Option<FlatRows>", "Option<FlatRows<'d>>")
        .replace(
            "HashMap<Handle, (&'static str, usize)>",
            "HashMap<Handle, (&'d str, usize)>",
        )
        .replace(
            "scope: Vec<Option<&'static str>>",
            "scope: Vec<Option<&'d str>>",
        )
        .replace("fn new() -> Self {Self::with_specs(templates())}", "")
        .replace("live: &'a Live,", "live: &'a Live<'a>,")
        .replace(
            "Iterator<Item=&'static str> + 'a",
            "Iterator<Item=&'a str> + 'a",
        )
        .replace("struct Preview {", "struct Preview<'d> {")
        .replace("impl Preview {", "impl<'d> Preview<'d> {")
        .replace("impl Drop for Preview {", "impl Drop for Preview<'_> {")
        .replace("    live: Live,", "    live: Live<'d>,")
        .replace(
            "fn new(opts: &Json)",
            "fn new(doc:&'d Document, opts: &Json)",
        )
        .replace(
            "live: Live::new(),",
            "live: Live::with_specs(templates(doc)),",
        )
        .replace("// @preview_owner", "let owner=document();")
        .replace("Preview::new(&opts)", "Preview::new(&owner,&opts)")
        .replace(
            "fn element_type(&self, index: usize) -> &'static str",
            "fn element_type(&self, index: usize) -> &str",
        )
        .replace("document().tags[index]", "&self.live.doc.tags[index]")
        .replace("struct Live<'d> {", "struct Live<'d> {\n    doc:Owner,")
        .replace(
            "            specs,\n",
            "            doc:document(), specs,\n",
        )
        .replace(
            "let name = document().slots[i];",
            "let doc=document();let name = doc.slots[i].as_str();",
        )
        .replace(
            "document().arrays.contains(&name)",
            "doc.arrays.iter().any(|s|s==name)",
        )
        .replace(
            "document().slots[index].into()",
            "document().slots[index].clone()",
        )
        .replace(
            "document().slots.iter().position(|&s|",
            "document().slots.iter().position(|s|",
        )
        .replace(
            "let worker=Worker::mount(move |inputs|",
            "let owner=document(); let worker=Worker::mount(move |inputs|",
        )
        .replace("&document().plan,", "&owner.plan,")
        .replace(
            "type ImageFile = (&'static str,",
            "type ImageFile = (String,",
        )
        .replace("src: Option<&'static str>", "src: Option<String>")
        .replace("cache.load(key, &bytes)", "cache.load(&key, &bytes)")
        .replace("spec.src.or(", "spec.src.as_deref().or(")
        .replace(
            "fn drag_image_uri<'a>(spec: &Template,",
            "fn drag_image_uri<'a>(spec: &'a Template,",
        )
        .replace("image.src.or(", "image.src.as_deref().or(")
        .replace(
            "slot.src.as_str(), |p| p.0)",
            "slot.src.as_str(), |p| p.0.as_str())",
        )
}
