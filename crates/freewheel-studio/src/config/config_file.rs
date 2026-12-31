//! The whole file.

use core::fmt;
use std::path::{Path, PathBuf};

use studio::json::{Fields, JsonError, parse};
use studio::show::Show;

use super::{InputConfig, OutputConfig};

const FORMAT_VERSION: f64 = 1.0;

/// Everything the program is told.
#[derive(Debug)]
pub struct Config {
    /// The show.
    pub show: Show,
    /// The folder of the show's pictures, sounds and videos.
    pub media: PathBuf,
    /// Where the state of the live is kept.
    pub state: PathBuf,
    /// The socket people and programs hold the studio by; `None` when nobody does.
    pub control: Option<PathBuf>,
    /// Every way in of the show's cameras.
    pub inputs: Vec<InputConfig>,
    /// The outputs that are made. Those of the show that are not here are not.
    pub outputs: Vec<OutputConfig>,
}

/// What is wrong, and in which file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl ConfigError {
    pub(super) fn new(file: &Path, problem: impl fmt::Display) -> Self {
        Self(format!("{}: {problem}", file.display()))
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl core::error::Error for ConfigError {}

impl Config {
    /// Reads the file, the show and the secrets it names; their paths start from its folder.
    ///
    /// # Errors
    /// [`ConfigError`]
    pub fn read(file: &Path) -> Result<Self, ConfigError> {
        let folder = file.parent().unwrap_or_else(|| Path::new(""));
        let wrong = |error: JsonError| ConfigError::new(file, error);
        let mut fields = Fields::of(parse(&read_text(file)?).map_err(wrong)?, "").map_err(wrong)?;
        fields
            .number("version", FORMAT_VERSION, FORMAT_VERSION)
            .map_err(wrong)?;
        let mut path = |name| fields.text(name).map(|text| folder.join(text));
        let show_file = path("show").map_err(wrong)?;
        let media = path("media").map_err(wrong)?;
        let state = path("state").map_err(wrong)?;
        let control = if fields.is_null("control") {
            fields.take("control").map_err(wrong)?;
            None
        } else {
            Some(folder.join(fields.text("control").map_err(wrong)?))
        };
        let show = Show::parse(&read_text(&show_file)?)
            .map_err(|error| ConfigError::new(&show_file, error))?;
        let mut inputs = Vec::new();
        for (place, input) in fields.list("inputs").map_err(wrong)? {
            let fields = Fields::of(input, place).map_err(wrong)?;
            inputs.push(InputConfig::read(fields, folder, file)?);
        }
        let mut outputs = Vec::new();
        for (place, output) in fields.list("outputs").map_err(wrong)? {
            let fields = Fields::of(output, place).map_err(wrong)?;
            outputs.push(OutputConfig::read(fields, &show, folder, file)?);
        }
        fields.finish().map_err(wrong)?;
        let config = Self {
            show,
            media,
            state,
            control,
            inputs,
            outputs,
        };
        config
            .check()
            .map_err(|problem| ConfigError::new(file, problem))?;
        Ok(config)
    }

    /// The show and this file must speak of the same things.
    fn check(&self) -> Result<(), String> {
        let cameras = self.show.cameras().iter();
        let wanted: Vec<_> = cameras.flat_map(|camera| &camera.inputs).collect();
        for (index, input) in self.inputs.iter().enumerate() {
            if !wanted.contains(&&input.id) {
                return Err(format!("no camera of the show has the input {}", input.id));
            }
            let before = self.inputs.get(..index).unwrap_or_default();
            if before.iter().any(|other| other.id == input.id) {
                return Err(format!("the input {} is there twice", input.id));
            }
        }
        for id in wanted {
            if !self.inputs.iter().any(|input| input.id == *id) {
                return Err(format!("the show's input {id} is missing"));
            }
        }
        for (index, output) in self.outputs.iter().enumerate() {
            let before = self.outputs.get(..index).unwrap_or_default();
            if before.iter().any(|other| other.index == output.index) {
                return Err("an output is there twice".to_owned());
            }
        }
        if self.outputs.is_empty() {
            return Err("there is no output".to_owned());
        }
        Ok(())
    }
}

fn read_text(file: &Path) -> Result<String, ConfigError> {
    std::fs::read_to_string(file)
        .map_err(|error| ConfigError::new(file, format!("cannot be read: {error}")))
}
