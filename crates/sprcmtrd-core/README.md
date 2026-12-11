# sprcmtrd-core

The library of [sprcmtrd](https://crates.io/crates/sprcmtrd), a terminal viewer
for COMTRADE (IEEE C37.111 / IEC 60255-24) recordings: reading and writing
recordings, signal analysis and text formatting, without any user interface.

Made for sprcmtrd: its API may change in any release.

```rust,no_run
use sprcmtrd_core::Comtrade;
use sprcmtrd_core::comtrade::Side;

fn main() -> Result<(), sprcmtrd_core::Error> {
    let recording = Comtrade::open("fault.cfg")?;
    for channel in recording.analog_channels() {
        println!("{}: {:?}", channel.info.id, channel.value_on(0, Side::Primary));
    }
    Ok(())
}
```
