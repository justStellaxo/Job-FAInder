#[cfg(feature = "p2p")]
pub mod channel;
#[cfg(feature = "p2p")]
pub use channel::Channel;

mod split;
pub use split::{BoxedSplit, Split};

mod tcp;
mod unix;
mod vsock;

#[cfg(not(feature = "tokio"))]
use async_io::Async;
#[cfg(not(feature = "tokio"))]
use std::sync::Arc;
use std::{io, mem};
use tracing::trace;

use crate::{
    fdo::ConnectionCredentials,
    message::{
        self,
        header::{message_len, MIN_MESSAGE_SIZE},
        PrimaryHeader, QuickFields,
    },
    Message,
};
#[cfg(unix)]
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use zvariant::{
    serialized::{self, Context},
    Endian,
};

#[cfg(unix)]
type RecvmsgResult = io::Result<(usize, Vec<OwnedFd>)>;

#[cfg(not(unix))]
type RecvmsgResult = io::Result<usize>;

/// Trait representing some transport layer over which the DBus protocol can be used
///
/// In order to allow simultaneous reading and writing, this trait requires you to split the socket
/// into a read half and a write half. The reader and writer halves can be any types that implement
/// [`ReadHalf`] and [`WriteHalf`] respectively.
///
/// The crate provides implementations for `async_io` and `tokio`'s `UnixStream` wrappers if you
/// enable the corresponding crate features (`async_io` is enabled by default).
///
/// You can implement it manually to integrate with other runtimes or other dbus transports.  Feel
/// free to submit pull requests to add support for more runtimes to zbus itself so rust's orphan
/// rules don't force the use of a wrapper struct (and to avoid duplicating the work across many
/// projects).
pub trait Socket {
    type ReadHalf: ReadHalf;
    type WriteHalf: WriteHalf;

    /// Split the socket into a read half and a write half.
    fn split(self) -> Split<Self::ReadHalf, Self::WriteHalf>
    where
        Self: Sized;
}

/// The read half of a socket.
///
/// See [`Socket`] for more details.
#[async_trait::async_trait]
pub trait ReadHalf: std::fmt::Debug + Send + Sync + 'static {
    /// Receive a message on the socket.
    ///
    /// This is the higher-level method to receive a full D-Bus message.
    ///
    /// The default implementation uses `recvmsg` to receive the message. Implementers should
    /// override either this or `recvmsg`. Note that if you override this method, zbus will not be
    /// able perform an authentication handshake and hence will skip the handshake. Therefore your
    /// implementation will only be useful for pre-authenticated connections or connections that do
    /// not require authentication.
    ///
    /// # Parameters
    ///
    /// - `seq`: The sequence number of the message. The returned message should have this sequence.
    /// - `already_received_bytes`: Sometimes, zbus already received some bytes from the socket
    ///   belonging to the first message(s) (as part of the connection handshake process). This is
    ///   the buffer containing those bytes (if any). If you're implementing this method, most
    ///   likely you can safely ignore this parameter.
    /// - `already_received_fds`: Same goes for file descriptors belonging to first messages.
    ///
    /// # Errors
    ///
    /// An error ends the connection, unless it's about an invalid message from a bus. For that,
    /// this method has to put the whole message at the start of `already_received_bytes`, and drop
    /// its file descriptors. The connection takes the message out. What is left goes to the next
    /// call of this method. The default implementation does all of this.
    async fn receive_message(
        &mut self,
        seq: u64,
        already_received_bytes: &mut Vec<u8>,
        #[cfg(unix)] already_received_fds: &mut Vec<std::os::fd::OwnedFd>,
    ) -> crate::Result<Message> {
        loop {
            #[cfg(unix)]
            let mut fds = vec![];
            let mut bytes = vec![];
            // The rest of these only goes back if the connection can go on after this message.
            let mut received = mem::take(already_received_bytes);
            read_up_to(
                self,
                MIN_MESSAGE_SIZE,
                &mut bytes,
                &mut received,
                #[cfg(unix)]
                &mut fds,
                #[cfg(unix)]
                already_received_fds,
            )
            .await?;

            // The D-Bus specification requires messages of unknown types to be ignored if they are
            // well-formed. So we take such a message for a signal. That checks the rest of the
            // message like that of any other.
            let unknown_type = bytes[1] > message::Type::Signal as u8;
            if unknown_type {
                bytes[1] = message::Type::Signal as u8;
            }

            let (primary_header, fields_len) = PrimaryHeader::read(&bytes)?;
            // The D-Bus specification requires a message of another version of the protocol to end
            // the connection.
            if primary_header.protocol_version() != 1 {
                return Err(crate::Error::InvalidField);
            }

            // By this point we have a full primary header, so we know the exact length of the
            // complete message.
            let len = message_len(primary_header.body_len(), fields_len)?;
            read_up_to(
                self,
                len,
                &mut bytes,
                &mut received,
                #[cfg(unix)]
                &mut fds,
                #[cfg(unix)]
                already_received_fds,
            )
            .await?;

            // If we reach here, the message is complete.
            let endian = Endian::from(primary_header.endian_sig());

            #[cfg(unix)]
            if !already_received_fds.is_empty() {
                let msg = serialized::Data::new(&*bytes, Context::new_dbus(endian, 0));
                let fields = QuickFields::read_numbers(&msg, fields_len)?;
                let num_fds = fields.unix_fds().unwrap_or(0) as usize;
                if num_fds > already_received_fds.len() {
                    return Err(crate::Error::MissingParameter("Missing file descriptors"));
                }
                // The rest of them belong to the messages after this one.
                fds.extend(already_received_fds.drain(..num_fds));
            }

            let ctxt = Context::new_dbus(endian, 0);
            #[cfg(unix)]
            let bytes = serialized::Data::new_fds(bytes, ctxt, fds);
            #[cfg(not(unix))]
            let bytes = serialized::Data::new(bytes, ctxt);
            let msg = Message::from_raw_parts(bytes.clone(), seq);
            if msg.is_err() {
                // The message goes back too. A connection to a bus can then ignore it.
                received.splice(..0, bytes.iter().copied());
            }
            *already_received_bytes = received;
            if !unknown_type || msg.is_err() {
                return msg;
            }
            trace!("Ignored a message of an unknown type");
        }
    }

    /// Attempt to receive bytes from the socket.
    ///
    /// On success, returns the number of bytes read as well as a `Vec` containing
    /// any associated file descriptors.
    ///
    /// The default implementation simply panics. Implementers must override either `read_message`
    /// or this method.
    async fn recvmsg(&mut self, _buf: &mut [u8]) -> RecvmsgResult {
        unimplemented!("`ReadHalf` implementers must either override `read_message` or `recvmsg`");
    }

    /// Supports passing file descriptors.
    ///
    /// Default implementation returns `false`.
    fn can_pass_unix_fd(&self) -> bool {
        false
    }

    /// Return the peer credentials.
    async fn peer_credentials(&mut self) -> io::Result<ConnectionCredentials> {
        Ok(ConnectionCredentials::default())
    }
}

/// The write half of a socket.
///
/// See [`Socket`] for more details.
#[async_trait::async_trait]
pub trait WriteHalf: std::fmt::Debug + Send + Sync + 'static {
    /// Send a message on the socket.
    ///
    /// This is the higher-level method to send a full D-Bus message.
    ///
    /// The default implementation uses `sendmsg` to send the message. Implementers should override
    /// either this or `sendmsg`.
    async fn send_message(&mut self, msg: &Message) -> crate::Result<()> {
        let data = msg.data();
        let serial = msg.primary_header().serial_num();

        trace!("Sending message: {:?}", msg);
        let mut pos = 0;
        while pos < data.len() {
            #[cfg(unix)]
            let fds = if pos == 0 {
                data.fds().iter().map(|f| f.as_fd()).collect()
            } else {
                vec![]
            };
            pos += self
                .sendmsg(
                    &data[pos..],
                    #[cfg(unix)]
                    &fds,
                )
                .await?;
        }
        trace!("Sent message with serial: {}", serial);

        Ok(())
    }

    /// Attempt to send a message on the socket
    ///
    /// On success, return the number of bytes written. There may be a partial write, in
    /// which case the caller is responsible of sending the remaining data by calling this
    /// method again until everything is written or it returns an error of kind `WouldBlock`.
    ///
    /// If at least one byte has been written, then all the provided file descriptors will
    /// have been sent as well, and should not be provided again in subsequent calls.
    ///
    /// If the underlying transport does not support transmitting file descriptors, this
    /// will return `Err(ErrorKind::InvalidInput)`.
    ///
    /// The default implementation simply panics. Implementers must override either `send_message`
    /// or this method.
    async fn sendmsg(
        &mut self,
        _buffer: &[u8],
        #[cfg(unix)] _fds: &[BorrowedFd<'_>],
    ) -> io::Result<usize> {
        unimplemented!("`WriteHalf` implementers must either override `send_message` or `sendmsg`");
    }

    /// The dbus daemon on `freebsd` and `dragonfly` currently requires sending the zero byte
    /// as a separate message with SCM_CREDS, as part of the `EXTERNAL` authentication on unix
    /// sockets. This method is used by the authentication machinery in zbus to send this
    /// zero byte. Socket implementations based on unix sockets should implement this method.
    #[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
    async fn send_zero_byte(&mut self) -> io::Result<Option<usize>> {
        Ok(None)
    }

    /// Close the socket.
    ///
    /// After this call, it is valid for all reading and writing operations to fail.
    async fn close(&mut self) -> io::Result<()>;

    /// Supports passing file descriptors.
    ///
    /// Default implementation returns `false`.
    fn can_pass_unix_fd(&self) -> bool {
        false
    }

    /// Return the peer credentials.
    async fn peer_credentials(&mut self) -> io::Result<ConnectionCredentials> {
        Ok(ConnectionCredentials::default())
    }
}

/// Read the rest of the first `len` bytes of a message, after those in `bytes`.
///
/// What the handshake already received comes first. The rest comes from `socket`. The file
/// descriptors that come along with it go in `fds`. Those that the handshake received stay in
/// `already_received_fds`.
async fn read_up_to<S>(
    socket: &mut S,
    len: usize,
    bytes: &mut Vec<u8>,
    already_received_bytes: &mut Vec<u8>,
    #[cfg(unix)] fds: &mut Vec<OwnedFd>,
    #[cfg(unix)] already_received_fds: &[OwnedFd],
) -> crate::Result<()>
where
    S: ReadHalf + ?Sized,
{
    let num_received = already_received_bytes.len().min(len - bytes.len());
    bytes.extend(already_received_bytes.drain(..num_received));

    let mut pos = bytes.len();
    while pos < len {
        if pos == bytes.len() {
            // The peer may never send as much as the header of the message says. So we double the
            // room each time that it's full, up to the length of the message.
            let room = (len - pos).min(pos.max(ROOM_MIN));
            bytes.reserve_exact(room);
            bytes.resize(pos + room, 0);
        }
        let received = socket.recvmsg(&mut bytes[pos..]).await?;
        #[cfg(unix)]
        let (read, received_fds) = received;
        #[cfg(unix)]
        if !received_fds.is_empty() {
            // The D-Bus specification has the peer send all the FDs of a message at the same time.
            // Those that the handshake received are of this message, as it didn't receive any of
            // the messages after this one.
            if !fds.is_empty() || !already_received_fds.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "received the file descriptors of a message in parts",
                )
                .into());
            }
            *fds = received_fds;
        }
        #[cfg(not(unix))]
        let read = received;
        if read == 0 {
            return Err(
                io::Error::new(io::ErrorKind::UnexpectedEof, "failed to receive message").into(),
            );
        }
        pos += read;
    }

    Ok(())
}

/// Take the message that [`ReadHalf::receive_message`] failed on out of `bytes`, if a connection to
/// a bus ignores it. The default implementation puts it back there.
///
/// The result is what the message says of itself, but only the fields that are numbers. It's `None`
/// if `bytes` don't start with a whole message that is invalid. It's also `None` for a message of
/// another version of the protocol. The D-Bus specification requires a connection to end on such a
/// message.
pub(super) fn take_ignored_message(bytes: &mut Vec<u8>) -> Option<(PrimaryHeader, QuickFields)> {
    // `PrimaryHeader::read` fails on an unknown type. So a message of one is taken for a signal, as
    // in `ReadHalf::receive_message`.
    let mut start: [u8; MIN_MESSAGE_SIZE] = bytes.get(..MIN_MESSAGE_SIZE)?.try_into().ok()?;
    start[1] = start[1].min(message::Type::Signal as u8);
    let (primary_header, fields_len) = PrimaryHeader::read(&start).ok()?;
    let len = message_len(primary_header.body_len(), fields_len).ok()?;
    if len > bytes.len() || primary_header.protocol_version() != 1 {
        return None;
    }
    let ctxt = Context::new_dbus(Endian::from(primary_header.endian_sig()), 0);
    let msg = serialized::Data::new(&bytes[..len], ctxt);
    // If the message is valid, the read half failed on something else.
    if QuickFields::read(&msg, fields_len).is_ok() {
        return None;
    }
    let fields = QuickFields::read_numbers(&msg, fields_len).ok()?;
    // The allocation of the message is freed.
    *bytes = bytes.split_off(len);

    Some((primary_header, fields))
}

/// The least room to make for the rest of a message, unless less of it is left.
///
/// This is more than a Unix socket holds by default on Linux, so one read can take all of that in.
const ROOM_MIN: usize = 256 * 1024;

#[async_trait::async_trait]
impl ReadHalf for Box<dyn ReadHalf> {
    fn can_pass_unix_fd(&self) -> bool {
        (**self).can_pass_unix_fd()
    }

    async fn receive_message(
        &mut self,
        seq: u64,
        already_received_bytes: &mut Vec<u8>,
        #[cfg(unix)] already_received_fds: &mut Vec<std::os::fd::OwnedFd>,
    ) -> crate::Result<Message> {
        (**self)
            .receive_message(
                seq,
                already_received_bytes,
                #[cfg(unix)]
                already_received_fds,
            )
            .await
    }

    async fn recvmsg(&mut self, buf: &mut [u8]) -> RecvmsgResult {
        (**self).recvmsg(buf).await
    }

    async fn peer_credentials(&mut self) -> io::Result<ConnectionCredentials> {
        (**self).peer_credentials().await
    }
}

#[async_trait::async_trait]
impl WriteHalf for Box<dyn WriteHalf> {
    async fn send_message(&mut self, msg: &Message) -> crate::Result<()> {
        (**self).send_message(msg).await
    }

    async fn sendmsg(
        &mut self,
        buffer: &[u8],
        #[cfg(unix)] fds: &[BorrowedFd<'_>],
    ) -> io::Result<usize> {
        (**self)
            .sendmsg(
                buffer,
                #[cfg(unix)]
                fds,
            )
            .await
    }

    #[cfg(any(target_os = "freebsd", target_os = "dragonfly"))]
    async fn send_zero_byte(&mut self) -> io::Result<Option<usize>> {
        (**self).send_zero_byte().await
    }

    async fn close(&mut self) -> io::Result<()> {
        (**self).close().await
    }

    fn can_pass_unix_fd(&self) -> bool {
        (**self).can_pass_unix_fd()
    }

    async fn peer_credentials(&mut self) -> io::Result<ConnectionCredentials> {
        (**self).peer_credentials().await
    }
}

#[cfg(not(feature = "tokio"))]
impl<T> Socket for Async<T>
where
    T: std::fmt::Debug + Send + Sync,
    Arc<Async<T>>: ReadHalf + WriteHalf,
{
    type ReadHalf = Arc<Async<T>>;
    type WriteHalf = Arc<Async<T>>;

    fn split(self) -> Split<Self::ReadHalf, Self::WriteHalf> {
        let arc = Arc::new(self);

        Split {
            read: arc.clone(),
            write: arc,
        }
    }
}
