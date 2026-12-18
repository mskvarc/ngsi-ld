use bytes::BytesMut;
use rumqttc::{
    mqttbytes::{Error as V311Error, v4::Packet as V311Packet},
    v5::mqttbytes::{Error as V5Error, v5::Packet as V5Packet},
};
use std::{marker::PhantomData, net::SocketAddr};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

/// The largest packet the server reads.
const MAX_PACKET: usize = 1024 * 1024;

/// The packets of one version of MQTT, as `rumqttc` reads and writes them.
pub(crate) trait Codec {
    /// A packet.
    type Packet;

    /// The packet at the start of `buffer`, taken from it, or none while the buffer holds only part of it.
    fn read(buffer: &mut BytesMut) -> Option<Self::Packet>;

    /// Writes `packet` at the end of `buffer`.
    fn write(packet: &Self::Packet, buffer: &mut BytesMut);
}

/// The packets of MQTT 5.0.
#[derive(Debug)]
pub(crate) struct V5;

impl Codec for V5 {
    type Packet = V5Packet;

    fn read(buffer: &mut BytesMut) -> Option<V5Packet> {
        match V5Packet::read(buffer, Some(u32::try_from(MAX_PACKET).unwrap())) {
            Ok(packet) => Some(packet),
            Err(V5Error::InsufficientBytes(_)) => None,
            Err(error) => panic!("the client sent a packet that is not MQTT 5.0: {error}"),
        }
    }

    fn write(packet: &V5Packet, buffer: &mut BytesMut) {
        packet.write(buffer, None).unwrap();
    }
}

/// The packets of MQTT 3.1.1.
#[derive(Debug)]
pub(crate) struct V311;

impl Codec for V311 {
    type Packet = V311Packet;

    fn read(buffer: &mut BytesMut) -> Option<V311Packet> {
        match V311Packet::read(buffer, MAX_PACKET) {
            Ok(packet) => Some(packet),
            Err(V311Error::InsufficientBytes(_)) => None,
            Err(error) => panic!("the client sent a packet that is not MQTT 3.1.1: {error}"),
        }
    }

    fn write(packet: &V311Packet, buffer: &mut BytesMut) {
        packet.write(buffer, MAX_PACKET).unwrap();
    }
}

/// The socket of the server, on the loopback interface.
#[derive(Debug)]
pub(crate) struct Server(TcpListener);

impl Server {
    /// A server on a port the system chooses.
    pub(crate) async fn bind() -> Server {
        Server(TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await.unwrap())
    }

    /// The port the server listens on.
    pub(crate) fn port(&self) -> u16 {
        self.0.local_addr().unwrap().port()
    }

    /// The next connection, speaking the packets of `C`.
    pub(crate) async fn accept<C: Codec>(&self) -> Connection<C> {
        let (stream, _) = self.0.accept().await.unwrap();
        Connection {
            stream,
            buffer: BytesMut::new(),
            codec: PhantomData,
        }
    }
}

/// A connection of a client to the server, speaking the packets of `C`.
#[derive(Debug)]
pub(crate) struct Connection<C> {
    /// The connection.
    stream: TcpStream,
    /// What the client sent and the server has not read yet.
    buffer: BytesMut,
    /// The version of MQTT spoken.
    codec: PhantomData<C>,
}

impl<C: Codec> Connection<C> {
    /// The next packet the client sends.
    pub(crate) async fn read(&mut self) -> C::Packet {
        loop {
            if let Some(packet) = C::read(&mut self.buffer) {
                return packet;
            }
            let read = self.stream.read_buf(&mut self.buffer).await.unwrap();
            assert_ne!(read, 0, "the client closed the connection");
        }
    }

    /// Sends `packets` to the client, in order.
    pub(crate) async fn write(&mut self, packets: impl IntoIterator<Item = C::Packet>) {
        let mut buffer = BytesMut::new();
        for packet in packets {
            C::write(&packet, &mut buffer);
        }
        self.stream.write_all(&buffer).await.unwrap();
    }
}
