//! Test the header decoder used by the Linux accessibility bridge entirely in memory.
use zbus::{
    message::{Header, NATIVE_ENDIAN_SIG, PrimaryHeader, Type},
    zvariant::{ObjectPath, Value, serialized::Context, to_bytes},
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
