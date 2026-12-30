//! Primitive-only packets. No JS references, raw pointers or serialized Paint trees.
use super::{Paint, WebOp};

const LIMIT: usize = 128;

/// Validated, ordered subset that cannot fail partway through a path or save stack.
#[doc(hidden)]
#[derive(Debug)]
pub struct CanvasBatch(Vec<Paint>);

impl CanvasBatch {
    pub fn valid(commands: &[Paint]) -> bool {
        use Paint::*;
        (1..=LIMIT).contains(&commands.len())
            && commands.iter().all(|p| {
                matches!(
                    p,
                    FillRect(_)
                        | StrokeRect(_)
                        | ClearRect(_)
                        | Rect(_)
                        | Move(_)
                        | Line(_)
                        | Translate(_)
                        | Scale(_)
                        | Rotate(_)
                        | Begin
                        | Close
                        | Fill
                        | Stroke
                ) && p.validate(&mut 0, &mut 0)
            })
    }
    pub(super) fn new(commands: Vec<Paint>) -> Option<Self> {
        Self::valid(&commands).then_some(Self(commands))
    }
    pub fn into_commands(self) -> Vec<Paint> {
        self.0
    }
}

pub(super) fn decode_paint(
    len: usize,
    mut read: impl FnMut(usize) -> Option<f64>,
) -> Option<WebOp> {
    use Paint::*;
    if !(2..=1 + LIMIT * 5).contains(&len) {
        return None;
    }
    let n = read(0)?;
    let count = n as usize;
    if n != count as f64 || !(1..=LIMIT).contains(&count) || len > 1 + 5 * count {
        return None;
    }
    let mut index = 1;
    let mut next = || {
        if index >= len {
            return None;
        }
        let value = read(index)?;
        index += 1;
        Some(value)
    };
    let mut commands = if count > 1 {
        Vec::with_capacity(count)
    } else {
        Vec::new()
    };
    for _ in 0..count {
        let op = next()?;
        let mut number = || {
            let v = next()? as f32;
            v.is_finite().then_some(v)
        };
        let command = match op {
            1.0 => FillRect([number()?, number()?, number()?, number()?]),
            2.0 => StrokeRect([number()?, number()?, number()?, number()?]),
            3.0 => ClearRect([number()?, number()?, number()?, number()?]),
            4.0 => Rect([number()?, number()?, number()?, number()?]),
            5.0 => Move([number()?, number()?]),
            6.0 => Line([number()?, number()?]),
            7.0 => Translate([number()?, number()?]),
            8.0 => Scale([number()?, number()?]),
            9.0 => Rotate(number()?),
            10.0 => Begin,
            11.0 => Close,
            12.0 => Fill,
            13.0 => Stroke,
            _ => return None,
        };
        if count == 1 {
            return (index == len).then_some(WebOp::Context(Some(command)));
        }
        commands.push(command);
    }
    (index == len).then_some(WebOp::ContextBatch(CanvasBatch(commands)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn decode(data: &[f64]) -> Option<WebOp> {
        decode_paint(data.len(), |i| Some(data[i]))
    }
    #[test]
    fn reject_invalid_packets_before_submission() {
        for data in [
            &[0., 10.][..],
            &[1., 10., 11.],
            &[2., 10.],
            &[1., 5., 0.],
            &[1., 6., 0., f64::MAX],
            &[1., 9., f64::NAN],
            &[1., 10.1],
            &[129., 11.],
        ] {
            assert!(decode(data).is_none());
        }
        assert!(matches!(
            decode(&[1., 5., 1., 2.]),
            Some(WebOp::Context(Some(Paint::Move([1., 2.]))))
        ));
        let Some(WebOp::ContextBatch(batch)) = decode(&[2., 10., 6., 3., 4.]) else {
            panic!()
        };
        assert!(matches!(
            batch.into_commands().as_slice(),
            [Paint::Begin, Paint::Line([3., 4.])]
        ));
    }
}
