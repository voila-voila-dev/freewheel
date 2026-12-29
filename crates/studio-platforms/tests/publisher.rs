//! One connection, against a server without I/O.

#![allow(clippy::unwrap_used)]

mod support;

use studio_platforms::rtmp::{
    AmfReader, AmfValue, AmfWriter, ChunkWriter, MessageKind, PublishError, Publisher, StreamKey,
};
use support::{Behaviour, KEY, Server, status};

fn publisher() -> Publisher {
    let address = "rtmps://platform.example/live2".parse().unwrap();
    Publisher::new(address, StreamKey::new(KEY).unwrap())
}

/// Lets both talk, `piece` bytes at a time from the server, until neither has anything to say.
fn talk(
    publisher: &mut Publisher,
    server: &mut Server,
    behaviour: Behaviour,
    piece: usize,
) -> Result<(), PublishError> {
    while !publisher.outgoing().is_empty() {
        let said = publisher.outgoing().to_vec();
        publisher.sent(said.len());
        for answer in server.receive(&said, behaviour).chunks(piece) {
            publisher.receive(answer)?;
        }
    }
    Ok(())
}

fn commands(server: &Server) -> Vec<(String, Vec<AmfValue>)> {
    let commands = server
        .messages
        .iter()
        .filter(|one| one.kind == MessageKind::Command);
    commands
        .map(|one| {
            let mut values = AmfReader::new(&one.body);
            let Some(AmfValue::Text(name)) = values.next() else {
                unreachable!("a command without a name");
            };
            (name, values.skip(1).collect())
        })
        .collect()
}

#[test]
fn a_stream_is_accepted_whatever_the_pieces_of_the_answers() {
    for piece in [1, 7, 1000, 100_000] {
        let (mut publisher, mut server) = (publisher(), Server::default());
        talk(&mut publisher, &mut server, Behaviour::Takes, piece).unwrap();
        assert!(publisher.accepted());
        publisher.publish(MessageKind::Picture, 40, &[1; 9000]);
        publisher.end();
        talk(&mut publisher, &mut server, Behaviour::Takes, piece).unwrap();

        let said = commands(&server);
        let names: Vec<_> = said.iter().map(|(name, _)| name.as_str()).collect();
        let expected = [
            "connect",
            "releaseStream",
            "FCPublish",
            "createStream",
            "publish",
            "FCUnpublish",
            "deleteStream",
        ];
        assert_eq!(names, expected);
        let place = &said[0].1[0];
        assert_eq!(place.text_of("app"), Some("live2"));
        assert_eq!(
            place.text_of("tcUrl"),
            Some("rtmps://platform.example/live2")
        );
        let text = |text: &str| AmfValue::Text(text.to_owned());
        assert_eq!(said[4].1, [AmfValue::Null, text(KEY), text("live")]);
        let picture = server
            .messages
            .iter()
            .find(|one| one.kind == MessageKind::Picture);
        let picture = picture.unwrap();
        assert_eq!((picture.timestamp_ms, picture.stream), (40, 1));
        assert_eq!(picture.body, [1; 9000]);
    }
}

#[test]
fn a_refusal_is_repeated_without_the_key() {
    let (mut publisher, mut server) = (publisher(), Server::default());
    let refused = talk(&mut publisher, &mut server, Behaviour::Refuses, 1000).unwrap_err();
    let said = refused.to_string();
    assert_eq!(
        said,
        "refused: NetStream.Publish.BadName, (hidden key) is already used "
    );
    assert!(!publisher.accepted());
    assert!(!format!("{publisher:?}").contains(KEY));
}

#[test]
fn a_platform_that_ends_the_stream_is_heard() {
    let (mut publisher, mut server) = (publisher(), Server::default());
    talk(&mut publisher, &mut server, Behaviour::Takes, 1000).unwrap();
    let mut writer = AmfWriter::default();
    writer.text("onStatus").number(0.0).null();
    status(&mut writer, "error", "NetStream.Publish.Failed", "too long");
    let mut bytes = Vec::new();
    ChunkWriter::default().write(MessageKind::Command, 0, 1, &writer.into_bytes(), &mut bytes);
    // The server of the tests already changed the size of its chunks: under 128 bytes, the same.
    assert!(bytes.len() < 140);
    assert!(matches!(
        publisher.receive(&bytes),
        Err(PublishError::Refused(_))
    ));
}

#[test]
fn pings_are_answered_and_bytes_are_counted() {
    let (mut publisher, mut server) = (publisher(), Server::default());
    talk(&mut publisher, &mut server, Behaviour::Takes, 1000).unwrap();
    server.messages.clear();
    let writer = ChunkWriter::default();
    let mut bytes = Vec::new();
    writer.write(MessageKind::Window, 0, 0, &100u32.to_be_bytes(), &mut bytes);
    writer.write(
        MessageKind::UserControl,
        0,
        0,
        &[0, 6, 1, 2, 3, 4],
        &mut bytes,
    );
    publisher.receive(&bytes).unwrap();
    writer.write(MessageKind::Other(99), 0, 0, &[0; 100], &mut bytes);
    publisher.receive(&bytes).unwrap();
    talk(&mut publisher, &mut server, Behaviour::Takes, 1000).unwrap();
    let got: Vec<_> = server
        .messages
        .iter()
        .map(|one| (one.kind, one.body.len()))
        .collect();
    assert_eq!(server.messages[0].body, [0, 7, 1, 2, 3, 4]);
    assert!(got.contains(&(MessageKind::Received, 4)), "{got:?}");
}

#[test]
fn something_else_than_rtmp_is_refused() {
    let mut publisher = publisher();
    let page = b"HTTP/1.1 400 Bad Request\r\n\r\n".repeat(200);
    assert_eq!(publisher.receive(&page), Err(PublishError::NotRtmp));
}
