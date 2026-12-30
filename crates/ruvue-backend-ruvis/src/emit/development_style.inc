fn ink(v: Option<&str>) -> Option<ui::Ink> {
    let (kind, n) = v?.strip_suffix(')')?.split_once('(')?;
    let c = n.parse().unwrap();
    Some(if kind.ends_with("Rgba") {
        ui::Ink::Rgba(c)
    } else {
        ui::Ink::Rgb(c)
    })
}
fn text_ink(v: &ViewPaint) -> ui::Ink {
    v.text_alpha
        .map(ui::Ink::Rgba)
        .unwrap_or_else(|| ui::Ink::Rgb(v.color.unwrap_or(0x000000)))
}
fn background(v: &ViewPaint) -> Option<ui::Ink> {
    v.background
        .map(ui::Ink::Rgb)
        .or_else(|| v.alpha.map(ui::Ink::Rgba))
}
fn text_style(v: &ViewPaint) -> ui::TextStyle {
    let align = match v.align.as_deref() {
        Some("Center") => ui::TextAlign::Center,
        Some("Right") => ui::TextAlign::Right,
        None if matches!(v.layout.get("direction"),Some(rvui::LayoutValue::Literal(value)) if value=="Rtl") => ui::TextAlign::Right,
        _ => ui::TextAlign::Left,
    };
    ui::TextStyle {
        families: v.families.clone(),
        line_height: v.line,
        align,
        wrap: v.wrap,
        ellipsis: v.ellipsis,
    }
}
fn image_style(v: &ViewPaint) -> (ui::ImageFit, [f32; 2], f32, bool, Option<ui::Ink>) {
    let fit = match v.object_fit.as_deref() {
        Some("Cover") => ui::ImageFit::Cover,
        Some("Contain") => ui::ImageFit::Contain,
        Some("Natural") => ui::ImageFit::Natural,
        Some("ScaleDown") => ui::ImageFit::ScaleDown,
        _ => ui::ImageFit::Stretch,
    };
    let radius: Option<f32> = v.image_radius;
    (
        fit,
        v.object_position.unwrap_or([0.5, 0.5]),
        radius.unwrap_or_else(|| v.radii[0]),
        radius.is_some(),
        background(v),
    )
}
fn decode_style(v: &ViewPaint, literal: bool, style:Style) -> (Style, Visual, Extras, Effects) {
    let fx=&v.effects;
    let easing=fx.easing;
    let gradient=fx.gradient.as_ref().map(|g|ui::LinearGradient{
        start:g.start,end:g.end,
        from:ink(Some(&g.from)).unwrap(),
        to:ink(Some(&g.to)).unwrap(),
    });
    let transform=fx.transform.as_ref().map_or_else(ui::Affine::default,|m|ui::Affine{
        translate:m.translate,degrees:m.degrees,scale:m.scale,
    });
    let layer=|fill:&rvui::LayerFill|ui::LayerFill{
        field:match fill.field{
            rvui::LayerField::Linear(start,end)=>ui::Field::Linear{start,end},
            rvui::LayerField::Conic(center,turns)=>ui::Field::Conic{center,turns},
            rvui::LayerField::Radial(center,radii)=>ui::Field::Radial{center,radii},
        },
        stops:fill.stops.iter().map(|&(pos,rgba)|(pos,ui::Ink::Rgba(rgba))).collect(),
    };
    let effects=Effects{
        clip_polygon:fx.clip_polygon.clone(),
        empty_clip:fx.empty_clip,
        background_clip:fx.background_clip.map(|c| matches!(c, rvui::BackgroundClip::Content)),
        clip_inset:fx.clip_inset,
        text_fill:None,
        layers:css_layers(fx.underlays.iter().rev().chain(&fx.layer_background).map(layer).collect(),fx.layer_mask.as_ref().map(layer),
            fx.composite.filters.iter().map(|f|match f{
                rvui::LayerFilter::Shadow(offset,sigma,rgba)=>ui::Effect::Shadow(*offset,2.*sigma,ui::Ink::Rgba(*rgba)),
                rvui::LayerFilter::Blur(r)=>ui::Effect::Blur(*r),
                rvui::LayerFilter::Matrix(m)=>ui::Effect::ColorMatrix(*m),
            }).collect(),fx.composite.backdrop,fx.composite.blend),
        plan:fx.motion.clone().map(std::sync::Arc::new),
        overlay:fx.overlay,
        mask:fx.mask,
        gradient,
        z:fx.z,
        opacity:fx.opacity.unwrap_or(1.),
        transform,
        ink:text_ink(v),
        border_ns:fx.border_ns,color_ns:fx.color_ns,
        opacity_ns:fx.opacity_ns,transform_ns:fx.transform_ns,
        width_ns:fx.width_ns,height_ns:fx.height_ns,
        easing: easing.map(|x| {
            x.map_or(ui::Easing::Linear, |[a, b, c, d]| {
                ui::Easing::CubicBezier(a, b, c, d)
            })
        }),
    };
    let mut border = ink(v.border.as_deref());
    let sides=v.sides.iter();
    let colors = if sides.clone().any(|x| x.is_some()) {
        let default = *border.get_or_insert_with(|| text_ink(v));
        Some(std::array::from_fn(|i| {
            ink(v.sides[i].as_deref()).unwrap_or(default)
        }))
    } else {
        None
    };
    if literal {
        let effects = match background(v) {
            Some(ui::Ink::Rgba(c)) if c & 255 == 0 => effects,
            Some(c) => css_text_background(effects,c),
            None => effects,
        };
        return (
            style,
            Visual::Text(
                String::new(),
                v.size.unwrap_or(16.),
                v.weight.unwrap_or(400),
                text_ink(v),
            ),
            Extras::Text(text_style(v), v.visible_overflow, border, colors, v.radii),
            effects,
        );
    }
    let shadows = table(v.shadows.iter().map(|x| {
        let n = |i: usize| x[i].parse::<f32>().unwrap();
        ui::Shadow {
            x: n(0),
            y: n(1),
            blur: n(2),
            spread: n(3),
            color: ink(Some(&x[4])).unwrap(),
        }
    }));
    let radii: [f32; 4] = v.radii;
    let radius = if radii.iter().all(|r| *r == radii[0]) {
        radii[0]
    } else {
        0.
    };
    let visual = if let Some(svg) = v.svg.as_deref() {
        Visual::Picture(ui::Image::svg_for_web(svg.as_bytes()).expect("validated vector"))
    } else if let Some(color) = background(v) {
        Visual::Panel(color, radius)
    } else if gradient.is_some() || fx.layer_background.is_some()
        || effects.overlay.is_some()
        || border.is_some()
        || !shadows.is_empty()
        || v.inset_outline.is_some()
        || v.outer_outline.is_some()
        || !v.inset_shadows.is_empty()
    {
        Visual::Panel(ui::Ink::Rgba(0), radius)
    } else {
        Visual::Empty
    };
    let (shadow, layers) = if shadows.len() == 1 {
        (Some(shadows[0]), std::sync::Arc::from([]))
    } else {
        (None, shadows)
    };
    (
        style,
        visual,
        Extras::Panel(
            ui::Decoration {
                radii,
                border,
                shadow,
            },
            v.scroll,
            v.visible_overflow,
            colors,
            layers,
            v.themed_button,
        ),
        effects,
    )
}

// Formulae depend on the live viewport. Only an ordered literal prefix
// may be reused between variants and across resizes of this document.
fn layout_bases(styles:&[ViewPaint])->Vec<(usize,std::rc::Rc<Style>)>{
    let rows:Vec<Vec<_>>=styles.iter().map(|v|v.layout.iter().map_while(|(key,val)|{
        if let rvui::LayoutValue::Literal(raw)=val { Some((key,raw)) } else {None}
    }).collect()).collect();
    let mut bases=BTreeMap::new();
    rows.iter().zip(ruvue_runtime::view::pool::bases(&rows)).enumerate().map(|(i,(row,n))|{
        let base=bases.entry(&row[..n]).or_insert_with(||
            std::rc::Rc::new(patch_layout(Style::default(),styles[i].layout.iter().take(n),[0.,0.])));
        (n,base.clone())
    }).collect()
}
fn decode_layout(input:&rvui::Layout,vp:[f32;2],base:&(usize,std::rc::Rc<Style>))->Style {
    patch_layout((*base.1).clone(),input.iter().skip(base.0),vp)
}
fn patch_layout<'a>(mut s:Style,input:impl Iterator<Item=(&'a String,&'a rvui::LayoutValue)>, vp: [f32; 2]) -> Style {
    use ui::taffy::{Clear, Contain, Direction, Float, Overflow, TextAlign};
    macro_rules! choice {($v:expr,$ty:ident,$($name:ident),+)=>{match $v {$(stringify!($name)=>$ty::$name,)+_=>panic!("Invalid layout enum {}",$v)}}}
    macro_rules! measure {($v:expr,$($other:tt)*)=>{match $v.split_once('(').unwrap(){
        ("length",x)=>length(x.trim_end_matches(')').parse::<f32>().unwrap()),
        ("percent",x)=>percent(x.trim_end_matches(')').parse::<f32>().unwrap()),
        $($other)*
        _=>panic!("Invalid length {}",$v)
    }}}
    macro_rules! dimension {($v:expr)=>{measure!($v,
        ("auto",_)=>auto(),
        ("min_content",_)=>Dimension::min_content(),
        ("max_content",_)=>Dimension::max_content(),
        ("stretch",_)=>Dimension::stretch(),
        ("fit_content",_)=>Dimension::fit_content(),
        ("fit_content_px",x)=>Dimension::fit_content_px(x.trim_end_matches(')').parse().unwrap()),
        ("fit_content_percent",x)=>Dimension::fit_content_percent(x.trim_end_matches(')').parse().unwrap()),
    )}}
    macro_rules! track_size {($v:expr,$($extra:tt)*)=>{measure!($v,
        ("auto",_)=>auto(),
        ("min_content",_)=>min_content(),
        ("max_content",_)=>max_content(),
        $($extra)*
    )}}
    macro_rules! track {($v:expr)=>{track_size!($v,
        ("fit_content",x)=>fit_content(measure!(x,)),
        ("fr",x)=>fr(x.trim_end_matches(')').parse::<f32>().unwrap()),
    )}}
    for (key,value) in input {
        let computed;
        let v:&str=match value {
            rvui::LayoutValue::Grid(grid)=>{
                use rvui::GridValue;
                match grid {
                    GridValue::Names(groups)=>{
                        let names=groups.iter().map(|g|g.iter().map(|name|name.as_str().into()).collect()).collect();
                        if key=="grid_template_row_names"{s.grid_template_row_names=names;}
                        else{s.grid_template_column_names=names;}
                    }
                    GridValue::Areas(rows,cols,areas)=>{
                        s.grid_template_areas=Some(ui::taffy::GridTemplateAreas{
                            row_count:*rows,column_count:*cols,
                            areas:areas.iter().map(|(name,[t,l,b,r])|ui::taffy::GridTemplateArea{
                                name:name.as_str().into(),row_start:*t,column_start:*l,row_end:*b,column_end:*r
                            }).collect()
                        });
                    }
                    GridValue::Line(..)|GridValue::Span(..)=>{
                        let placement=match grid {
                            GridValue::Line(n,i)=>GridPlacement::NamedLine(n.as_str().into(),*i as i16),
                            GridValue::Span(n,i)=>GridPlacement::NamedSpan(n.as_str().into(),*i),
                            _=>unreachable!()
                        };
                        match key.as_str(){
                            "grid_column.start"=>s.grid_column.start=placement,
                            "grid_column.end"=>s.grid_column.end=placement,
                            "grid_row.start"=>s.grid_row.start=placement,
                            "grid_row.end"=>s.grid_row.end=placement,
                            _=>unreachable!()
                        }
                    }
                }
                continue;
            }
            rvui::LayoutValue::Literal(raw)=>raw,
            rvui::LayoutValue::Comparison(op,terms)=>{
                let mut values=terms.iter().map(|f| f.px+vp[0]*f.vw+vp[1]*f.vh);
                let first=values.next().unwrap();
                let x=match op {
                    0=>values.fold(first,f32::min),
                    1=>values.fold(first,f32::max),
                    _=>first.max(values.next().unwrap().min(values.next().unwrap())),
                };
                computed=format!("length({})",x.max(0.));
                &computed
            }
            rvui::LayoutValue::Formula(f,clamp)=>{
                let x=f.px+vp[0]*f.vw+vp[1]*f.vh;
                computed=format!("length({})",if *clamp{x.max(0.)}else{x});
                &computed
            }
        };
        let tracks = || {
            let mut depth = 0;
            v.trim_start_matches("vec![")
                .trim_end_matches(']')
                .split(move |c| match c {
                    '(' => {
                        depth += 1;
                        false
                    }
                    ')' => {
                        depth -= 1;
                        false
                    }
                    _ => c == ',' && depth == 0,
                })
                .filter(|p| !p.is_empty())
        };
        match key.as_str() {
            "size.width" => s.size.width = dimension!(v),
            "size.height" => s.size.height = dimension!(v),
            "min_size.width" => s.min_size.width = measure!(v,("auto",_)=>auto(),),
            "min_size.height" => s.min_size.height = measure!(v,("auto",_)=>auto(),),
            "max_size.width" => s.max_size.width = measure!(v,("auto",_)=>auto(),),
            "max_size.height" => s.max_size.height = measure!(v,("auto",_)=>auto(),),
            "flex_basis" => s.flex_basis = dimension!(v),
            "gap.width" => s.gap.width = measure!(v,),
            "gap.height" => s.gap.height = measure!(v,),
            "border.top" => s.border.top = measure!(v,),
            "border.left" => s.border.left = measure!(v,),
            "border.right" => s.border.right = measure!(v,),
            "border.bottom" => s.border.bottom = measure!(v,),
            "margin.top" => s.margin.top = measure!(v,("auto",_)=>auto(),),
            "margin.left" => s.margin.left = measure!(v,("auto",_)=>auto(),),
            "margin.right" => s.margin.right = measure!(v,("auto",_)=>auto(),),
            "margin.bottom" => s.margin.bottom = measure!(v,("auto",_)=>auto(),),
            "padding.top" => s.padding.top = measure!(v,),
            "padding.left" => s.padding.left = measure!(v,),
            "padding.right" => s.padding.right = measure!(v,),
            "padding.bottom" => s.padding.bottom = measure!(v,),
            "inset.top" => s.inset.top = measure!(v,("auto",_)=>auto(),),
            "inset.left" => s.inset.left = measure!(v,("auto",_)=>auto(),),
            "inset.right" => s.inset.right = measure!(v,("auto",_)=>auto(),),
            "inset.bottom" => s.inset.bottom = measure!(v,("auto",_)=>auto(),),
            "flex_grow" => s.flex_grow = v.parse().unwrap(),
            "flex_shrink" => s.flex_shrink = v.parse().unwrap(),
            "scrollbar_width" => s.scrollbar_width = v.parse().unwrap(),
            "flex_line_count" => s.flex_line_count = v.parse().unwrap(),
            "flex_direction" => {
                s.flex_direction = choice!(v, FlexDirection, Row, Column, RowReverse, ColumnReverse)
            }
            "display" => s.display = choice!(v, Display, Flex, Block, None, Grid),
            "position" if v == "Fixed" => s.position = Position::Absolute,
            "position" => s.position = choice!(v, Position, Absolute, Relative),
            "flex_wrap" => {
                s.flex_wrap = choice!(
                    v,
                    FlexWrap,
                    Wrap,
                    NoWrap,
                    WrapReverse,
                    Balance,
                    BalanceReverse
                )
            }
            "box_sizing" => s.box_sizing = choice!(v, BoxSizing, BorderBox, ContentBox),
            "direction" => s.direction = choice!(v, Direction, Ltr, Rtl),
            "float" => s.float = choice!(v, Float, Left, Right, None),
            "clear" => s.clear = choice!(v, Clear, Left, Right, Both, None),
            "contain" => s.contain = choice!(v, Contain, NONE, LAYOUT, PAINT, CONTENT),
            "text_align" => {
                s.text_align = choice!(v, TextAlign, LegacyLeft, LegacyRight, LegacyCenter)
            }
            "grid_auto_flow" => {
                s.grid_auto_flow = choice!(v, GridAutoFlow, Column, Row, RowDense, ColumnDense)
            }
            "overflow.x" => s.overflow.x = choice!(v, Overflow, Visible, Clip, Hidden, Scroll),
            "overflow.y" => s.overflow.y = choice!(v, Overflow, Visible, Clip, Hidden, Scroll),
            "justify_items" => {
                s.justify_items = choice!(
                    v, AlignItems, START, END, CENTER, STRETCH, FLEX_START, FLEX_END, BASELINE, NORMAL, SELF_START, SELF_END, SAFE_START, SAFE_END, SAFE_SELF_START, SAFE_SELF_END, SAFE_CENTER, SAFE_FLEX_START, SAFE_FLEX_END
                )
            }
            "justify_self" => {
                s.justify_self = Some(choice!(
                    v, AlignSelf, START, END, CENTER, STRETCH, FLEX_START, FLEX_END, BASELINE, NORMAL, SELF_START, SELF_END, SAFE_START, SAFE_END, SAFE_SELF_START, SAFE_SELF_END, SAFE_CENTER, SAFE_FLEX_START, SAFE_FLEX_END
                ))
            }
            "justify_content" => {
                s.justify_content = choice!(
                    v,
                    AlignContent,
                    START,
                    END,
                    CENTER,
                    STRETCH,
                    FLEX_START,
                    FLEX_END,
                    SPACE_BETWEEN,
                    SPACE_AROUND,
                    SPACE_EVENLY, NORMAL, SAFE_START, SAFE_END, SAFE_CENTER, SAFE_FLEX_START, SAFE_FLEX_END
                )
            }
            "align_items" => {
                s.align_items = choice!(
                    v, AlignItems, START, END, CENTER, STRETCH, FLEX_START, FLEX_END, BASELINE, NORMAL, SELF_START, SELF_END, SAFE_START, SAFE_END, SAFE_SELF_START, SAFE_SELF_END, SAFE_CENTER, SAFE_FLEX_START, SAFE_FLEX_END
                )
            }
            "align_self" => {
                s.align_self = Some(choice!(
                    v, AlignSelf, START, END, CENTER, STRETCH, FLEX_START, FLEX_END, BASELINE, NORMAL, SELF_START, SELF_END, SAFE_START, SAFE_END, SAFE_SELF_START, SAFE_SELF_END, SAFE_CENTER, SAFE_FLEX_START, SAFE_FLEX_END
                ))
            }
            "align_content" => {
                s.align_content = choice!(
                    v,
                    AlignContent,
                    START,
                    END,
                    CENTER,
                    STRETCH,
                    FLEX_START,
                    FLEX_END,
                    SPACE_BETWEEN,
                    SPACE_AROUND,
                    SPACE_EVENLY, NORMAL, SAFE_START, SAFE_END, SAFE_CENTER, SAFE_FLEX_START, SAFE_FLEX_END
                )
            }
            "grid_template_rows" => {
                s.grid_template_rows = tracks()
                    .map(|t| {
                        if let Some(args) = t.strip_prefix("minmax(") {
                            let (min, max) =
                                args.strip_suffix(')').unwrap().split_once(',').unwrap();
                            minmax(track_size!(min,), track!(max))
                        } else {
                            track!(t)
                        }
                    })
                    .collect()
            }
            "grid_template_columns" => {
                s.grid_template_columns = tracks()
                    .map(|t| {
                        if let Some(args) = t.strip_prefix("minmax(") {
                            let (min, max) =
                                args.strip_suffix(')').unwrap().split_once(',').unwrap();
                            minmax(track_size!(min,), track!(max))
                        } else {
                            track!(t)
                        }
                    })
                    .collect()
            }
            "grid_auto_rows" => {
                s.grid_auto_rows = tracks()
                    .map(|t| {
                        if let Some(args) = t.strip_prefix("minmax(") {
                            let (min, max) =
                                args.strip_suffix(')').unwrap().split_once(',').unwrap();
                            minmax(track_size!(min,), track!(max))
                        } else {
                            track!(t)
                        }
                    })
                    .collect()
            }
            "grid_auto_columns" => {
                s.grid_auto_columns = tracks()
                    .map(|t| {
                        if let Some(args) = t.strip_prefix("minmax(") {
                            let (min, max) =
                                args.strip_suffix(')').unwrap().split_once(',').unwrap();
                            minmax(track_size!(min,), track!(max))
                        } else {
                            track!(t)
                        }
                    })
                    .collect()
            }
            "grid_column.start" => {
                s.grid_column.start = if v == "Auto" {
                    GridPlacement::Auto
                } else if v.starts_with("span") {
                    span(v[5..v.len() - 1].parse::<u16>().unwrap())
                } else {
                    line(v[5..v.len() - 1].parse::<i16>().unwrap())
                }
            }
            "grid_column.end" => {
                s.grid_column.end = if v == "Auto" {
                    GridPlacement::Auto
                } else if v.starts_with("span") {
                    span(v[5..v.len() - 1].parse::<u16>().unwrap())
                } else {
                    line(v[5..v.len() - 1].parse::<i16>().unwrap())
                }
            }
            "grid_row.start" => {
                s.grid_row.start = if v == "Auto" {
                    GridPlacement::Auto
                } else if v.starts_with("span") {
                    span(v[5..v.len() - 1].parse::<u16>().unwrap())
                } else {
                    line(v[5..v.len() - 1].parse::<i16>().unwrap())
                }
            }
            "grid_row.end" => {
                s.grid_row.end = if v == "Auto" {
                    GridPlacement::Auto
                } else if v.starts_with("span") {
                    span(v[5..v.len() - 1].parse::<u16>().unwrap())
                } else {
                    line(v[5..v.len() - 1].parse::<i16>().unwrap())
                }
            }

            "grid_template_areas" | "grid_template_row_names" | "grid_template_column_names" => {}
            "aspect_ratio" => s.aspect_ratio = Some(v.parse().unwrap()),
            _ => panic!("Unsupported layout field {key}"),
        }
    }
    s
}
