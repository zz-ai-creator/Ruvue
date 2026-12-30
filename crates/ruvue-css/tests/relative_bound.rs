use ruvue_css::relative::parse;

#[test]
fn current_color_resolves_per_element_without_changing_literal_stops() {
    use ruvue_css::relative::parse_with_color;

    let css = "repeating-linear-gradient(to right, CurrentColor 0%, light-dark(white,currentcolor) 50%, transparent 100%)";
    for rgba in [[255, 0, 0, 128], [0, 50, 236, 255]] {
        let ink = rgba.map(|v| f32::from(v) / 255.);
        for dark in [true, false] {
            let g = parse_with_color(css, dark, rgba).unwrap();
            assert_eq!(g.stops[0].1, ink);
            assert_eq!(g.stops[1].1, if dark { ink } else { [1.; 4] });
            assert_eq!(g.stops[2].1, [0.; 4]);
        }
    }
    assert!(parse(&css.replace("CurrentColor", "currentcolorx")).is_none());
    assert!(parse(&css.replace(",currentcolor", ",invalid")).is_none());
}

#[test]
fn bound_linear_stops() {
    let g = parse(
        "linear-gradient(90deg, #ff0000, #ffff00, #00ff00, #00ffff, #0000ff, #ff00ff, #ff0000)",
    )
    .unwrap();
    assert!(!g.repeat);
    assert_eq!(g.end, [1., 0.]);
    assert_eq!(g.stops.len(), 7);
    for (i, s) in g.stops.iter().enumerate() {
        assert_eq!(s.0, [0., i as f32 / 6.]);
    }
    let g = parse("linear-gradient(black, white)").unwrap();
    assert_eq!(g.end, [0., 1.]);
    assert_eq!(g.stops[1].0, [0., 1.]);
    let g = parse("linear-gradient(to left, black 20%, white, blue 80%)").unwrap();
    assert_eq!(g.stops[1].0, [0., 0.5]);
    assert!(
        parse("repeating-linear-gradient(to right,red 0,blue 4px)")
            .unwrap()
            .repeat
    );
    for bad in [
        "linear-gradient(red)",
        "linear-gradient(red,,blue)",
        "linear-gradient(90deg,black,white inf%)",
        "repeating-linear-gradient(90deg,red,blue)",
    ] {
        assert!(parse(bad).is_none());
    }
}
