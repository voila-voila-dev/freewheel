//! What feeds the platforms during a live.

use std::io;
use std::thread;

use studio_encoding::{Encoded, EncodingSettings};
use studio_platforms::flv::stream_details;
use studio_platforms::{Destination, DestinationStatus, Platforms, Target, Trust};

use crate::config::PlatformConfig;
use crate::engine::EngineOutput;

/// Feeds the platforms of every output, connected for as long as a live lasts.
#[derive(Debug)]
pub struct OnAir {
    trust: Trust,
    outputs: Vec<Fed>,
}

#[derive(Debug)]
struct Fed {
    /// The output's place in the show.
    output: usize,
    wanted: Vec<PlatformConfig>,
    /// During a live.
    platforms: Option<Platforms>,
}

impl OnAir {
    /// For each output, by its place in the show, its platforms.
    #[must_use]
    pub fn new(trust: Trust, outputs: Vec<(usize, Vec<PlatformConfig>)>) -> Self {
        let fed = outputs.into_iter().map(|(output, wanted)| Fed {
            output,
            wanted,
            platforms: None,
        });
        Self {
            trust,
            outputs: fed.collect(),
        }
    }

    /// How each platform is doing, with its name; none without a live.
    pub fn statuses(&self) -> impl Iterator<Item = (&str, DestinationStatus)> {
        self.outputs.iter().flat_map(|fed| {
            let destinations = fed.platforms.iter().flat_map(Platforms::destinations);
            let names = fed.wanted.iter().map(|platform| platform.name.as_str());
            names.zip(destinations.map(Destination::status))
        })
    }
}

impl EngineOutput for OnAir {
    fn began(&mut self, output: usize, encoding: &EncodingSettings) -> io::Result<()> {
        for fed in self.outputs.iter_mut().filter(|fed| fed.output == output) {
            let mut platforms = Platforms::default();
            for wanted in &fed.wanted {
                platforms.add(Destination::start(Target {
                    address: wanted.address.clone(),
                    key: wanted.key.clone(),
                    trust: self.trust.clone(),
                    details: stream_details(encoding),
                })?);
            }
            fed.platforms = Some(platforms);
        }
        Ok(())
    }

    fn encoded(&mut self, output: usize, encoded: &Encoded<'_>) {
        for fed in self.outputs.iter_mut().filter(|fed| fed.output == output) {
            if let Some(platforms) = &mut fed.platforms {
                platforms.send(encoded);
            }
        }
    }

    fn ended(&mut self) {
        for platforms in self
            .outputs
            .iter_mut()
            .filter_map(|fed| fed.platforms.take())
        {
            // Saying goodbye takes a few seconds: apart, for another live may begin. Without a thread,
            // the connections are closed as they are dropped.
            let _ = thread::Builder::new()
                .name("goodbye".to_owned())
                .spawn(move || platforms.end());
        }
    }
}
