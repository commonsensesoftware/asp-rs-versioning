use super::{WriteError, Writer};
use crate::{ApiVersion, RequestInfo};
use smallvec::SmallVec;

/// Represents a combined API version writer that aggregates multiple individual writers.
///
/// # Remarks
///
/// Each writer is invoked in the order it was combined. Writing stops at the first writer that returns an error.
#[derive(Debug, Default)]
pub struct CombinedWriter(SmallVec<[Box<dyn Writer>; 2]>);

impl CombinedWriter {
    pub(crate) fn new(writer: impl Writer + 'static) -> Self {
        let mut writers = SmallVec::with_capacity(2);
        writers.push(Box::new(writer) as Box<dyn Writer>);
        Self(writers)
    }

    /// Adds an additional API version writer to the combined writer.
    ///
    /// # Arguments
    ///
    /// * `writer` - the API version [writer](Writer) to add to the combined writer
    pub fn combine(mut self, writer: impl Writer + 'static) -> Self {
        self.0.push(Box::new(writer));
        self
    }
}

impl Writer for CombinedWriter {
    fn write(&self, request: &mut dyn RequestInfo, version: &ApiVersion<'_>) -> Result<(), WriteError> {
        for writer in &self.0 {
            writer.write(request, version)?;
        }

        Ok(())
    }

    fn clone(&self) -> Box<dyn Writer> {
        Box::new(Clone::clone(self))
    }
}

impl Clone for CombinedWriter {
    fn clone(&self) -> Self {
        Self(self.0.iter().map(|w| Writer::clone(&**w)).collect())
    }
}

impl From<CombinedWriter> for Box<dyn Writer> {
    fn from(writer: CombinedWriter) -> Self {
        Box::new(writer)
    }
}
