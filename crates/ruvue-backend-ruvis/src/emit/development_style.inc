fn ink(v: &Wire) -> Option<ui::Ink> {
    let (kind, n) = v.as_str()?.strip_suffix(')')?.split_once('(')?;
    let c = n.parse().unwrap();
    Some(if kind.ends_with("Rgba") {
        ui::Ink::Rgba(c)
    } else {
        ui::Ink::Rgb(c)
    })
}
fn text_ink(v: Data) -> ui::Ink {
    read_wire::<Option<_>>(&v["text_alpha"])
        .map(ui::Ink::Rgba)
        .unwrap_or_else(|| ui::Ink::Rgb(read_wire::<Option<_>>(&v["color"]).unwrap_or(0x000000)))
}
fn background(v: Data) -> Option<ui::Ink> {
    read_wire::<Option<_>>(&v["background"])
        .map(ui::Ink::Rgb)
        .or_else(|| read_wire::<Option<_>>(&v["alpha"]).map(ui::Ink::Rgba))
}
fn text_style(v: Data) -> ui::TextStyle {
    let align = match v["align"].as_str() {
        Some("Center") => ui::TextAlign::Center,
        Some("Right") => ui::TextAlign::Right,
        None if v["layout"]["direction"] == "Rtl" => ui::TextAlign::Right,
        _ => ui::TextAlign::Left,
    };
    ui::TextStyle {
        families: read_wire(&v["families"]),
        line_height: read_wire(&v["line"]),
        align,
        wrap: read_wire(&v["wrap"]),
        ellipsis: read_wire(&v["ellipsis"]),
    }
}
fn image_style(v: Data) -> (ui::ImageFit, [f32; 2], f32, bool, Option<ui::Ink>) {
    let fit = match v["object_fit"].as_str() {
        Some("Cover") => ui::ImageFit::Cover,
        Some("Contain") => ui::ImageFit::Contain,
        Some("Natural") => ui::ImageFit::Natural,
        Some("ScaleDown") => ui::ImageFit::ScaleDown,
        _ => ui::ImageFit::Stretch,
    };
    let radius: Option<f32> = read_wire(&v["image_radius"]);
    (
        fit,
        read_wire::<Option<_>>(&v["object_position"]).unwrap_or([0.5, 0.5]),
        radius.unwrap_or_else(|| read_wire(&v["radii"][0])),
        radius.is_some(),
        background(v),
    )
}
fn decode_style(v: Data, literal: Option<usize>) -> (Style, Visual, Extras, Effects) {
    let fx = &v["effects"];
    let easing: [Option<[f32; 4]>; 7] = read_wire(&fx["easing"]);
    let g = &fx["gradient"];
    let m = &fx["transform"];
    let gradient = (!g.is_null()).then(|| ui::LinearGradient {
        start: read_wire(&g["start"]),
        end: read_wire(&g["end"]),
        from: ink(&g["from"]).unwrap(),
        to: ink(&g["to"]).unwrap(),
    });
    let transform = if m.is_null() {
        ui::Affine::default()
    } else {
        ui::Affine {
            translate: read_wire(&m["translate"]),
            degrees: read_wire(&m["degrees"]),
            scale: read_wire(&m["scale"]),
        }
    };
    let effects = Effects {
        plan: (!fx["motion"].is_null()).then(||std::sync::Arc::new(read_wire(&fx["motion"]))),
        animation: read_wire(&fx["animation"]),
        overlay: read_wire(&fx["overlay"]),
        mask: read_wire(&fx["mask"]),
        gradient,
        z: read_wire(&fx["z"]),
        opacity: read_wire::<Option<_>>(&fx["opacity"]).unwrap_or(1.),
        transform,
        ink: text_ink(v),
        border_ns: read_wire(&fx["border_ns"]),
        color_ns: read_wire(&fx["color_ns"]),
        opacity_ns: read_wire(&fx["opacity_ns"]),
        transform_ns: read_wire(&fx["transform_ns"]),
        width_ns: read_wire(&fx["width_ns"]),
        height_ns: read_wire(&fx["height_ns"]),
        easing: easing.map(|x| {
            x.map_or(ui::Easing::Linear, |[a, b, c, d]| {
                ui::Easing::CubicBezier(a, b, c, d)
            })
        }),
    };
    let style = decode_layout(&v["layout"], [0., 0.]);
    let mut border = ink(&v["border"]);
    let sides = items(&v["sides"]);
    let colors = if sides.clone().any(|x| !x.is_null()) {
        let default = *border.get_or_insert_with(|| text_ink(v));
        Some(std::array::from_fn(|i| {
            ink(&v["sides"][i]).unwrap_or(default)
        }))
    } else {
        None
    };
    if let Some(i) = literal {
        return (
            style,
            Visual::Text(
                document().strings[i].clone().into(),
                read_wire::<Option<_>>(&v["size"]).unwrap_or(16.),
                read_wire::<Option<_>>(&v["weight"]).unwrap_or(400),
                text_ink(v),
            ),
            Extras::Text(text_style(v), read_wire(&v["visible_overflow"]), border, colors),
            effects,
        );
    }
    let shadows = table(items(&v["shadows"]).map(|x| {
        let n = |i: usize| x[i].as_str().unwrap().parse::<f32>().unwrap();
        ui::Shadow {
            x: n(0),
            y: n(1),
            blur: n(2),
            spread: n(3),
            color: ink(&x[4]).unwrap(),
        }
    }));
    let radii: [f32; 4] = read_wire(&v["radii"]);
    let radius = if radii.iter().all(|r| *r == radii[0]) {
        radii[0]
    } else {
        0.
    };
    let visual = if let Some(svg) = v["svg"].as_str() {
        Visual::Picture(ui::Image::svg(svg.as_bytes()).expect("validated vector"))
    } else if let Some(color) = background(v) {
        Visual::Panel(color, radius)
    } else if gradient.is_some()
        || effects.overlay.is_some()
        || border.is_some()
        || !shadows.is_empty()
        || !v["inset_outline"].is_null()
        || !v["outer_outline"].is_null()
        || items(&v["inset_shadows"]).next().is_some()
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
            read_wire(&v["scroll"]),
            read_wire(&v["visible_overflow"]),
            colors,
            layers,
            v["themed_button"].as_bool().unwrap_or(false),
        ),
        effects,
    )
}

fn decode_layout(input: Data, vp: [f32; 2]) -> Style {
    use ui::taffy::{Clear, Contain, Direction, Float, Overflow, TextAlign};
    let mut s = Style::default();
    macro_rules! choice {($v:expr,$ty:ident,$($name:ident),+)=>{match $v {$(stringify!($name)=>$ty::$name,)+_=>panic!("Invalid layout enum {}",$v)}}}
    macro_rules! measure {($v:expr,$($other:tt)*)=>{match $v.split_once('(').unwrap(){
        ("length",x)=>length(x.trim_end_matches(')').parse::<f32>().unwrap()),
        ("percent",x)=>percent(x.trim_end_matches(')').parse::<f32>().unwrap()),
        $($other)*
        _=>panic!("Invalid length {}",$v)
    }}}
    macro_rules! track {($v:expr)=>{measure!($v,("auto",_)=>auto(),("fr",x)=>fr(x.trim_end_matches(')').parse::<f32>().unwrap()),)}}
    for (key, value) in input.as_object().unwrap() {
        let computed;
        let v = if let Some(raw) = value.as_str() {
            raw
        } else {
            let f = &value[0];
            let n = |k: &str| read_wire::<f32>(&f[k]);
            let x = n("px") + vp[0] * n("vw") + vp[1] * n("vh");
            computed = format!("length({})", if value[1] == true { x.max(0.) } else { x });
            &computed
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
            "size.width" => s.size.width = measure!(v,("auto",_)=>auto(),),
            "size.height" => s.size.height = measure!(v,("auto",_)=>auto(),),
            "min_size.width" => s.min_size.width = measure!(v,("auto",_)=>auto(),),
            "min_size.height" => s.min_size.height = measure!(v,("auto",_)=>auto(),),
            "max_size.width" => s.max_size.width = measure!(v,("auto",_)=>auto(),),
            "max_size.height" => s.max_size.height = measure!(v,("auto",_)=>auto(),),
            "flex_basis" => s.flex_basis = measure!(v,("auto",_)=>auto(),),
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
                            minmax(measure!(min,("auto",_)=>auto(),), track!(max))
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
                            minmax(measure!(min,("auto",_)=>auto(),), track!(max))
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
                            minmax(measure!(min,("auto",_)=>auto(),), track!(max))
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
                            minmax(measure!(min,("auto",_)=>auto(),), track!(max))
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
