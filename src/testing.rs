//! Finite semantic scripts running the actual typed widgets without a terminal.
//!
//! Enable `testing` in a dev-dependency. This module adds no dependencies and never
//! replaces process-global input, terminal dimensions or color settings. Raw ANSI
//! follows the theme/console color policy; use [`FrameSnapshot::plain_rows`] for
//! portable assertions. Password, OS signals/modes and stream routing need real-terminal tests.
//!
//! ```
//! use choisir::{Select, testing::{Key, ScriptSession}};
//! let mut session = ScriptSession::new([Key::Char('d')]);
//! let answer = Select::new().item_with_shortcut(7, "Diff", 'd')
//!     .interact_with_session(&mut session)?;
//! assert_eq!(answer, 7);
//! session.assert_finished()?;
//! assert_eq!(session.transcript().len(), 1);
//! # Ok::<(), choisir::Error>(())
//! ```

pub use crate::backend::PromptKind;
use crate::{
    Error, Result,
    backend::{Backend, Event, Operation},
};
pub use console::Key;
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    io,
};

/// Positive terminal dimensions, in rows then columns, matching console's size convention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dimensions {
    rows: u16,
    columns: u16,
}

impl Dimensions {
    /// Construct positive dimensions.
    /// # Errors
    /// Returns ScriptConfiguration if either dimension is zero.
    pub fn new(rows: u16, columns: u16) -> Result<Self> {
        if rows == 0 || columns == 0 {
            return Err(Error::ScriptConfiguration(
                "rows and columns must both be positive".into(),
            ));
        }
        Ok(Self { rows, columns })
    }
    /// Number of rows.
    pub fn rows(self) -> u16 {
        self.rows
    }
    /// Number of columns.
    pub fn columns(self) -> u16 {
        self.columns
    }
}

/// An event consumed only when the widget requests input.
#[derive(Debug)]
#[non_exhaustive]
pub enum ScriptStep {
    /// Feed the same semantic key used by production decoding.
    Key(Key),
    /// Update dimensions and redraw without applying a key or clearing validation feedback.
    Resize(Dimensions),
    /// Return this error through the ordinary read/cleanup path.
    ReadError(io::Error),
}
impl From<Key> for ScriptStep {
    fn from(key: Key) -> Self {
        Self::Key(key)
    }
}

/// A zero-based cursor position relative to the interactive frame's origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorPosition {
    row: usize,
    column: usize,
}
impl CursorPosition {
    /// Cursor row.
    pub fn row(self) -> usize {
        self.row
    }
    /// Cursor display column, not a byte offset.
    pub fn column(self) -> usize {
        self.column
    }
}

/// A successfully drawn interactive frame; summaries are output operations, not frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameSnapshot {
    dimensions: Dimensions,
    rows: Vec<String>,
    cursor: Option<CursorPosition>,
}
impl FrameSnapshot {
    /// Dimensions used to construct this frame.
    pub fn dimensions(&self) -> Dimensions {
        self.dimensions
    }
    /// The actual physical rows, including library/theme ANSI styling.
    pub fn rows(&self) -> &[String] {
        &self.rows
    }
    /// Strip ANSI only, retaining whitespace and Unicode.
    pub fn plain_rows(&self) -> Vec<String> {
        self.rows
            .iter()
            .map(|row| console::strip_ansi_codes(row).into_owned())
            .collect()
    }
    /// Input's editable cursor; None for Select, MultiSelect and Confirm.
    pub fn cursor(&self) -> Option<CursorPosition> {
        self.cursor
    }
}

// Keep the owned operation, category and private-to-public mapping in one inventory.
macro_rules! operations {
    ($( $(#[$doc:meta])* $name:ident $(($ty:ty => $arg:ident => $owned:expr))?; )*) => {
        /// Semantic output operation categories usable in one-shot fault rules.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum OperationKind { $( $(#[$doc])* $name, )* }
        /// An attempted semantic operation. Native syscall counts are not part of this protocol.
        #[derive(Clone, Debug, PartialEq, Eq)]
        #[non_exhaustive]
        pub enum OutputOperation { $( $(#[$doc])* $name $(($ty))?, )* }
        impl OutputOperation {
            /// The category used by failure rules.
            pub fn kind(&self) -> OperationKind { match self { $( Self::$name $((operations!(@ignore $ty)))? => OperationKind::$name, )* } }
        }
        impl From<Operation<'_>> for OutputOperation {
            fn from(operation: Operation<'_>) -> Self { match operation { $( Operation::$name $(($arg))? => Self::$name $(($owned))?, )* } }
        }
    };
    (@ignore $ty:ty) => { _ };
}
operations! {
    /// Write content without an implicit line advance.
    Write(String => text => text.to_owned());
    /// Write a selection frame or summary with an implicit trailing newline.
    WriteLine(String => text => text.to_owned());
    /// Advance one row and establish column zero.
    Newline;
    /// Move upward by this many rows.
    Up(usize => rows => rows);
    /// Establish column zero on the current row.
    Home;
    /// Move right by this many display columns.
    Right(usize => columns => columns);
    /// Clear from the current position through the owned trailing region.
    Clear;
    /// Clear this many previously written physical rows.
    ClearLastLines(usize => rows => rows);
    /// Hide the cursor.
    Hide;
    /// Show the cursor.
    Show;
    /// Flush pending output.
    Flush;
    /// Reset terminal styling.
    Reset;
}

/// Owned diagnostic details for an injected operation failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoFailure {
    kind: io::ErrorKind,
    message: String,
}
impl IoFailure {
    /// Injected I/O error kind.
    pub fn kind(&self) -> io::ErrorKind {
        self.kind
    }
    /// Injected I/O error message, captured at registration rather than during cleanup.
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// An operation attempt, including failures and best-effort destructor operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationRecord {
    operation: OutputOperation,
    result: std::result::Result<(), IoFailure>,
}
impl OperationRecord {
    /// Attempted operation and its owned payload.
    pub fn operation(&self) -> &OutputOperation {
        &self.operation
    }
    /// Whether this attempt succeeded. Drop failures do not replace an earlier result or panic.
    pub fn result(&self) -> std::result::Result<(), &IoFailure> {
        self.result.as_ref().map(|_| ())
    }
}

/// One widget attempt, including errors before its first frame and cleanup during unwinding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptTranscript {
    kind: PromptKind,
    frames: Vec<FrameSnapshot>,
    operations: Vec<OperationRecord>,
}
impl PromptTranscript {
    /// Widget that produced this group.
    pub fn kind(&self) -> PromptKind {
        self.kind
    }
    /// Committed interactive frames, in execution order.
    pub fn frames(&self) -> &[FrameSnapshot] {
        &self.frames
    }
    /// All operation attempts in execution order; incidental flush/cursor counts may evolve.
    pub fn operations(&self) -> &[OperationRecord] {
        &self.operations
    }
}

struct Fault {
    kind: OperationKind,
    target: usize,
    error: io::Error,
    description: IoFailure,
}
struct ScriptState {
    steps: VecDeque<ScriptStep>,
    dimensions: Dimensions,
    transcript: Vec<PromptTranscript>,
    active: Option<usize>,
    counts: HashMap<OperationKind, usize>,
    faults: Vec<Fault>,
}

/// A finite, reusable keyboard/resize script executing the real widget runners.
///
/// Default dimensions are 24 rows × 80 columns. Each read consumes one step;
/// size queries never do. Initial rendering precedes a leading Resize, and each
/// consecutive Resize produces another draw. Native resize notification is unchanged.
/// Unread events and dimensions remain available to the next prompt. Snapshots
/// own their data; no internal selection state or result values are captured.
///
/// Semantic categories/results are supported, but exact incidental Flush/Home/Show
/// ordering is diagnostic. Atomic injected failures do not simulate native partial writes.
pub struct ScriptSession {
    state: RefCell<ScriptState>,
}

impl Default for ScriptSession {
    fn default() -> Self {
        Self::new([])
    }
}
impl ScriptSession {
    /// Collect a finite key script with default 24×80 dimensions.
    pub fn new(keys: impl IntoIterator<Item = Key>) -> Self {
        Self::from_steps(keys.into_iter().map(ScriptStep::Key))
    }
    /// Collect finite key, resize and read-error steps with default 24×80 dimensions.
    pub fn from_steps(steps: impl IntoIterator<Item = ScriptStep>) -> Self {
        Self {
            state: RefCell::new(ScriptState {
                steps: steps.into_iter().collect(),
                dimensions: Dimensions {
                    rows: 24,
                    columns: 80,
                },
                transcript: Vec::new(),
                active: None,
                counts: HashMap::new(),
                faults: Vec::new(),
            }),
        }
    }
    /// Set current dimensions without adding or consuming a resize step.
    /// # Errors
    /// Returns ScriptConfiguration for a zero dimension.
    pub fn with_dimensions(mut self, rows: u16, columns: u16) -> Result<Self> {
        self.state.get_mut().dimensions = Dimensions::new(rows, columns)?;
        Ok(self)
    }
    /// Current dimensions, retained across prompts.
    pub fn dimensions(&self) -> Dimensions {
        self.state.borrow().dimensions
    }
    /// Unread key, resize and read-error steps.
    pub fn remaining_steps(&self) -> usize {
        self.state.borrow().steps.len()
    }
    /// Explicitly check that no steps remain; early acceptance itself does not reject leftovers.
    /// # Errors
    /// Returns ScriptStepsRemaining if another prompt could consume unread events.
    pub fn assert_finished(&self) -> Result<()> {
        let remaining = self.remaining_steps();
        if remaining == 0 {
            Ok(())
        } else {
            Err(Error::ScriptStepsRemaining { remaining })
        }
    }
    /// An owned snapshot of all prompt attempts, including destructor cleanup.
    pub fn transcript(&self) -> Vec<PromptTranscript> {
        self.state.borrow().transcript.clone()
    }
    /// Fail the 1-based matching operation after registration, including subsequent prompts/cleanup.
    /// Failure is one-shot and occurs before effects; all attempts advance occurrence counts.
    /// # Errors
    /// Returns ScriptConfiguration for zero, overflow or a duplicate pending target.
    pub fn fail_operation(
        &mut self,
        kind: OperationKind,
        nth: usize,
        error: io::Error,
    ) -> Result<()> {
        // Formatting consumer errors here avoids executing their Display implementation during unwind cleanup.
        let description = IoFailure {
            kind: error.kind(),
            message: error.to_string(),
        };
        let state = self.state.get_mut();
        let target = state
            .counts
            .get(&kind)
            .copied()
            .unwrap_or(0)
            .checked_add(nth)
            .filter(|_| nth > 0)
            .ok_or_else(|| {
                Error::ScriptConfiguration(
                    "operation occurrence must be positive and not overflow".into(),
                )
            })?;
        if state
            .faults
            .iter()
            .any(|fault| fault.kind == kind && fault.target == target)
        {
            return Err(Error::ScriptConfiguration(format!(
                "{kind:?} occurrence {nth} already has a pending failure; choose a distinct target"
            )));
        }
        state.faults.push(Fault {
            kind,
            target,
            error,
            description,
        });
        Ok(())
    }
}

impl Backend for ScriptSession {
    fn attended(&self) -> bool {
        true
    }
    fn size(&self) -> (u16, u16) {
        let size = self.dimensions();
        (size.rows, size.columns)
    }
    fn read_event(&self) -> Result<Event> {
        // Release queue borrows before any caller code (including theme panic cleanup) can run.
        let step = self
            .state
            .borrow_mut()
            .steps
            .pop_front()
            .ok_or(Error::ScriptExhausted)?;
        match step {
            ScriptStep::Key(key) => Ok(Event::Key(key)),
            ScriptStep::Resize(size) => {
                self.state.borrow_mut().dimensions = size;
                Ok(Event::Resize)
            }
            ScriptStep::ReadError(error) => Err(error.into()),
        }
    }
    fn execute(&self, operation: Operation<'_>) -> Result<()> {
        let operation = OutputOperation::from(operation);
        let kind = operation.kind();
        let mut state = self.state.borrow_mut();
        let count = state.counts.entry(kind).or_default();
        *count = count.saturating_add(1);
        let count = *count;
        let failure = state
            .faults
            .iter()
            .position(|fault| fault.kind == kind && fault.target == count)
            .map(|index| state.faults.swap_remove(index));
        let result = failure
            .as_ref()
            .map_or(Ok(()), |failure| Err(failure.description.clone()));
        if let Some(active) = state.active {
            state.transcript[active]
                .operations
                .push(OperationRecord { operation, result });
        }
        drop(state);
        match failure {
            Some(failure) => Err(failure.error.into()),
            None => Ok(()),
        }
    }
    fn begin_prompt(&self, kind: PromptKind) {
        let mut state = self.state.borrow_mut();
        let index = state.transcript.len();
        state.transcript.push(PromptTranscript {
            kind,
            frames: Vec::new(),
            operations: Vec::new(),
        });
        state.active = Some(index);
    }
    fn end_prompt(&self) {
        self.state.borrow_mut().active = None;
    }
    fn observe_frame(&self, size: (u16, u16), rows: &[String], cursor: Option<(usize, usize)>) {
        let mut state = self.state.borrow_mut();
        if let Some(active) = state.active {
            state.transcript[active].frames.push(FrameSnapshot {
                dimensions: Dimensions {
                    rows: size.0,
                    columns: size.1,
                },
                rows: rows.to_vec(),
                cursor: cursor.map(|(row, column)| CursorPosition { row, column }),
            });
        }
    }
}
