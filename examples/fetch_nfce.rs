//! Fetch and parse a Paraná NFC-e receipt from a URL.
//!
//! Run with `cargo run --example fetch_nfce -- <URL>`.

use std::{env, error::Error, io};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let url = args.next().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: cargo run --example fetch_nfce -- <URL>",
        )
    })?;
    if args.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "provide exactly one URL",
        )
        .into());
    }

    let response = reqwest::blocking::get(url)?.error_for_status()?;
    let html = response.text()?;
    let nfce = parana_nfce::parse_nfce_html(&html)?;

    println!("{nfce:#?}");
    Ok(())
}
