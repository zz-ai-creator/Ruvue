use ruvue::ruvis::ui::D3d11Producer;
use ruvue::surface::{
    SurfaceSource,
    texture::{Outcome, Producer},
};

#[ruvue::export]
pub fn preview() -> SurfaceSource {
    let (source, producer) = SurfaceSource::texture();
    std::thread::spawn(move || {
        if let Err(error) = present(producer) {
            eprintln!("Texture: {error}");
        }
    });
    source.with_intrinsic_size(64, 32)
}

// The sample uploads a test pattern. A GPU renderer can export its own handle.
fn present(producer: Producer) -> Result<(), String> {
    let size = [64, 32];
    let mut pixels = [16, 128, 192, 255].repeat(64 * 16);
    pixels.extend([224, 48, 80, 128].repeat(64 * 16));
    let mut slot = None;
    let mut sequence = 0;
    for () in producer.changes() {
        let Some((generation, offer)) = producer.offer() else {
            slot = None;
            continue;
        };
        if !producer.visible() {
            continue;
        }
        if !matches!(&slot,Some((g,_,_)) if *g==generation) {
            let gpu = D3d11Producer::new(offer.device, size)?;
            let reply = producer.register(generation, offer.device, size, gpu.shared_handle()?);
            let writer = match reply.and_then(|rx| rx.recv().map_err(|e| e.to_string())?) {
                Ok(w) => w,
                Err(_) if producer.offer() != Some((generation, offer)) => continue,
                Err(e) => return Err(e),
            };
            slot = Some((generation, gpu, writer));
        }
        let Some((_, gpu, writer)) = &mut slot else {
            continue;
        };
        gpu.write(&pixels)?;
        sequence += 1;
        let receipt = match writer.submit(sequence) {
            Ok(receipt) => receipt,
            Err(e) => {
                gpu.reclaim()?;
                if producer.offer() != Some((generation, offer)) {
                    continue;
                }
                return Err(format!("Submit: {e:?}"));
            }
        };
        let outcome = receipt.completion.recv().map_err(|e| e.to_string())?;
        eprintln!(
            "Texture generation {generation} device {} {outcome:?}",
            offer.device
        );
        if outcome == Outcome::Retired && producer.offer() == Some((generation, offer)) {
            return Err("Slot retired".into());
        }
    }
    Ok(())
}
