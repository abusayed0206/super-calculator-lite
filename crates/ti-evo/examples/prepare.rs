//! Makes the image of a new calculator from TI's OS bundle: prepare <bundle.84b2> <guest.bin>
//!
//! It does once what the factory does: choose the calculator in the engineering menu, so that
//! it no longer starts with a self-test.

use evo_core::{provision, Machine};
use evo_image::{Bundle, Layout};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let [_, bundle, guest] = args.as_slice() else {
        return Err("usage: prepare <bundle.84b2> <guest.bin>".into());
    };
    let bundle = Bundle::from_bytes(&std::fs::read(bundle)?)?;
    let mut machine = Machine::from_bundle(&bundle, &Layout::EVO_7_1)?;
    provision(&mut machine)?;
    let nv = machine.nv_state();
    let used = nv
        .flash()
        .iter()
        .rposition(|b| *b != 0xff)
        .map_or(0, |i| i + 1);
    std::fs::write(guest, [&nv.flash()[..used], nv.secregs()].concat())?;
    Ok(())
}
