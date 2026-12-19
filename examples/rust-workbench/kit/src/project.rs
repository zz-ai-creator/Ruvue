//! Native timeline data. Only the current selection and its gain enter the view.
const COUNT: usize = 100_000;

struct Clip {
    start: u32,
    gain: i32,
    waveform: [i16; 128],
}

struct Change {
    index: usize,
    before: i32,
    after: i32,
}

pub(crate) struct Project {
    clips: Box<[Clip]>,
    undo: Vec<Change>,
    redo: Vec<Change>,
    selected: usize,
}

impl Project {
    pub(crate) fn demo() -> Self {
        let clips = (0..COUNT)
            .map(|i| Clip {
                start: (i * 24) as u32,
                gain: 0,
                waveform: std::array::from_fn(|j| ((i + j * 19) % 2048) as i16),
            })
            .collect();
        Self {
            clips,
            undo: vec![],
            redo: vec![],
            selected: 0,
        }
    }

    pub(crate) fn seek(&mut self, frame: u32) {
        self.selected = self
            .clips
            .partition_point(|c| c.start <= frame)
            .saturating_sub(1);
    }

    pub(crate) fn index(&self) -> i32 {
        self.selected as i32
    }
    pub(crate) fn gain(&self) -> i32 {
        self.clips[self.selected].gain
    }
    pub(crate) fn waveform(&self) -> &[i16; 128] {
        &self.clips[self.selected].waveform
    }
    pub(crate) fn peak(&self) -> i32 {
        i32::from(*self.clips[self.selected].waveform.iter().max().unwrap())
    }

    pub(crate) fn raise(&mut self) {
        let before = self.gain();
        let after = (before + 1).min(12);
        if before != after {
            self.undo.push(Change {
                index: self.selected,
                before,
                after,
            });
            self.redo.clear();
            self.clips[self.selected].gain = after;
        }
    }

    pub(crate) fn undo(&mut self) {
        if let Some(change) = self.undo.pop() {
            self.clips[change.index].gain = change.before;
            self.redo.push(change);
        }
    }

    pub(crate) fn redo(&mut self) {
        if let Some(change) = self.redo.pop() {
            self.clips[change.index].gain = change.after;
            self.undo.push(change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seek_and_history_keep_the_same_native_storage() {
        let mut p = Project::demo();
        let base = p.clips.as_ptr();
        assert!(std::mem::size_of_val(&*p.clips) >= 25_600_000);
        for frame in [0, 23, 24, 25, 2_399_999, u32::MAX] {
            p.seek(frame);
            assert_eq!(p.selected, (frame as usize / 24).min(COUNT - 1));
        }
        p.raise();
        p.seek(0);
        p.raise();
        p.undo();
        p.undo();
        p.redo();
        assert_eq!(p.gain(), 0);
        assert_eq!(p.clips[COUNT - 1].gain, 1);
        p.seek(24);
        p.raise();
        p.redo();
        assert_eq!(p.clips[0].gain, 0);
        for i in 0..10_000 {
            p.seek((i * 197) % 2_400_000);
            assert_eq!(base, p.clips.as_ptr());
        }
    }
}
