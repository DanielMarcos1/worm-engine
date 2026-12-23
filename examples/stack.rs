use worm_engine::{Vector3d as V, World};
fn main() {
    for fair in [false, true] {
        for n in [3, 4, 8, 16] {
            let mut w = World::new(1. / 60., V::new(0., -9.81, 0.)).unwrap();
            w.set_contact_tolerance(0.0001).unwrap();
            w.set_impact_budget(4096).unwrap();
            w.set_fair_zero_time_order(fair);
            w.insert_plane(V::zero(), V::new(0., 1., 0.), 0.).unwrap();
            for i in 0..n {
                w.insert_dynamic(V::new(0., i as f32 + 0.5, 0.), 0.5, 1., 0.)
                    .unwrap();
            }
            let mut sats = 0;
            let mut peak = 0;
            let mut max_pen = 0f32;
            for _ in 0..100 {
                let s = w.step().unwrap();
                sats += s.saturated as usize;
                peak = peak.max(s.impacts);
                let ys = w.bodies().map(|(_, b)| b.center.y).collect::<Vec<_>>();
                max_pen = max_pen.max(0.5 - ys[0]);
                for p in ys.windows(2) {
                    max_pen = max_pen.max(1. - (p[1] - p[0]));
                }
            }
            println!("fair={fair} n={n} sat={sats} peak={peak} pen={max_pen}");
        }
    }
}
