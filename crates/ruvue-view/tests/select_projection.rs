use ruvue_view::{Expr, PROPOSAL, Scalar, Selection, Type};

#[test]
fn controlled_value_and_active_proposal_are_distinct() {
    let options = ["~", "?b", "=x", ">c", "+d", "", "雪"];
    let expr = Expr::Select {
        slot: 7,
        field: 0,
        initial: Some("雪".into()),
        read: Selection::ControlledProposal(options.map(String::from).into()),
    };
    let read = |model: Scalar, proposal: &str| {
        expr.evaluate(&mut |slot| match slot {
            0 => Ok(model.clone()),
            i if i == PROPOSAL + 7 => Ok(Scalar::String(proposal.into())),
            _ => panic!("unexpected binding {slot}"),
        })
        .unwrap()
    };
    for value in options {
        let model = Scalar::String(value.into());
        assert_eq!(read(model.clone(), ""), Scalar::String(format!("~{value}")));
        for prefix in [">", "?", "="] {
            let proposal = format!("{prefix}{value}");
            assert_eq!(read(model.clone(), &proposal), Scalar::String(proposal));
        }
    }
    assert_eq!(
        read(Scalar::Absent(Type::String), ""),
        Scalar::String("~雪".into())
    );
    assert_eq!(
        read(Scalar::String("missing".into()), ""),
        Scalar::String("~".into())
    );
}
