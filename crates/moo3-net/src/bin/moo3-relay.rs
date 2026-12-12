//! A relay for internet games (plan 4.9). Run it on a machine with a
//! public address and open the port in its firewall:
//!
//! ```text
//! moo3-relay [ADDRESS]    (default 0.0.0.0:25712)
//! ```

fn main() {
    let addr = std::env::args()
        .nth(1)
        .unwrap_or_else(|| format!("0.0.0.0:{}", moo3_net::relay::RELAY_PORT));
    let relay = match moo3_net::relay::Relay::bind(&addr) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("moo3-relay: cannot listen on {addr}: {e}");
            std::process::exit(1);
        }
    };
    match relay.local_addr() {
        Ok(a) => println!("moo3-relay listening on {a}"),
        Err(_) => println!("moo3-relay listening on {addr}"),
    }
    if let Err(e) = relay.run() {
        eprintln!("moo3-relay: {e}");
        std::process::exit(1);
    }
}
