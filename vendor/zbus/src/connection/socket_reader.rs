use std::{collections::HashMap, num::NonZeroU32, sync::Arc};

use event_listener::Event;
use tracing::{debug, instrument, trace};

use crate::{
    async_lock::Mutex,
    connection::MsgBroadcaster,
    message::{Builder, Fields, Header, PrimaryHeader, Type},
    Executor, Message, OwnedMatchRule, Task,
};

use super::socket::{take_ignored_message, ReadHalf};

#[derive(Debug)]
pub(crate) struct SocketReader {
    socket: Box<dyn ReadHalf>,
    senders: Arc<Mutex<HashMap<Option<OwnedMatchRule>, MsgBroadcaster>>>,
    already_received_bytes: Vec<u8>,
    #[cfg(unix)]
    already_received_fds: Vec<std::os::fd::OwnedFd>,
    prev_seq: u64,
    activity_event: Arc<Event>,
    /// Whether the connection is to a bus. Such a connection ignores invalid messages.
    is_bus: bool,
}

impl SocketReader {
    pub fn new(
        socket: Box<dyn ReadHalf>,
        senders: Arc<Mutex<HashMap<Option<OwnedMatchRule>, MsgBroadcaster>>>,
        already_received_bytes: Vec<u8>,
        #[cfg(unix)] already_received_fds: Vec<std::os::fd::OwnedFd>,
        activity_event: Arc<Event>,
        is_bus: bool,
    ) -> Self {
        Self {
            socket,
            senders,
            already_received_bytes,
            #[cfg(unix)]
            already_received_fds,
            prev_seq: 0,
            activity_event,
            is_bus,
        }
    }

    pub fn spawn(self, executor: &Executor<'_>) -> Task<()> {
        executor.spawn(self.receive_msg(), "socket reader")
    }

    // Keep receiving messages and put them on the queue.
    #[instrument(name = "socket reader", skip(self))]
    async fn receive_msg(mut self) {
        loop {
            trace!("Waiting for message on the socket..");
            let msg = self.read_socket().await;
            match &msg {
                Ok(msg) => trace!("Message received on the socket: {:?}", msg),
                Err(e) => trace!("Error reading from the socket: {:?}", e),
            };

            let mut senders = self.senders.lock().await;
            for (rule, sender) in &*senders {
                if let Ok(msg) = &msg {
                    if let Some(rule) = rule.as_ref() {
                        match rule.matches(msg) {
                            Ok(true) => (),
                            Ok(false) => continue,
                            Err(e) => {
                                debug!("Error matching message against rule: {:?}", e);

                                continue;
                            }
                        }
                    }
                }

                if let Err(e) = sender.broadcast_direct(msg.clone()).await {
                    // An error would be due to either of these:
                    //
                    // 1. the channel is closed.
                    // 2. No active receivers.
                    //
                    // In either case, just log it.
                    trace!(
                        "Error broadcasting message to stream for `{:?}`: {:?}",
                        rule,
                        e
                    );
                }
            }
            trace!("Broadcasted to all streams: {:?}", msg);

            if msg.is_err() {
                senders.clear();
                trace!("Socket reading task stopped");

                return;
            }
        }
    }

    #[instrument]
    async fn read_socket(&mut self) -> crate::Result<Message> {
        loop {
            // Each read that starts is activity, also the one after a message that is ignored.
            self.activity_event.notify(usize::MAX);
            let seq = self.prev_seq + 1;
            let received = self
                .socket
                .receive_message(
                    seq,
                    &mut self.already_received_bytes,
                    #[cfg(unix)]
                    &mut self.already_received_fds,
                )
                .await;
            let error = match received {
                Ok(msg) => {
                    self.prev_seq = seq;

                    return Ok(msg);
                }
                Err(e) => e,
            };

            // The specification recommends to drop the connection on an invalid message. But the
            // buses check the messages that they pass on, and they don't agree on what makes a
            // message valid. The connection is to the bus, and not to the peer that made the
            // message. So we ignore the message, as sd-bus does.
            let ignored = if self.is_bus {
                take_ignored_message(&mut self.already_received_bytes)
            } else {
                None
            };
            let Some((header, fields)) = ignored else {
                return Err(error);
            };
            debug!("Ignored an invalid message: {error}");
            // The message takes a position too, so that a call fails on its reply in the right
            // place among the other messages.
            self.prev_seq = seq;
            if let (Type::MethodReturn | Type::Error, Some(call)) =
                (header.msg_type(), fields.reply_serial())
            {
                // No other reply comes for the call, which would wait for good.
                return error_reply(call, &error, seq);
            }
        }
    }
}

/// An error in the place of an invalid reply to the method call with the serial number `call`.
fn error_reply(call: NonZeroU32, error: &crate::Error, seq: u64) -> crate::Result<Message> {
    let mut header = PrimaryHeader::new(Type::MethodCall, 0);
    header.set_serial_num(call);
    let name = "org.freedesktop.DBus.Error.InconsistentMessage";
    #[allow(deprecated)]
    let reply = Builder::error(&Header::new(header, Fields::new()), name)?
        .build(&format!("Invalid reply: {error}"))?;

    Message::from_raw_parts(reply.data().clone(), seq)
}
