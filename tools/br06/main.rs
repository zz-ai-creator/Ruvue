use ruvue::{ruvis::ui::{Canvas2D,SurfaceBitmap,Scene,Visual,Ink,taffy::prelude::*},surface::SurfaceSource};
use std::{hint::black_box,sync::Arc,time::Instant};
fn main(){
    let t=Instant::now();
    let mut c=Canvas2D::new(256,256).unwrap();
    let start=t.elapsed().as_nanos();
    let t=Instant::now();
    for i in 0..2000 {
        let x=black_box((i%240) as f32);
        c.fill_rect([x,x,16.,16.]);
    }
    let draw=t.elapsed().as_nanos();
    let data=c.get_image_data([0,0],[256,256]).unwrap();
    assert_eq!(data[3],255);
    assert_eq!(data[255*4+3],0);
    let sum=data.iter().fold(0u64,|a,b|a.wrapping_mul(31).wrapping_add(*b as u64));
    let (s,w)=SurfaceSource::bitmap();
    let mut r=s.subscribe(||{}).unwrap();
    let mut moves=0;
    let t=Instant::now();
    for _ in 0..128 {
        let buf=black_box(vec![91;256*256*4]);
        let ptr=buf.as_ptr();
        w.submit(256,256,buf).unwrap();
        let a=r.latest(|_,_,v|Ok(Arc::new(v))).unwrap().unwrap();
        assert_eq!(ptr,a.as_ptr());
        moves+=1;
    }
    let transfer=t.elapsed().as_nanos();
    let t=Instant::now();
    let frame=SurfaceBitmap::rgba8(256,256,data).unwrap();
    assert_eq!(frame.size(),[256,256]);
    let mut scene=Scene::new(256,256,1.).unwrap();
    for i in 0..128 {
        scene.append(scene.root(),Style{size:Size{width:length(256.),height:length(2.)},flex_shrink:0.,..Default::default()},Visual::Panel(Ink::Rgb(i*777),0.)).unwrap();
    }
    assert!(!scene.render().unwrap().skia_fallback);
    let scene_ns=t.elapsed().as_nanos();
    let pixels=scene.pixels();
    assert_eq!(pixels.len(),65536);
    assert!(pixels.iter().any(|x|*x!=pixels[0]));
    let hash=pixels.iter().fold(0u64,|a,b|a.wrapping_mul(31).wrapping_add(*b as u64));
    println!("{start} {draw} {transfer} {moves} {sum} {scene_ns} {hash} {}",black_box(17));
}
