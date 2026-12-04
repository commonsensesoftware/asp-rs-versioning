use crate::readers::{CombinedReader, Reader};
use crate::writers::{CombinedWriter, Writer};

/// Defines the behavior of a combinable API version [reader](Reader) or [writer](Writer).
///
/// # Type Parameters
///
/// * `T` - the type of reader or writer to combine with
/// * `Kind` - the kind of object being combined, which is `dyn Reader` or `dyn Writer`
///
/// # Remarks
///
/// The `Kind` type parameter is a marker that distinguishes combining readers from combining writers. It never needs
/// to be specified because the compiler infers it from the types being combined.
///
/// # Examples
///
/// ```
/// use api_versioning::prelude::*;
/// use api_versioning::readers::{HeaderReader, QueryStringReader};
/// use api_versioning::writers::{HeaderWriter, QueryStringWriter};
///
/// let reader = QueryStringReader::default().combine(HeaderReader::new("x-api-version"));
/// let writer = QueryStringWriter::default().combine(HeaderWriter::new("x-api-version"));
/// ```
pub trait Combine<T, Kind: ?Sized>: Sized {
    /// The type of combined reader or writer.
    type Output;

    /// Combines the current object with another into a single object that aggregates their behavior.
    ///
    /// # Arguments
    ///
    /// * `other` - the API version [reader](Reader) or [writer](Writer) to combine with
    fn combine(self, other: T) -> Self::Output;
}

impl<T: Reader + 'static, R: Reader + 'static> Combine<R, dyn Reader> for T {
    type Output = CombinedReader;

    fn combine(self, other: R) -> Self::Output {
        CombinedReader::new(self).combine(other)
    }
}

impl<T: Writer + 'static, W: Writer + 'static> Combine<W, dyn Writer> for T {
    type Output = CombinedWriter;

    fn combine(self, other: W) -> Self::Output {
        CombinedWriter::new(self).combine(other)
    }
}
