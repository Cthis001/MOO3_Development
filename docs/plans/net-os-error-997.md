# A network game on Windows stops with "os error 997" (row 4.13)

`moo3-headless --seed 7 --turns 300 --players 4` ended now and then on Windows,
in CI and on a PC, with "connection: Overlapped I/O operation is in progress.
(os error 997)".

## The cause

Every wait for a message was a read or a peek with a read timeout on the socket
(`set_read_timeout`, `SO_RCVTIMEO`). When something arrives just as that wait
runs out, Windows fails the call with 997 (`ERROR_IO_PENDING`) instead of
saying that nothing came or handing it over. `Connection::ready` took it for a
broken connection.

Measured with a byte aimed at the end of a 1 ms wait, 24 pairs of sockets at
once: about 1 in 20,000 waits, for a peek and a read alike. After a peek the
byte is still there. **After a read it is gone**, so taking 997 for "nothing
yet" would lose part of a message.

A real game waits the same way (`client_recv`, `client_listen_news`,
`listen_seat`, the battles), so it dropped too: the host takes any connection
error for a player who left and gives the empire to the AI, and a player takes
it for a lost host. The relay room's `poll` and the LAN beacon and search
waited the same way.

Error 997 can also show as "unexpected message TurnOk" (seen once in the old
build): a client that meets it in the turn's last wait takes the host for gone
and lets the turn stand, then finds the answer it never read in the next turn.

## Steps

1. A test with messages that come as short waits end.
2. `wait::readable`: ask the system whether a socket has something to read
   (`poll`, on Windows `WSAPoll`, through `rustix`, which is safe to call and
   already built for Linux), with no timeout on the socket.
3. `wait::Timed`: a reader that waits so before each read, for the timed reads
   (the handshake, a player's silence, the relay's greeting).
4. Use them in `conn.rs`, `relay.rs` and `discovery.rs`; Clippy refuses
   `set_read_timeout` and `set_write_timeout` from now on.
5. Measure the aimed byte and the four-machine game again, before and after.
6. Row 4.13, `handoff.md`; PR; merge once Windows and Linux pass.

## Outcome

Old and new waits at the same time on one PC, 200 pairs of sockets each, a byte
at uneven times against waits of 1 ms, for 50 seconds:

| | Waits | Error 997 | Bytes lost |
|---|---|---|---|
| Socket timeout, peek | 1,350,483 | 23 | 0 |
| Socket timeout, read | 1,350,127 | 31 | 31 |
| `readable`, then peek | 1,351,772 | 0 | 0 |
| `Timed` read | 1,351,400 | 0 | 0 |

The four-machine game of 300 turns: the old build failed 3 of the 8 that
finished in a first loop, and 1 of 24 in a second beside the new build, which
finished 24 of 24 with the same state.
