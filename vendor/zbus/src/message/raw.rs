//! Walk over encoded values without decoding them.
//!
//! Decoding a value that a peer chose can take hundreds of times the memory of its bytes. It also
//! fails on some values that a bus passes on.

use zvariant::Endian;

/// A position in the bytes of a message, or in those of its body.
///
/// The alignment of a value counts from the start of the bytes. Every method returns `None` if the
/// bytes don't hold what is expected.
#[derive(Debug, Clone)]
pub(crate) struct Reader<'b> {
    bytes: &'b [u8],
    pos: usize,
    endian: Endian,
}

impl<'b> Reader<'b> {
    pub fn new(bytes: &'b [u8], pos: usize, endian: Endian) -> Self {
        Self { bytes, pos, endian }
    }

    pub fn is_done(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    /// Skip the padding before a value of the first type in `signature`.
    pub fn align(&mut self, signature: &[u8]) -> Option<()> {
        self.padding(alignment(*signature.first()?))
    }

    pub fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|byte| byte[0])
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.padding(4)?;
        self.take(4).map(|bytes| self.endian.read_u32(bytes))
    }

    /// Read a string, or an object path.
    pub fn string(&mut self) -> Option<&'b str> {
        let len = self.u32()?;
        self.terminated(len as usize)
    }

    pub fn signature(&mut self) -> Option<&'b str> {
        let len = self.u8()?;
        self.terminated(len.into())
    }

    /// Skip a value of the first complete type of `signature`, in `depth` containers. The result is
    /// the rest of `signature`.
    ///
    /// This only checks the padding and what tells where the value ends. An array is skipped as a
    /// whole, whatever the type of its elements.
    pub fn skip_value<'s>(&mut self, signature: &'s [u8], depth: u8) -> Option<&'s [u8]> {
        // A value can be in no more containers, which also keeps the recursion bounded.
        if depth > MAX_DEPTH {
            return None;
        }
        self.align(signature)?;
        let (&code, mut rest) = signature.split_first()?;
        match code {
            // The length of a string, or of a signature, doesn't count the 0 that ends it.
            b's' | b'o' => {
                let len = self.u32()?;
                self.take((len as usize).checked_add(1)?)?;
            }
            b'g' => {
                let len = self.u8()?;
                self.take(usize::from(len) + 1)?;
            }
            b'v' => self.skip_variant(depth)?,
            // The length of an array doesn't count the padding before its first element.
            b'a' => {
                let element_len = complete_type_len(rest)?;
                let len = self.u32()?;
                self.align(rest)?;
                self.take(len as usize)?;
                rest = &rest[element_len..];
            }
            b'(' => {
                while !rest.starts_with(b")") {
                    rest = self.skip_value(rest, depth + 1)?;
                }
                rest = &rest[1..];
            }
            // The values of the other basic types are of a fixed size, which is their alignment.
            code if is_basic(code) => {
                self.take(alignment(code))?;
            }
            _ => return None,
        }

        Some(rest)
    }

    /// Skip a variant in `depth` containers: the signature of its value, then the value.
    pub fn skip_variant(&mut self, depth: u8) -> Option<()> {
        let signature = self.variant_signature()?;

        // The signature of a variant is that of a single type.
        self.skip_value(signature, depth + 1)?
            .is_empty()
            .then_some(())
    }

    /// Read the signature that a variant starts with.
    pub fn variant_signature(&mut self) -> Option<&'b [u8]> {
        let len = self.u8()?;
        let signature = self.take(len.into())?;

        (self.u8()? == 0).then_some(signature)
    }

    fn take(&mut self, len: usize) -> Option<&'b [u8]> {
        let end = self.pos.checked_add(len)?;
        let taken = self.bytes.get(self.pos..end)?;
        self.pos = end;

        Some(taken)
    }

    /// Skip the padding before a value with `alignment`. All of it has to be 0.
    pub fn padding(&mut self, alignment: usize) -> Option<()> {
        let len = crate::padding_for_n_bytes(self.pos, alignment);

        self.take(len)?.iter().all(|byte| *byte == 0).then_some(())
    }

    fn terminated(&mut self, len: usize) -> Option<&'b str> {
        let string = self.take(len)?;
        if self.u8()? != 0 {
            return None;
        }

        std::str::from_utf8(string).ok()
    }
}

/// The length of the first complete type of `signature`.
fn complete_type_len(signature: &[u8]) -> Option<usize> {
    match signature.first()? {
        b'a' => Some(1 + complete_type_len(&signature[1..])?),
        b'(' | b'{' => {
            let mut len = 1;
            while !matches!(signature.get(len), Some(b')' | b'}')) {
                len += complete_type_len(signature.get(len..)?)?;
            }

            Some(len + 1)
        }
        code if is_basic(*code) => Some(1),
        _ => None,
    }
}

/// Whether `code` is that of a basic type, or of a variant: a complete type of a single code.
fn is_basic(code: u8) -> bool {
    b"ybnqiuhxtdsogv".contains(&code)
}

/// The alignment of a value of the type whose code is `code`.
fn alignment(code: u8) -> usize {
    match code {
        b'y' | b'g' | b'v' => 1,
        b'n' | b'q' => 2,
        b'x' | b't' | b'd' | b'(' | b'{' => 8,
        _ => 4,
    }
}

/// The most containers that a value can be in, as the D-Bus specification has it.
const MAX_DEPTH: u8 = 64;
