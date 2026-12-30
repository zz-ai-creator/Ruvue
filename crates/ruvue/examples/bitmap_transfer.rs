use ruvis::ui::SurfaceBitmap;
use ruvue_runtime::surface::SurfaceSource;
use std::time::Instant;
fn main() {
    let (src, w) = SurfaceSource::bitmap();
    let mut r = src.subscribe(|| {}).unwrap();
    let mut front = None;
    let mut n = 0;
    let mut copied = 0;
    let mut micros = 0;
    for i in 0..33 {
        let mut data = vec![128; 1920 * 1080 * 4];
        data[0] = i;
        let ptr = data.as_ptr();
        let start = Instant::now();
        w.submit(1920, 1080, data).unwrap();
        let out = r
            .latest(|w, h, data| {
                if i >= 3 && data.as_ptr() != ptr {
                    copied += 1;
                }
                SurfaceBitmap::rgba8(w, h, data).map_err(|e| format!("{e:?}"))
            })
            .unwrap()
            .unwrap();
        front = Some(out);
        if i >= 3 {
            micros += start.elapsed().as_micros();
            n += 1;
        }
        std::hint::black_box(&front);
    }
    assert_eq!(front.unwrap().size(), [1920, 1080]);
    assert_eq!(copied, 0, "producer allocation moved before conversion");
    println!("{n} {micros} {copied}");
}
