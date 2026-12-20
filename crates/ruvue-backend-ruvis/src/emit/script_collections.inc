
type Labels = Rc<RefCell<BTreeMap<[usize;2],String>>>;
type Rows = BTreeMap<u32,(usize,String)>;
enum Store {
    List(Rc<RefCell<Rows>>,Vec<(u64,f32)>,Vec<f64>),
    Grid(Labels,usize),
}
impl Ports {
    pub(super) fn record(&mut self,reply:&R){
        if self.profiling{
            self.requests+=1;
            if matches!(reply,R::Cancelled|R::Rejected|R::Unsupported){self.failures+=1;}
        }
    }
    pub(super) fn sample(&mut self,s:&Scene,stats:&ui::Stats,live:&Live,present:Option<std::time::Duration>){
        if !self.profiling{return}
        let ns=|d:std::time::Duration| d.as_nanos().min(u64::MAX as u128) as u64;
        self.report=Some(payload!({
            "requests":self.requests,"failures":self.failures,"frame":self.frame+1,"mounted":live.mounted.len(),
            "resources":{"textEntries":s.text_cache_entries(),"softwareBytes":s.render_cache_bytes(),"pendingImages":live.images.pending()},
            "layoutPasses":stats.layout_passes,"collected":stats.collected,
            "ns":{"layout":ns(stats.layout_time),"compute":ns(stats.compute_time),"collect":ns(stats.collect_time),
            "paint":ns(stats.paint_time),"textPaint":ns(stats.text_paint_time),"present":present.map(ns)}
        }));
    }
}
fn row_text(t:String)->Visual{Visual::Text(t,14.,400,ui::Ink::Accent)}
fn collection(s:&mut Scene,h:Handle,slot:&mut Slot,cmd:app::Collection)->Option<(R,bool)>{
    use app::Collection::*;
    let applied=Some((R::Applied,true));
    let moved=|b|Some((if b{R::Applied}else{R::Unchanged},b));
    match cmd{
        Rows(rows)=>{
            let mut items=Vec::with_capacity(rows.len());
            let mut offsets=Vec::with_capacity(rows.len());
            let mut labels=BTreeMap::new();
            let mut y=0.;
            for (key,height,label) in rows {
                labels.insert(key,(items.len(),label));
                offsets.push(y);
                items.push((u64::from(key),height));
                y+=f64::from(height);
            }
            match &mut slot.collection {
                None=>{
                    let current=Rc::new(RefCell::new(labels));
                    let provider=current.clone();
                    s.keyed_list(h,&items,move |scene,row,k|{
                        let text=provider.borrow().get(&(k as u32)).ok_or(ui::Error::Invalid)?.1.clone();
                        scene.apply(vec![ui::Change::Visual(row,row_text(text))])
                    }).ok()?;
                    slot.collection=Some(Store::List(current,items,offsets));
                }
                Some(Store::List(current,keys,starts))=>{
                    let edits=labels.iter().filter_map(|(k,(_,v))|{
                        let row=s.keyed_row(h,u64::from(*k))?;
                        Some(ui::Change::Visual(row,row_text(v.clone())))
                    }).collect();
                    s.update_keyed(h,&items).ok()?;
                    *current.borrow_mut()=labels;
                    *keys=items;
                    *starts=offsets;
                    s.apply(edits).ok()?;
                }
                _=>return None,
            }
        }
        MeasureRows(changes)=>{
            let Store::List(labels,items,offsets)=slot.collection.as_mut()? else{return None};
            let labels=labels.borrow();
            let mut edits=Vec::with_capacity(changes.len());
            for (key,height) in changes {
                let i=labels.get(&key)?.0;
                let old=items[i].1;
                if old!=height {edits.push((i,old,height));}
            }
            if edits.is_empty(){return moved(false)}
            for &(i,_,height) in &edits {items[i].1=height;}
            // The renderer validates before replacing its index. Roll back our
            // staged heights too if the new extent is rejected.
            if s.update_keyed(h,items).is_err(){
                for (i,old,_) in edits {items[i].1=old;}
                return None;
            }
            let first=edits.iter().map(|e|e.0).min()?;
            let mut y=offsets[first];
            for (offset,&(_,height)) in offsets[first..].iter_mut().zip(&items[first..]) {
                *offset=y;
                y+=f64::from(height);
            }
        }
        Row(_)|Seek(_)|SeekIndex(_)=>{
            let Store::List(labels,order,offsets)=slot.collection.as_ref()? else{return None};
            let k=match cmd{Row(k)|Seek(k)=>k,SeekIndex(i)=>order.get(i)?.0 as u32,_=>return None};
            let labels=labels.borrow();
            let (index,_)=labels.get(&k)?;
            let offset=&offsets[*index];
            if matches!(cmd,Row(_)){
                return Some((R::Data(payload!({"key":k,"index":index,"offset":offset,"height":order[*index].1,"mounted":s.keyed_row(h,k.into()).is_some()})),false))
            }
            return moved(match cmd {
                SeekIndex(i)=>s.scroll_to_index(h,i,ui::ListAlign::Start),
                _=>s.scroll_to_key(h,u64::from(k),ui::ListAlign::Start)
            }.ok()?)
        }
        Grid{ref name,size,tracks}|MergedGrid{ref name,size,tracks,..}=>{
            if slot.collection.is_some(){return None}
            let mut g=ui::VirtualGrid::new(size[0],size[1],tracks[0],tracks[1]).ok()?;
            if let MergedGrid{merges,..}=cmd {
                g.merges=merges.into_iter().map(|[start,end]|ui::GridRange{start,end}).collect();
            }
            let cells=Labels::default();
            let provider=cells.clone();
            s.virtual_grid(h,name,g,move |p|provider.borrow().get(&p).cloned().unwrap_or_default()).ok()?;
            slot.collection=Some(Store::Grid(cells,0));
        }
        other=>{
            let Store::Grid(cells,bytes)=slot.collection.as_mut()? else{return None};
            let grid=s.grid(h)?;
            match other{
                Cells(mut changes)=>{
                    // Normalize before validation so two aliases cannot bypass duplicate checks.
                    for (p,_) in &mut changes {
                        if let Some(region)=grid.merges.iter().find(|r|r.contains(*p)){*p=region.start;}
                    }
                    let mut values=cells.borrow_mut();
                    let mut ranges=vec![];
                    let mut total=*bytes;
                    let mut seen=BTreeSet::new();
                    let mut count=values.len();
                    for (p,v) in &changes {
                        if (0..2).any(|a|p[a]>=grid.axes[a].count()){return None}
                        if !seen.insert(*p){return None}
                        if let Some(old)=values.get(p){total-=old.len();count-=1;}
                        if !v.is_empty(){count+=1;total+=v.len();}
                        ranges.push(ui::GridRange{start:*p,end:p.map(|x|x+1)});
                    }
                    if count>65536 || total>4194304{return None}
                    *bytes=total;
                    for (p,v) in changes {if v.is_empty(){values.remove(&p);}else{values.insert(p,v);}}
                    drop(values);
                    s.update_grid(h,&ranges).ok()?;
                }
                Freeze(p)=>s.freeze_grid(h,p).ok()?,
                Resize(axis,index,size)=>s.resize_grid_track(h,axis,index,size).ok()?,
                Reveal(p)=>return moved(s.reveal_grid_cell(h,p).ok()?),
                Select(range)=>s.select_grid(h,range.map(|[start,end]|ui::GridRange{start,end})).ok()?,
                Hit([x,y])=>return Some((R::Data(payload!({"hit":s.grid_hit(h,x,y)})),false)),
                Cell(p)=>{
                    let (_,label)=s.accessible_grid_cell(h,p)?;
                    let range=s.grid_selection(h).map(|r|[r.start,r.end]);
                    let tracks=[grid.axes[0].size(p[0])?,grid.axes[1].size(p[1])?];
                    return Some((R::Data(payload!({"address":p,"label":label,"mounted":s.grid_cell(h,p).is_some(),
                        "selection":range,"frozen":grid.frozen,"tracks":tracks})),false))
                }
                _=>return None,
            }
        }
    }
    applied
}
