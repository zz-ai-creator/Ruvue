        // Index only subscribed nodes, including transparent scroll containers.
        let mut clips=std::collections::HashMap::new();
        for key in &live.layout_keys {
            if live.specs[key.0].viewport_event.is_some() {
                if let Some(node)=live.mounted.get(key) {
                    clips.insert(node.handle,[0i32;4]);
                }
            }
        }
        if !clips.is_empty() {
            let mut remaining=clips.len();
            for draw in scene.display_list() {
                if let Some(edges)=clips.get_mut(&draw.node) {
                    *edges=draw.clip.edges();
                    remaining-=1;
                    if remaining==0 {break;}
                }
            }
        }
