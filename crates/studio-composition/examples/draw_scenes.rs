//! `draw_scenes <show.json> <media folder> <camera.png> <folder> [name=value]...`: draws every scene of a show
//! as its outputs would get it, every camera showing the same picture. To look at a show while writing it.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use studio::Id;
use studio::programme::{OutputMoment, Settings, Studio};
use studio::scene::MediaFile;
use studio::show::{OutputScenes, Show, Value, ValueKind};
use studio_composition::{Compositor, LivePictures, Media, Picture};

struct Still(Picture);

impl LivePictures for Still {
    fn camera(&self, _: usize) -> Option<&Picture> {
        Some(&self.0)
    }

    fn video(&self, _: &MediaFile, _: u64) -> Option<&Picture> {
        Some(&self.0)
    }
}

fn set(studio: &mut Studio, words: &str) -> Result<(), Box<dyn Error>> {
    let (name, value) = words.split_once('=').ok_or("values are name=value")?;
    let id = Id::new(name).ok_or("not a value's name")?;
    let slots = studio.show().values();
    let kind = slots
        .iter()
        .find(|slot| slot.id == id)
        .map(|slot| slot.start.kind());
    let value = match kind.ok_or_else(|| format!("no value {name}"))? {
        ValueKind::Text => Value::text(value).ok_or("too long")?,
        ValueKind::Number => Value::Number(value.parse()?),
        ValueKind::File => Value::File(MediaFile::new(value)),
    };
    Ok(studio.set_value(&id, value)?)
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [show, media, camera, folder, values @ ..] = arguments.as_slice() else {
        return Err(
            "usage: draw_scenes <show.json> <media folder> <camera.png> <folder> [name=value]..."
                .into(),
        );
    };
    let show = Show::parse(&std::fs::read_to_string(show)?)?;
    let media = Media::read(Path::new(media), &show).map_err(|errors| {
        let said: Vec<String> = errors.iter().map(ToString::to_string).collect();
        said.join("\n")
    })?;
    let media = Arc::new(media);
    let camera = Still(Picture::from_png(&std::fs::read(camera)?)?);
    let mut studio = Studio::new(show.clone(), Settings::default());
    for words in values {
        set(&mut studio, words)?;
    }
    for (index, output) in show.outputs().iter().enumerate() {
        if matches!(output.scenes, OutputScenes::SameAs(_)) {
            continue;
        }
        let mut compositor = Compositor::new(&show, index, Arc::clone(&media))?;
        for scene in show
            .scenes()
            .iter()
            .filter(|scene| scene.size == output.size)
        {
            let moment = OutputMoment::still(scene.id.clone());
            let picture = compositor.compose(&studio, 0, &moment, &camera);
            let name = format!("{}-{}.png", output.id, scene.id);
            std::fs::write(Path::new(folder).join(&name), picture.to_png()?)?;
            println!("{name}");
        }
    }
    Ok(())
}
