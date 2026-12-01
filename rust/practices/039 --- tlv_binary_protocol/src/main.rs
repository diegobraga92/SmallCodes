//! Demo: build a frame, decode it, and print the bytes -- so the wire format is visible
//! instead of implied by the tests.

use tlv_binary_protocol::{Reader, Reading, TlvError, Writer, tag};

fn main() -> Result<(), TlvError> {
    let reading = Reading {
        device_id: 7,
        timestamp: 1_700_000_000_000,
        label: "sensor-a".to_owned(),
        calibrated: true,
    };
    let frame = reading.encode()?;

    println!("encoded {} bytes:", frame.len());
    print!("  ");
    for (index, byte) in frame.iter().enumerate() {
        if index > 0 && index % 16 == 0 {
            print!("\n  ");
        }
        print!("{byte:02x} ");
    }
    println!("\n  as text: {:?}", String::from_utf8_lossy(&frame[..4]));

    let reader = Reader::new(&frame)?;
    println!(
        "version {} with {} field(s): {}",
        reader.version(),
        reader.field_count(),
        reader.describe()
    );
    println!("decoded: {:?}", Reading::decode(&frame)?);

    // The protocol stays forward compatible: a field this build has no name for is kept.
    let mut writer = Writer::new();
    writer.put_u32(tag::DEVICE_ID, 7)?;
    writer.put_str(200, "unknown to this build")?;
    writer.put_u64(tag::TIMESTAMP, 42)?;
    let frame = writer.finish()?;
    let reader = Reader::new(&frame)?;
    println!(
        "\na newer writer's frame: {} field(s), device_id={}, unknown tag 200 = {:?}",
        reader.field_count(),
        reader.expect_u32(tag::DEVICE_ID)?,
        String::from_utf8_lossy(reader.find(200).unwrap_or_default())
    );

    // And every truncation of a valid frame is refused.
    let full = reading.encode()?;
    let accepted = (0..full.len())
        .filter(|n| Reader::new(&full[..*n]).is_ok())
        .count();
    println!("truncated prefixes accepted: {accepted} of {}", full.len());

    Ok(())
}
