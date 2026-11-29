//! Synthetic numerical comparison probe for the existing raw model format.
#![allow(clippy::print_stdout)]
#[path = "../src/decoder.rs"]
mod decoder;

fn main() -> anyhow::Result<()> {
    use anyhow::Context;
    let mut args = std::env::args().skip(1);
    let layout = std::fs::read_to_string(args.next().context("layout path required")?)?;
    let blob = std::fs::read(args.next().context("model blob path required")?)?;
    let model = decoder::Decoder::load(&layout, blob)?;
    let mut state = model.state();
    for token in args {
        let logits = model.step(token.parse()?, &mut state)?;
        print!("{}", decoder::greedy(&logits)?);
        for value in logits {
            print!(" {value:.17e}");
        }
        println!();
    }
    Ok(())
}
