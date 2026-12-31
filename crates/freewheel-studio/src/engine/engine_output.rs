//! Where what the engine makes goes.

use std::io;

use studio_composition::Picture;
use studio_encoding::{Encoded, EncodingSettings};

/// Where what the engine makes goes. Nothing here may wait: the next picture would be late.
pub trait EngineOutput {
    /// A live begins: the output at this place in the show is about to be given.
    ///
    /// # Errors
    /// When it cannot be taken, now or later in this live.
    fn began(&mut self, output: usize, encoding: &EncodingSettings) -> io::Result<()>;

    /// The next picture of an output, as it is before its encoding: for a preview.
    fn made(&mut self, _output: usize, _picture: &Picture) {}

    /// The next picture or sound of an output.
    fn encoded(&mut self, output: usize, encoded: &Encoded<'_>);

    /// The live is over, for every output.
    fn ended(&mut self);
}
