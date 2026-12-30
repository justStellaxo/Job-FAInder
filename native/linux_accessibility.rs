//! Test the D-Bus code used by the Linux accessibility bridge within this process.
//!
//! `Wire` and `Bus` stand in for the bus, so no test needs a bus or a network. What each fix is
//! about is in `vendor/zbus/NOTICE` and `vendor/zvariant/NOTICE`.
use async_io::Async;
use std::{
    collections::{HashMap, VecDeque},
    future::{Future, ready},
    io,
    num::NonZeroU32,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    pin::Pin,
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};
use zbus::{
    MatchRule, Message, block_on, blocking,
    connection::{
        Builder,
        socket::{ReadHalf, WriteHalf},
    },
    message::{Header, NATIVE_ENDIAN_SIG, PrimaryHeader, Type},
    zvariant::{
        self, Endian, ObjectPath, Structure, Value,
        serialized::{Context, Data},
        to_bytes,
    },
};

#[test]
fn accessibility_header_ignores_extensions_and_preserves_known_fields() -> anyhow::Result<()> {
    let path = ObjectPath::try_from("/org/example/Reader")?;
    let fields = vec![
        (1_u8, Value::from(path.clone())),
        (10, Value::from("extension")),
        (11, Value::from((123_u32, "extra"))),
        (2, Value::from("org.example.Reader")),
        (255, Value::from(42_u32)),
        (3, Value::from("Changed")),
        (9, Value::from(0_u32)),
    ];
    let data = to_bytes(
        Context::new_dbus(NATIVE_ENDIAN_SIG.into(), 0),
        &(PrimaryHeader::new(Type::Signal, 0), fields),
    )?;
    let (header, read) = data.deserialize::<Header<'_>>()?;
    assert_eq!(read, data.len());
    assert_eq!(header.path(), Some(&path));
    assert_eq!(header.interface().unwrap().as_str(), "org.example.Reader");
    assert_eq!(header.member().unwrap().as_str(), "Changed");
    assert_eq!(header.unix_fds(), Some(0));

    let encoded = to_bytes(Context::new_dbus(NATIVE_ENDIAN_SIG.into(), 0), &header)?;
    let ((_, forwarded), _) = encoded.deserialize::<(PrimaryHeader, Vec<(u8, Value<'_>)>)>()?;
    let codes: Vec<_> = forwarded.into_iter().map(|(code, _)| code).collect();
    assert_eq!(codes, [1, 2, 3, 9]);
    Ok(())
}

#[test]
fn accessibility_header_still_rejects_reserved_codes_and_incorrect_types() -> anyhow::Result<()> {
    for field in [
        (0_u8, Value::from("reserved")),
        (3, Value::from(7_u32)),
        (5, Value::from(0_u32)),
        (9, Value::from("bad type")),
    ] {
        let data = to_bytes(
            Context::new_dbus(NATIVE_ENDIAN_SIG.into(), 0),
            &(PrimaryHeader::new(Type::Signal, 0), vec![field]),
        )?;
        assert!(data.deserialize::<Header<'_>>().is_err());
    }
    Ok(())
}

#[test]
fn accessibility_message_with_too_few_file_descriptors_is_an_error() {
    // The handshake received one descriptor, but the first message counts three.
    let result = receive_first(signal("First").field(UNIX_FDS, 3).bytes(), vec![null()]);
    assert!(matches!(result, Err(zbus::Error::MissingParameter(_))));
}

#[test]
fn accessibility_file_descriptors_of_a_later_message_stay_with_it() -> anyhow::Result<()> {
    let mut bytes = signal("First").bytes();
    bytes.extend(signal("Second").field(UNIX_FDS, 1).bytes());
    let mut fds = vec![null()];
    let mut wire = Wire::default();
    let first = block_on(wire.receive_message(1, &mut bytes, &mut fds))?;
    let second = block_on(wire.receive_message(2, &mut bytes, &mut fds))?;
    assert_eq!(
        (member(&first), first.data().fds().len()),
        ("First".into(), 0)
    );
    assert_eq!(
        (member(&second), second.data().fds().len()),
        ("Second".into(), 1)
    );
    assert!(bytes.is_empty() && fds.is_empty());
    Ok(())
}

#[test]
fn accessibility_file_descriptors_in_parts_are_an_error() {
    let bytes = signal("Changed").field(UNIX_FDS, 2).bytes();
    let (start, rest) = bytes.split_at(16);
    let mut wire = Wire::new([
        (start.to_vec(), vec![null()]),
        (rest.to_vec(), vec![null()]),
    ]);
    assert!(receive_all(&mut wire).is_err());

    // All of them at the same time are fine, and so is a message in several parts.
    let mut wire = Wire::new([
        (start.to_vec(), vec![null(), null()]),
        (rest[..5].to_vec(), vec![]),
        (rest[5..].to_vec(), vec![]),
    ]);
    assert_eq!(receive_all(&mut wire).unwrap()[0].data().fds().len(), 2);
}

#[test]
fn accessibility_rejects_another_protocol_version() {
    let mut bytes = signal("Changed").bytes();
    bytes[3] = 2;
    assert!(receive_first(bytes.clone(), vec![]).is_err());

    // Unlike an invalid message, it also ends the connection to a bus.
    bytes.extend(signal("Changed").bytes());
    assert!(next_member_on_bus(bytes).is_err());
}

#[test]
fn accessibility_ignores_unknown_message_types_and_flags() -> anyhow::Result<()> {
    let mut unknown_type = signal("Ignored").bytes();
    unknown_type[1] = 5;
    let mut unknown_flag = signal("Changed").bytes();
    unknown_flag[2] = 0x81;
    let parts = [(unknown_type.clone(), vec![]), (unknown_flag, vec![])];
    let messages = receive_all(&mut Wire::new(parts))?;
    assert_eq!(members(&messages), ["Changed"]);
    let flags = messages[0].primary_header().flags();
    assert_eq!(flags.bits(), 1);

    // The specification defines the type 0 as invalid.
    unknown_type[1] = 0;
    assert!(receive_first(unknown_type, vec![]).is_err());
    Ok(())
}

#[test]
fn accessibility_checks_announced_lengths_before_reading_on() {
    const MIB: u32 = 1024 * 1024;
    // At 4: the length of the body. At 12: the length of the header fields.
    for (position, len) in [
        (4, 128 * MIB),
        (4, u32::MAX),
        (12, 64 * MIB + 1),
        (12, u32::MAX),
    ] {
        let mut bytes = signal("Changed").bytes();
        bytes[position..position + 4].copy_from_slice(&len.to_le_bytes());
        let result = receive_first(bytes, vec![]);
        assert!(matches!(result, Err(zbus::Error::ExcessData)), "{result:?}");
    }
}

#[test]
fn accessibility_buffer_grows_with_received_bytes_only() -> anyhow::Result<()> {
    // The header announces 100 MiB, but only a few bytes come in.
    let mut bytes = signal("Changed").bytes();
    bytes[4..8].copy_from_slice(&(100_u32 * 1024 * 1024).to_le_bytes());
    let mut wire = Wire::new([(bytes, vec![])]);
    assert!(receive_all(&mut wire).is_err());
    assert!(wire.largest_read <= 256 * 1024);

    // A large message still comes in as a whole.
    let text = "x".repeat(3 * 1024 * 1024);
    let bytes = signal("Changed").body("s", string(&text)).bytes();
    let messages = receive_all(&mut Wire::new([(bytes, vec![])]))?;
    assert_eq!(messages[0].body().deserialize::<&str>()?, text);
    Ok(())
}

#[test]
fn accessibility_rejects_invalid_paths_and_names() -> anyhow::Result<()> {
    for (code, signature, value) in [
        (1, "o", "//"),
        (2, "s", "no-interface"),
        (3, "s", "no.member"),
        (4, "s", "error"),
        (6, "s", ".."),
        (7, "s", "org.example.NotUnique"),
        (8, "g", "(("),
        // The type isn't that of the field.
        (1, "s", "/org/example"),
        (7, "g", "s"),
    ] {
        let mut bytes = Raw::new(4).text(code, signature, value).bytes();
        assert!(
            receive_first(bytes.clone(), vec![]).is_err(),
            "{code} {value}"
        );

        // On a bus, only that message is lost.
        bytes.extend(signal("Changed").bytes());
        assert_eq!(next_member_on_bus(bytes)?, "Changed", "{code} {value}");
    }
    Ok(())
}

#[test]
fn accessibility_skips_unknown_fields_without_decoding_them() -> anyhow::Result<()> {
    // More nested arrays than the specification allows. The length of each is that of the rest.
    let deep: Vec<u8> = (0..33_u32)
        .rev()
        .flat_map(|rest| (rest * 4).to_le_bytes())
        .collect();
    let bytes = signal("Changed")
        .value(10, &format!("{}y", "a".repeat(33)), &deep)
        .value(200, "y", &[7])
        .field(UNIX_FDS, 0)
        .bytes();
    let message = receive_first(bytes, vec![])?;
    assert_eq!(member(&message), "Changed");
    assert_eq!(message.header().unix_fds(), Some(0));

    // The value of an unknown field still has to be within the header.
    let bytes = signal("Changed").value(10, "s", &[255, 0, 0, 0]).bytes();
    assert!(receive_first(bytes, vec![]).is_err());
    Ok(())
}

#[test]
fn accessibility_invalid_reply_only_fails_its_call() -> anyhow::Result<()> {
    within_limit(|| {
        let (connection, bus) = connect()?;
        bus.answer(|serial, call| {
            let reply = Raw::new(2).field(REPLY_SERIAL, serial.get());
            vec![if member(call) == "Broken" {
                reply.text(7, "s", "not a unique name").bytes()
            } else {
                reply.body("s", string("fine")).bytes()
            }]
        });
        let call =
            |method: &str| connection.call_method(None::<&str>, "/", None::<&str>, method, &());
        let Err(zbus::Error::MethodError(name, ..)) = call("Broken") else {
            anyhow::bail!("the call did not fail with an error reply");
        };
        assert_eq!(
            name.as_str(),
            "org.freedesktop.DBus.Error.InconsistentMessage"
        );
        assert_eq!(call("Works")?.body().deserialize::<&str>()?, "fine");
        Ok(())
    })
}

#[test]
fn accessibility_signal_streams_ignore_broken_owner_changes() -> anyhow::Result<()> {
    within_limit(|| {
        let (connection, mut bus) = connect()?;
        // The broken signal comes in while the stream waits for the owner of the name.
        bus.answer(|serial, call| match member(call).as_str() {
            "GetNameOwner" => vec![broken_owner_change(), owner_reply(serial, call)],
            _ => vec![empty_reply(serial)],
        });
        let proxy = blocking::Proxy::new(&connection, READER, "/org/example/Reader", READER)?;
        let mut signals = proxy.receive_signal("Changed")?;
        bus.deliver(&signal("Changed").text(7, "s", ":1.6").bytes())?;
        bus.deliver(&signal("Changed").text(7, "s", ":1.7").bytes())?;
        let received = signals.next().unwrap();
        assert_eq!(received.header().sender().unwrap().as_str(), ":1.7");
        Ok(())
    })
}

#[test]
fn accessibility_owner_streams_ignore_broken_owner_changes() -> anyhow::Result<()> {
    within_limit(|| {
        let (connection, mut bus) = connect()?;
        bus.answer(|serial, call| match member(call).as_str() {
            "GetNameOwner" => vec![owner_reply(serial, call)],
            _ => vec![empty_reply(serial)],
        });
        let proxy = blocking::Proxy::new(&connection, READER, "/org/example/Reader", READER)?;
        let mut owners = proxy.receive_owner_changed()?;
        bus.deliver(&broken_owner_change())?;
        bus.deliver(&owner_changed(&[READER, ":1.7", ":1.8"]))?;
        assert_eq!(owners.next().flatten().unwrap().as_str(), ":1.8");
        Ok(())
    })
}

#[test]
fn accessibility_match_rules_read_no_further_than_needed() -> anyhow::Result<()> {
    // The second argument is a boolean that is neither 0 nor 1.
    let mut body = string("a");
    body.resize(8, 0);
    body.extend([2, 0, 0, 0]);
    let message = receive_first(signal("Changed").body("sb", body).bytes(), vec![])?;
    assert!(MatchRule::try_from("arg0='a'")?.matches(&message)?);
    assert!(!MatchRule::try_from("arg0='b'")?.matches(&message)?);
    assert!(!MatchRule::try_from("arg2='a'")?.matches(&message)?);
    Ok(())
}

#[test]
fn accessibility_match_rules_find_arguments_after_values_of_any_type() -> anyhow::Result<()> {
    let path = ObjectPath::try_from("/a")?;
    let message = Message::signal("/", READER, "Changed")?.build(&(
        "a",
        (1_u8, vec![(2_u8, 3_u64)], true),
        vec![vec!["x"], vec![]],
        HashMap::from([(1_u16, Value::from((4_u8, 5_i64)))]),
        Value::from(vec![1.5_f64]),
        &path,
        zvariant::Signature::try_from("a{sv}")?,
        "b",
    ))?;
    let matches = |rule: &str| {
        MatchRule::try_from(rule)
            .unwrap()
            .matches(&message)
            .unwrap()
    };
    for rule in [
        "arg0='a'",
        "arg5path='/a'",
        "arg7='b'",
        "arg0='a',arg5path='/a',arg7='b'",
    ] {
        assert!(matches(rule), "{rule}");
    }
    for rule in [
        "arg0='b'",
        "arg1='a'",
        "arg2='x'",
        "arg5='/a'",
        "arg0path='/a'",
        "arg5path='/b'",
        "arg0='a',arg7='a'",
        "arg8='b'",
    ] {
        assert!(!matches(rule), "{rule}");
    }
    Ok(())
}

#[test]
fn accessibility_handshake_still_connects_with_an_early_message_and_descriptor()
-> anyhow::Result<()> {
    within_limit(|| {
        // The first message comes in along with the last line, and so does its descriptor.
        let mut last = b"AGREE_UNIX_FD\r\n".to_vec();
        last.extend(hello_reply());
        last.extend(signal("Changed").field(UNIX_FDS, 1).bytes());
        let parts = vec![(OK_LINE.to_vec(), vec![]), (last, vec![null()])];
        let (connection, mut bus) = handshake(parts)??;
        assert_eq!(connection.unique_name().unwrap().as_str(), ":1.5");

        // The connection drops messages that come in before there is a stream for them.
        let mut messages = blocking::MessageIterator::from(&connection);
        bus.deliver(&signal("Later").bytes())?;
        let later = messages.find(|message| member(message.as_ref().unwrap()) == "Later");
        assert!(later.is_some());
        Ok(())
    })
}

#[test]
fn accessibility_handshake_rejects_bare_line_feeds() -> anyhow::Result<()> {
    for line in [&b"\n"[..], b"OK 0123456789abcdef0123456789abcdef\r\n\n"] {
        rejects_handshake(vec![(line.to_vec(), vec![])])?;
    }
    Ok(())
}

#[test]
fn accessibility_handshake_rejects_endless_lines() -> anyhow::Result<()> {
    // The peer keeps the socket open and never ends the line.
    rejects_handshake(vec![(vec![b'A'; 17 * 1024], vec![])])?;
    // Here the end comes in, but too late.
    let mut line = b"ERROR ".to_vec();
    line.resize(16 * 1024, b'A');
    line.extend(b"\r\n");
    let error = handshake(vec![(line, vec![])])?.err().unwrap();
    assert!(error.to_string().contains("too long"), "{error}");
    Ok(())
}

#[test]
fn accessibility_handshake_rejects_early_file_descriptors() -> anyhow::Result<()> {
    let (start, rest) = OK_LINE.split_at(5);
    let mut rest = rest.to_vec();
    rest.extend(b"AGREE_UNIX_FD\r\n");
    rest.extend(hello_reply());
    rejects_handshake(vec![(start.to_vec(), vec![null()]), (rest, vec![])])
}

#[test]
fn accessibility_values_with_too_few_fields_do_not_convert() {
    #[derive(Debug, zvariant::Value, zvariant::OwnedValue)]
    struct Pair {
        first: String,
        second: String,
    }

    let one = || Value::from(("one".to_owned(),));
    assert!(<(String, String)>::try_from(one()).is_err());
    assert!(Pair::try_from(one()).is_err());
    assert!(Pair::try_from(zvariant::OwnedValue::try_from(one()).unwrap()).is_err());

    let two = || Value::from(("one".to_owned(), "two".to_owned()));
    let expected = ("one".to_owned(), "two".to_owned());
    assert_eq!(<(String, String)>::try_from(two()).unwrap(), expected);
    let pair = Pair::try_from(two()).unwrap();
    assert_eq!((pair.first, pair.second), expected);
}

#[test]
fn accessibility_values_check_paths_and_signatures() -> anyhow::Result<()> {
    let text = |signature: &str, value: &str| {
        let mut bytes = variant(signature);
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        bytes.extend(string(value));
        bytes
    };
    let inner = |value: &str| [variant("g"), variant(value)].concat();
    for (bytes, valid) in [
        (text("o", "/a/b"), true),
        (text("o", "//"), false),
        (text("o", "a"), false),
        (text("s", "//"), true),
        (inner("a{sv}"), true),
        (inner("a{"), false),
    ] {
        let data = Data::new(bytes, Context::new_dbus(Endian::Little, 0));
        let result = data.deserialize::<Value<'_>>();
        assert_eq!(result.is_ok(), valid, "{result:?}");
    }
    Ok(())
}

#[test]
fn accessibility_structures_take_no_more_room_than_their_fields() -> anyhow::Result<()> {
    // A program can send any number of structures in a value that a property is set to.
    let nested = to_bytes(
        Context::new_dbus(NATIVE_ENDIAN_SIG.into(), 0),
        &Value::from((((1_u8,),), "a", 2_u8, 3_u8, 4_u8)),
    )?;
    let (value, _) = nested.deserialize::<Value<'_>>()?;
    fn check(value: Value<'_>) -> usize {
        let Value::Structure(structure) = value else {
            return 0;
        };
        let fields = structure.into_fields();
        assert_eq!(fields.capacity(), fields.len());
        1 + fields.into_iter().map(check).sum::<usize>()
    }
    assert_eq!(check(value.try_clone()?), 3);
    assert_eq!(check(value.try_to_owned()?.into()), 3);
    assert_eq!(check(value), 3);

    // The number of fields has to match the type.
    let (structure, _) = nested.deserialize::<Value<'_>>()?;
    assert_eq!(Structure::try_from(structure)?.fields().len(), 5);
    Ok(())
}

const READER: &str = "org.example.Reader";
const BUS: &str = "org.freedesktop.DBus";
const OK_LINE: &[u8] = b"OK 0123456789abcdef0123456789abcdef\r\n";
const REPLY_SERIAL: u8 = 5;
const UNIX_FDS: u8 = 9;
type Part = (Vec<u8>, Vec<OwnedFd>);
type Stream = Arc<Async<UnixStream>>;

/// The bytes of a message, valid or not.
struct Raw {
    kind: u8,
    fields: Vec<u8>,
    body: Vec<u8>,
}

impl Raw {
    fn new(kind: u8) -> Self {
        Self {
            kind,
            fields: vec![],
            body: vec![],
        }
    }

    fn value(mut self, code: u8, signature: &str, value: &[u8]) -> Self {
        self.fields.resize(self.fields.len().next_multiple_of(8), 0);
        self.fields.push(code);
        self.fields.extend(variant(signature));
        if !matches!(signature, "y" | "g") {
            self.fields.resize(self.fields.len().next_multiple_of(4), 0);
        }
        self.fields.extend(value);
        self
    }

    fn field(self, code: u8, value: u32) -> Self {
        self.value(code, "u", &value.to_le_bytes())
    }

    fn text(self, code: u8, signature: &str, text: &str) -> Self {
        let value = if signature == "g" {
            variant(text)
        } else {
            string(text)
        };
        self.value(code, signature, &value)
    }

    fn body(self, signature: &str, body: Vec<u8>) -> Self {
        Self {
            body,
            ..self.text(8, "g", signature)
        }
    }

    fn bytes(self) -> Vec<u8> {
        let mut bytes = vec![b'l', self.kind, 0, 1];
        for number in [self.body.len(), 1, self.fields.len()] {
            bytes.extend((number as u32).to_le_bytes());
        }
        bytes.extend(self.fields);
        bytes.resize(bytes.len().next_multiple_of(8), 0);
        bytes.extend(self.body);
        bytes
    }
}

fn signal(member: &str) -> Raw {
    Raw::new(4)
        .text(1, "o", "/org/example/Reader")
        .text(2, "s", READER)
        .text(3, "s", member)
}

fn owner_changed(args: &[&str]) -> Vec<u8> {
    let mut body = vec![];
    for arg in args {
        body.resize(body.len().next_multiple_of(4), 0);
        body.extend(string(arg));
    }
    Raw::new(4)
        .text(1, "o", "/org/freedesktop/DBus")
        .text(2, "s", BUS)
        .text(3, "s", "NameOwnerChanged")
        .text(7, "s", BUS)
        .body(&"s".repeat(args.len()), body)
        .bytes()
}

/// A signal with the first argument of the match rule, but without the new owner.
fn broken_owner_change() -> Vec<u8> {
    owner_changed(&[READER, ""])
}

/// The reply to `GetNameOwner`: the bus owns its name itself, and `:1.7` owns that of the reader.
fn owner_reply(serial: NonZeroU32, call: &Message) -> Vec<u8> {
    let body = call.body();
    let owner = match body.deserialize().unwrap() {
        READER => ":1.7",
        name => name,
    };
    let reply = Raw::new(2).field(REPLY_SERIAL, serial.get());
    reply.body("s", string(owner)).bytes()
}

fn empty_reply(serial: NonZeroU32) -> Vec<u8> {
    Raw::new(2).field(REPLY_SERIAL, serial.get()).bytes()
}

fn hello_reply() -> Vec<u8> {
    let reply = Raw::new(2).field(REPLY_SERIAL, 1);
    reply.body("s", string(":1.5")).bytes()
}

fn string(text: &str) -> Vec<u8> {
    let len = (text.len() as u32).to_le_bytes();
    [&len, text.as_bytes(), &[0]].concat()
}

/// A signature, which is also what a variant starts with.
fn variant(signature: &str) -> Vec<u8> {
    [&[signature.len() as u8], signature.as_bytes(), &[0]].concat()
}

fn null() -> OwnedFd {
    std::fs::File::open("/dev/null").unwrap().into()
}

fn member(message: &Message) -> String {
    message.header().member().unwrap().to_string()
}

fn members(messages: &[Message]) -> Vec<String> {
    messages.iter().map(member).collect()
}

/// Receive a message whose bytes and descriptors came in along with the end of the handshake.
fn receive_first(mut bytes: Vec<u8>, mut fds: Vec<OwnedFd>) -> zbus::Result<Message> {
    let mut wire = Wire::default();
    block_on(wire.receive_message(1, &mut bytes, &mut fds))
}

/// Receive all messages in `wire`.
fn receive_all(wire: &mut Wire) -> zbus::Result<Vec<Message>> {
    let mut messages = vec![];
    while !wire.parts.is_empty() {
        messages.push(block_on(wire.receive_message(1, &mut vec![], &mut vec![]))?);
    }
    Ok(messages)
}

/// A connection to a bus that is past its handshake, and the end of the bus.
fn connect() -> anyhow::Result<(blocking::Connection, Bus)> {
    let (client, bus) = Bus::pair()?;
    let guid = "0123456789abcdef0123456789abcdef";
    let builder = Builder::authenticated_socket(client, guid)?;
    Ok((block_on(builder.build())?.into(), bus))
}

/// The first message that a connection to a bus passes on.
fn next_member_on_bus(bytes: Vec<u8>) -> anyhow::Result<String> {
    within_limit(move || {
        let (connection, mut bus) = connect()?;
        let mut messages = blocking::MessageIterator::from(&connection);
        bus.deliver(&bytes)?;
        let message = messages.next();
        Ok(member(&message.expect("the connection ended")?))
    })
}

/// The result of a handshake with a bus that sends `parts` and keeps the socket open.
fn handshake(parts: Vec<Part>) -> anyhow::Result<zbus::Result<(blocking::Connection, Bus)>> {
    within_limit(move || {
        let (client, mut bus) = Bus::pair()?;
        for (bytes, fds) in parts {
            bus.deliver_with(&bytes, fds)?;
        }
        let result = block_on(Builder::socket(client).build());
        Ok(result.map(|connection| (connection.into(), bus)))
    })
}

fn rejects_handshake(parts: Vec<Part>) -> anyhow::Result<()> {
    match handshake(parts)? {
        Err(zbus::Error::Handshake(_)) => Ok(()),
        result => anyhow::bail!("{:?}", result.map(drop)),
    }
}

/// Run `test` in a thread, so that a connection that hangs fails the test.
fn within_limit<T: Send + 'static>(
    test: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    let (sender, receiver) = mpsc::channel();
    let thread = thread::spawn(move || sender.send(test()));
    match receiver.recv_timeout(Duration::from_secs(20)) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => anyhow::bail!("the connection hangs"),
        Err(_) => std::panic::resume_unwind(thread.join().unwrap_err()),
    }
}

/// The end of a socket pair that the test plays the bus on.
struct Bus(Stream);

impl Bus {
    fn pair() -> io::Result<(Async<UnixStream>, Self)> {
        let (client, bus) = UnixStream::pair()?;
        Ok((Async::new(client)?, Self(Arc::new(Async::new(bus)?))))
    }

    fn deliver(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.deliver_with(bytes, vec![])
    }

    fn deliver_with(&mut self, mut bytes: &[u8], fds: Vec<OwnedFd>) -> io::Result<()> {
        let mut fds: Vec<_> = fds.iter().map(|fd| fd.as_fd()).collect();
        while !bytes.is_empty() {
            let len = block_on(self.0.sendmsg(bytes, &fds))?;
            bytes = &bytes[len..];
            fds.clear();
        }
        Ok(())
    }

    /// Answer each message that comes in, given its serial number and the message.
    fn answer(&self, answer: fn(NonZeroU32, &Message) -> Vec<Vec<u8>>) {
        let mut bus = Self(self.0.clone());
        thread::spawn(move || {
            while let Ok(call) = block_on(bus.0.receive_message(1, &mut vec![], &mut vec![])) {
                for bytes in answer(call.primary_header().serial_num(), &call) {
                    bus.deliver(&bytes).unwrap();
                }
            }
        });
    }
}

/// The read half of a socket that ends after `parts`. Each of them is what one read can get.
#[derive(Debug, Default)]
struct Wire {
    parts: VecDeque<Part>,
    largest_read: usize,
}

impl Wire {
    fn new(parts: impl IntoIterator<Item = Part>) -> Self {
        Self {
            parts: parts.into_iter().collect(),
            largest_read: 0,
        }
    }
}

impl ReadHalf for Wire {
    // The signature is the one that the `async_trait` macro gives this method of the trait.
    fn recvmsg<'s, 'b, 'f>(
        &'s mut self,
        buffer: &'b mut [u8],
    ) -> Pin<Box<dyn Future<Output = io::Result<(usize, Vec<OwnedFd>)>> + Send + 'f>>
    where
        's: 'f,
        'b: 'f,
        Self: 'f,
    {
        self.largest_read = self.largest_read.max(buffer.len());
        let read = self.parts.front_mut().map_or((0, vec![]), |(bytes, fds)| {
            let len = bytes.len().min(buffer.len());
            buffer[..len].copy_from_slice(&bytes[..len]);
            bytes.drain(..len);
            (len, std::mem::take(fds))
        });
        if self
            .parts
            .front()
            .is_some_and(|(bytes, _)| bytes.is_empty())
        {
            self.parts.pop_front();
        }
        Box::pin(ready(Ok(read)))
    }
}
