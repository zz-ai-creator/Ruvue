//! Primitive-only packets. Ownership moves from the caller into the UI operation.
use super::Paint;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_invalid_packets_before_submission() {
        for commands in [
            vec![],
            (0..129).map(|_| Paint::Begin).collect(),
            vec![Paint::Rotate(f32::NAN)],
            vec![Paint::Line([1., f32::INFINITY])],
        ] {
            assert!(CanvasBatch::new(commands).is_none());
        }
        let commands: Vec<_> = (0..128).map(|i| Paint::Line([i as f32, 4.])).collect();
        let ptr = commands.as_ptr();
        let returned = CanvasBatch::new(commands).unwrap().into_commands();
        assert_eq!(returned.as_ptr(), ptr);
        assert_eq!(returned.len(), 128);
        for (i, paint) in returned.iter().enumerate() {
            assert!(matches!(paint,Paint::Line(xy) if *xy == [i as f32,4.]));
        }
    }
}
