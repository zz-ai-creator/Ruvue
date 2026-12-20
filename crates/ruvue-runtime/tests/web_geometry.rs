use ruvue_runtime::app::DomMatrix;

#[test]
fn matrix_vectors() {
    type Vector = ([f64; 6], [f64; 4], [f64; 6]);
    let cases: Vec<Vector> = serde_json::from_str(include_str!("matrix.json")).unwrap();
    for (init, [x, y, ox, oy], result) in cases {
        let mut m = DomMatrix::new(init);
        let expected = DomMatrix::new(result);
        assert_eq!(m.scale_at(x, y, ox, oy).flip_x().flip_y(), expected);
        m.scale_self(x, y, ox, oy)
            .multiply_self(DomMatrix::default().scale(-1., -1.));
        assert_eq!(m, expected);
    }
    let mut tiny = DomMatrix::new([1e-310, 0., 0., 1., 0., 0.]);
    let before = tiny;
    assert!(tiny.invert_self().is_none());
    assert_eq!(tiny, before);
    assert!(DomMatrix::default().rotate(1e308).a.is_finite());
    let mut m = DomMatrix::default().translate(2., 3.);
    m.pre_multiply_self(DomMatrix::default().scale(2., 3.));
    assert_eq!((m.e, m.f), (4., 9.));
}
