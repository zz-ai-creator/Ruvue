if let Some(changes)=&mut self.provider_changes {
    let mut fields=Vec::new();
    if let Some(p)=&prev {
        if p.text!=d.text || p.sections!=d.sections {fields.push("text");}
        if p.state!=d.state {fields.push("state");}
        if p.variant!=variant || p.inline!=d.inline {fields.push("style");}
        if p.readonly!=d.readonly {fields.push("readonly");}
        if p.label!=d.label {fields.push("label");}
        if p.invalid!=d.invalid {fields.push("invalid");}
    }else{fields.push("mount");}
    if !fields.is_empty(){changes.insert(d.key.clone(),fields);}
}
