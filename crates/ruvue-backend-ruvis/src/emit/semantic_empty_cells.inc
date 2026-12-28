// Keep existing paint order. Place structural boxes next to their closest
// preceding rendered sibling or ancestor in logical navigation order.
let mut views=views;
let mut positions=std::collections::HashMap::new();
for (i, (h,_)) in views.iter().enumerate(){positions.insert(*h,i+1);}
let mut pending=Vec::new();
let mut after=0;
for h in self.scene.semantic_order(){
    if let Some(&pos)=positions.get(&h){after=pos;continue;}
    // @retained_semantic_ancestor
    if matches!(self.scene.semantics(h),Some((_,Role::GridCell(_)|Role::GridColumnHeader(_))))
        && self.scene.scroll_layout_bounds(h).ok().flatten().is_some_and(|[_,_,w,t]| w==0. || t==0.){
        pending.push((after,h));
    }
}
if !pending.is_empty(){
    pending.sort_by_key(|&(i,_)|i);
    let mut filled=Vec::with_capacity(views.len()+pending.len());
    let mut it=views.into_iter();
    let mut consumed=0;
    for (pos,h) in pending{
        filled.extend(it.by_ref().take(pos-consumed));
        consumed=pos;
        filled.push((h,None));
    }
    filled.extend(it);
    views=filled;
}
