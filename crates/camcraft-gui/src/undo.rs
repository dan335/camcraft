//! The steps an edit can be undone and redone by, as a job's edits and the
//! tool and machine libraries' are all kept ([decision 0019]): each finished
//! edit is one step back to what was before it, a new one forgets what was
//! undone, and only so many are kept. A library keeps them in [`Edited`].
//!
//! [decision 0019]: ../../../docs/decisions/0019-undo.md

/// Steps kept to undo, at most: plenty to recover from a slip, never unbounded.
const DEPTH: usize = 200;

/// The steps to undo, the last last, and those undone since, to redo.
#[derive(Debug, Clone)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

impl<T> History<T> {
    /// An edit finished, `before` being what came before it: one more step to
    /// undo, the first forgotten past [`DEPTH`], and nothing undone left to redo.
    pub fn record(&mut self, before: T) {
        self.undo.push(before);
        if self.undo.len() > DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// The last step to undo, taken off to be gone back to.
    pub fn undo(&mut self) -> Option<T> {
        self.undo.pop()
    }

    /// What was there before a step was undone, to redo.
    pub fn undone(&mut self, step: T) {
        self.redo.push(step);
    }

    /// The last step undone, taken off to be gone back to.
    pub fn redo(&mut self) -> Option<T> {
        self.redo.pop()
    }

    /// What was there before a step was redone, to undo again.
    pub fn redone(&mut self, step: T) {
        self.undo.push(step);
    }

    /// The step undoing would go back to.
    pub fn last_undo(&self) -> Option<&T> {
        self.undo.last()
    }

    /// The step redoing would go back to.
    pub fn last_redo(&self) -> Option<&T> {
        self.redo.last()
    }

    /// Whether there is a finished edit to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether there is an undone edit to redo.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Every step kept, to undo and to redo.
    pub fn steps_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.undo.iter_mut().chain(self.redo.iter_mut())
    }
}

/// A library the person edits, of tools or of machines: as saved, and as
/// edited, with its edits to undo and redo, each finished edit one step.
#[derive(Debug, Clone, Default)]
pub struct Edited<T> {
    /// As last saved, or read.
    pub original: T,
    /// As edited: what is shown, and saved once the edits can be kept.
    pub edited: T,
    /// An edit has landed since saving was last tried: only then is the
    /// library looked through for what changed, not every frame.
    touched: bool,
    /// The library when last checkpointed, and what came before and after it.
    checkpoint: T,
    history: History<T>,
}

impl<T: Clone + PartialEq> Edited<T> {
    /// A library as read, nothing edited yet.
    pub fn new(library: T) -> Self {
        Self {
            original: library.clone(),
            checkpoint: library.clone(),
            edited: library,
            touched: false,
            history: History::default(),
        }
    }

    /// Note an edit as finished: the library before it becomes one undo.
    pub fn checkpoint(&mut self) {
        if self.edited != self.checkpoint {
            let before = std::mem::replace(&mut self.checkpoint, self.edited.clone());
            self.history.record(before);
        }
    }

    /// The library as its last finished edit left it: what jobs follow, so
    /// a value half typed is not followed, nor said, keystroke by keystroke.
    pub fn settled(&self) -> &T {
        &self.checkpoint
    }

    /// Whether there is an edit to undo, finished or not.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo() || self.edited != self.checkpoint
    }

    /// Whether there is an undone edit to redo.
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Undo the last edit: saved again as any edit is.
    pub fn undo(&mut self) {
        self.checkpoint();
        if let Some(before) = self.history.undo() {
            let was = std::mem::replace(self.edit(), before);
            self.history.undone(was);
            self.checkpoint = self.edited.clone();
        }
    }

    /// Redo the last undone edit.
    pub fn redo(&mut self) {
        if let Some(after) = self.history.redo() {
            let was = std::mem::replace(self.edit(), after);
            self.history.redone(was);
            self.checkpoint = self.edited.clone();
        }
    }

    /// Change the library by `f` as no edit of the person's does: in every
    /// step kept to undo and redo to as well, so no undo or redo takes the
    /// change back, and none is one to undo. It is saved as an edit is. An id
    /// given to an item a job is to follow is given so: undone, the job's
    /// copy would find its item gone.
    pub fn amend(&mut self, mut f: impl FnMut(&mut T)) {
        f(self.edit());
        f(&mut self.checkpoint);
        for step in self.history.steps_mut() {
            f(step);
        }
    }

    /// The library as edited, to change: it is saved once the change is done.
    pub fn edit(&mut self) -> &mut T {
        self.touched = true;
        &mut self.edited
    }

    /// Whether an edit has landed since this was last asked, and so whether
    /// saving is worth trying.
    pub fn take_touched(&mut self) -> bool {
        std::mem::take(&mut self.touched)
    }

    /// Whether anything is edited and not saved.
    pub fn dirty(&self) -> bool {
        self.edited != self.original
    }

    /// Back to the library as last saved.
    pub fn revert(&mut self) {
        self.edited = self.original.clone();
        // Looked at again, so why it was not saved goes with the edits.
        self.touched = true;
    }

    /// The library as edited has been saved.
    pub fn saved(&mut self) {
        self.original = self.edited.clone();
    }
}
