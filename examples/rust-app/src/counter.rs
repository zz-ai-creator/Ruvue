use crate::views::Counter;

type State = i32;

fn init() -> State {
    let _marker = Counter;
    0
}

fn increment(n: &mut State) {
    *n = n.saturating_add(1);
}

fn doubled(n: &State) -> i32 {
    n.saturating_mul(2)
}

fn display(n: &State) -> String {
    itoa::Buffer::new().format(*n).to_owned()
}
