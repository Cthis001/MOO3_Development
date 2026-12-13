//! TCP connections and the handshake. Star topology: clients talk only to
//! the host. Every socket has `TCP_NODELAY` set, since turns are made of
//! many small messages.

use crate::frame;
use crate::message::{Digest, Message};
use crate::wire::WireError;
use std::fmt;
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Debug)]
pub enum NetError {
    Io(io::Error),
    Wire(WireError),
    /// A frame that is not a frame (length below the type's two bytes).
    Malformed(String),
    TooLarge {
        kind: u16,
        len: usize,
    },
    /// The other side refused the handshake, or we refused it.
    Refused(String),
    /// A message that does not belong at this point.
    Unexpected(Box<Message>),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::Io(e) => write!(f, "connection: {e}"),
            NetError::Wire(e) => write!(f, "bad message: {e}"),
            NetError::Malformed(m) => write!(f, "bad frame: {m}"),
            NetError::TooLarge { kind, len } => {
                write!(f, "message type {kind} of {len} bytes is too large")
            }
            NetError::Refused(r) => write!(f, "refused: {r}"),
            NetError::Unexpected(m) => write!(f, "unexpected message {m:?}"),
        }
    }
}

impl std::error::Error for NetError {}

impl From<io::Error> for NetError {
    fn from(e: io::Error) -> Self {
        NetError::Io(e)
    }
}

impl From<WireError> for NetError {
    fn from(e: WireError) -> Self {
        NetError::Wire(e)
    }
}

/// What both ends must share to play together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Versions {
    /// Wire format, [`crate::PROTOCOL`].
    pub protocol: u16,
    /// [`crate::build_id`] of this build.
    pub build: Digest,
    /// [`crate::data_id`] of the rule files read from the install.
    pub data: Digest,
}

impl Versions {
    /// Why `other` cannot play with us, if it cannot.
    pub fn mismatch(&self, other: &Versions) -> Option<String> {
        if self.protocol != other.protocol {
            Some(format!(
                "protocol {} here, {} there",
                self.protocol, other.protocol
            ))
        } else if self.build != other.build {
            Some("the game builds differ".into())
        } else if self.data != other.data {
            Some("the game's rule files differ".into())
        } else {
            None
        }
    }
}

/// One TCP connection carrying framed messages.
#[derive(Debug)]
pub struct Connection {
    stream: TcpStream,
}

impl Connection {
    pub fn connect(addr: impl ToSocketAddrs) -> Result<Self, NetError> {
        Self::from_stream(TcpStream::connect(addr)?)
    }

    pub fn from_stream(stream: TcpStream) -> Result<Self, NetError> {
        stream.set_nodelay(true)?;
        Ok(Self { stream })
    }

    pub fn peer(&self) -> Result<SocketAddr, NetError> {
        Ok(self.stream.peer_addr()?)
    }

    /// How long `recv` waits before failing; `None` waits forever.
    pub fn set_timeout(&self, t: Option<Duration>) -> Result<(), NetError> {
        self.stream.set_read_timeout(t)?;
        Ok(())
    }

    /// Whether something has arrived to `recv`, waiting up to `wait`
    /// (at least a millisecond). Nothing is read, so a message is never
    /// cut in two by a timeout. A closed connection counts as ready, for
    /// `recv` to report it.
    pub fn ready(&self, wait: Duration) -> Result<bool, NetError> {
        self.stream
            .set_read_timeout(Some(wait.max(Duration::from_millis(1))))?;
        let mut b = [0u8; 1];
        let r = match self.stream.peek(&mut b) {
            Ok(_) => Ok(true),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                Ok(false)
            }
            Err(e) => Err(e.into()),
        };
        self.stream.set_read_timeout(None)?;
        r
    }

    pub fn send(&mut self, m: &Message) -> Result<(), NetError> {
        frame::write(&mut self.stream, m)
    }

    pub fn recv(&mut self) -> Result<Message, NetError> {
        frame::read(&mut self.stream)
    }

    /// Client side of the handshake: send `Hello`, and get the client id
    /// from `Welcome`, or the host's reason from `Refused`.
    pub fn hello(&mut self, versions: &Versions, name: &str) -> Result<u8, NetError> {
        self.send(&Message::Hello {
            protocol: versions.protocol,
            build: versions.build,
            data: versions.data,
            name: name.to_owned(),
        })?;
        match self.recv()? {
            Message::Welcome { client } => Ok(client),
            Message::Refused { reason } => Err(NetError::Refused(reason)),
            other => Err(NetError::Unexpected(Box::new(other))),
        }
    }
}

/// How long a new connection has to say `Hello`.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

/// The host's listening socket.
#[derive(Debug)]
pub struct Host {
    /// `None` for a host reached only through a relay (4.9).
    listener: Option<TcpListener>,
    versions: Versions,
    next_client: u8,
}

impl Host {
    pub fn bind(addr: impl ToSocketAddrs, versions: Versions) -> Result<Self, NetError> {
        Ok(Self {
            listener: Some(TcpListener::bind(addr)?),
            versions,
            next_client: 1,
        })
    }

    /// A host with no listening socket, whose clients arrive through a
    /// relay and are passed to [`admit`](Self::admit).
    pub fn unlistening(versions: Versions) -> Self {
        Self {
            listener: None,
            versions,
            next_client: 1,
        }
    }

    pub fn local_addr(&self) -> Result<SocketAddr, NetError> {
        match &self.listener {
            Some(l) => Ok(l.local_addr()?),
            None => Err(NetError::Io(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "this host has no listening socket",
            ))),
        }
    }

    /// Wait for a client and run the host side of the handshake. A client
    /// with another protocol, build or rule files is told why and
    /// refused; the error carries the same reason. Returns the connection,
    /// the client id given and the name the client sent.
    pub fn accept(&mut self) -> Result<(Connection, u8, String), NetError> {
        let listener = self.listener.as_ref().ok_or_else(|| {
            NetError::Io(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "this host has no listening socket",
            ))
        })?;
        let (stream, _) = listener.accept()?;
        self.admit(Connection::from_stream(stream)?)
    }

    /// Run the host side of the handshake on a connection that arrived
    /// another way (through a relay).
    pub fn admit(&mut self, mut conn: Connection) -> Result<(Connection, u8, String), NetError> {
        conn.set_timeout(Some(HELLO_TIMEOUT))?;
        let (theirs, name) = match conn.recv()? {
            Message::Hello {
                protocol,
                build,
                data,
                name,
            } => (
                Versions {
                    protocol,
                    build,
                    data,
                },
                name,
            ),
            other => {
                let _ = conn.send(&Message::Refused {
                    reason: "expected Hello".into(),
                });
                return Err(NetError::Unexpected(Box::new(other)));
            }
        };
        if let Some(reason) = self.versions.mismatch(&theirs) {
            let _ = conn.send(&Message::Refused {
                reason: reason.clone(),
            });
            return Err(NetError::Refused(reason));
        }
        let client = self.next_client;
        self.next_client = self.next_client.wrapping_add(1).max(1);
        conn.send(&Message::Welcome { client })?;
        conn.set_timeout(None)?;
        Ok((conn, client, name))
    }
}
