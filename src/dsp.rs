use rustfft::{Fft, FftPlanner, num_complex::Complex32 as C};
use std::{
    f32::consts::{PI, TAU},
    sync::Arc,
};
fn db(x: f32) -> f32 {
    10. * x.max(1e-9).log10()
}

pub struct Engine {
    n: usize,
    pos: usize,
    hop: usize,
    rate: f32,
    history: [Vec<f32>; 2],
    kernel: Vec<f32>,
    delta: Vec<f32>,
    window: Vec<f32>,
    fft: Arc<dyn Fft<f32>>,
    ifft: Arc<dyn Fft<f32>>,
    buf: Vec<C>,
    scratch: Vec<C>,
    power: Vec<f32>,
    avg: Vec<f32>,
    minima: Vec<[f32; 10]>,
    group: usize,
    frames: usize,
    noise: Vec<f32>,
    mask: Vec<f32>,
    smoothed: Vec<f32>,
    meters: [f32; 3],
    wet: f32,
    seen: usize,
}
impl Engine {
    pub fn new(rate: f32) -> Self {
        let n = ((rate / 96.).round() as usize)
            .next_power_of_two()
            .clamp(256, 2048);
        let hop = n / 4;
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(n);
        let ifft = planner.plan_fft_inverse(n);
        let scratch = vec![
            C::default();
            fft.get_inplace_scratch_len()
                .max(ifft.get_inplace_scratch_len())
        ];
        let band = vec![0.; n / 2 + 1];
        let mut kernel = vec![0.; hop];
        kernel[0] = 1.;
        Self {
            n,
            pos: 0,
            hop,
            rate,
            history: std::array::from_fn(|_| vec![0.; 2 * n]),
            kernel,
            delta: vec![0.; hop],
            window: (0..n)
                .map(|i| 0.5 - 0.5 * (TAU * i as f32 / n as f32).cos())
                .collect(),
            fft,
            ifft,
            buf: vec![C::default(); n],
            scratch,
            power: band.clone(),
            avg: band.clone(),
            minima: vec![[f32::MAX; 10]; band.len()],
            group: 0,
            frames: 0,
            noise: band.clone(),
            mask: band.clone(),
            smoothed: band,
            meters: [0.; 3],
            wet: 1.,
            seen: 0,
        }
    }
    pub fn reset(&mut self) {
        self.pos = 0;
        self.group = 0;
        self.frames = 0;
        self.seen = 0;
        for row in &mut self.history {
            row.fill(0.);
        }
        self.kernel.fill(0.);
        self.kernel[0] = 1.;
        self.delta.fill(0.);
        self.minima.fill([f32::MAX; 10]);
        self.avg.fill(0.);
        self.noise.fill(0.);
        self.smoothed.fill(0.);
        self.meters = [0.; 3];
        self.wet = 1.;
    }
    pub fn process(&mut self, b: &mut [&mut [f32]], [amount, sensitivity]: [f32; 2]) -> [f32; 3] {
        let n = self.n;
        let meter = 1. - (-25. / self.rate).exp();
        let step = 250. / self.rate;
        for i in 0..b[0].len() {
            let mut levels = [0f32; 3];
            self.wet = if amount == 0. {
                (self.wet - step).max(0.)
            } else {
                (self.wet + step).min(1.)
            };
            for (c, ch) in b.iter_mut().enumerate() {
                let x = ch[i];
                let h = &mut self.history[c];
                // Mirrored ring with the newest sample first. No queued output block.
                h[self.pos] = x;
                h[self.pos + n] = x;
                let mut sums = [0.; 8];
                for (xs, ks) in h[self.pos..self.pos + self.hop]
                    .chunks_exact(8)
                    .zip(self.kernel.chunks_exact(8))
                {
                    for j in 0..8 {
                        sums[j] += xs[j] * ks[j];
                    }
                }
                let y = sums.iter().sum::<f32>();
                let out = x + self.wet * (y - x);
                ch[i] = out;
                for (m, v) in levels.iter_mut().zip([x, out, x - out]) {
                    *m = m.max(v * v);
                }
            }
            for (m, v) in self.meters.iter_mut().zip(levels) {
                *m += (v - *m) * meter;
            }
            for (v, d) in self.kernel.iter_mut().zip(&self.delta) {
                *v += d;
            }
            self.seen = (self.seen + 1).min(n);
            if self.pos % self.hop == 1 && self.seen == n {
                self.update(b.len(), amount, sensitivity);
            }
            self.pos = (self.pos + n - 1) % n;
        }
        self.meters.map(db)
    }
    fn update(&mut self, ch: usize, amount: f32, sensitivity: f32) {
        let n = self.n;
        let h = n / 2;
        let nf = n as f32;
        self.power.fill(0.);
        for c in 0..ch {
            let samples = &self.history[c][self.pos..self.pos + n];
            for i in 0..n {
                self.buf[i] = C::new(samples[i] * self.window[i], 0.);
            }
            self.fft
                .process_with_scratch(&mut self.buf, &mut self.scratch);
            for (p, x) in self.power.iter_mut().zip(&self.buf) {
                *p = p.max(x.norm_sqr() * (5.333333 / (nf * nf)));
            }
        }
        let total = self.power.iter().sum::<f32>();
        if total < 1e-12 {
            // No remaining signal in the FIR history. Reopen for the next onset.
            self.kernel.fill(0.);
            self.kernel[0] = 1.;
            self.smoothed.fill(0.);
            for meter in &mut self.meters {
                if *meter < 1e-18 {
                    *meter = 0.;
                }
            }
            self.delta.fill(0.);
            return;
        }
        // Estimate stationary background from rolling minima of smoothed spectra.
        // Limit learning from sustained loud notes and skip exact digital silence.
        let cap = 0.000006;
        let first = self.frames == 0;
        let period = (0.16 * self.rate / self.hop as f32).round() as usize;
        if !first && self.frames % period == 0 {
            self.group = (self.group + 1) % 10;
            for m in &mut self.minima {
                m[self.group] = f32::MAX;
            }
        }
        self.frames += 1;
        let bias = 10f32.powf((sensitivity - 50.) / 65.);
        for k in 0..=h {
            let p = self.power[k];
            let avg = &mut self.avg[k];
            *avg += if first { p } else { 0.14 * (p - *avg) };
            let m = &mut self.minima[k];
            m[self.group] = m[self.group].min(*avg);
            let estimate = m.iter().copied().fold(f32::MAX, f32::min) * 2.3;
            let noise = &mut self.noise[k];
            let wanted = estimate.min(cap);
            if first {
                *noise = wanted;
            } else {
                let speed = if wanted < *noise { 0.12 } else { 0.018 };
                *noise += speed * (wanted - *noise);
            }
            let ratio = (*avg).max(p * 0.32) / ((*noise + 1e-14) * bias);
            self.mask[k] = 1. / (1. + (ratio / 3.).powi(3));
        }
        // Smooth the attenuation across frequency and release it rapidly for speech.
        for k in 0..=h {
            let mut weight = 0.;
            let mut sum = 0.;
            for j in k.saturating_sub(2)..=(k + 2).min(h) {
                let w = (3 - k.abs_diff(j)) as f32;
                weight += w;
                sum += w * self.mask[j];
            }
            let target = -amount * 0.115129255 * (sum / weight).min(self.mask[k] + 0.12);
            let prev = &mut self.smoothed[k];
            *prev += (target - *prev) * if target > *prev { 0.85 } else { 0.09 };
            self.buf[k] = C::new(*prev, 0.);
            if k > 0 && k < h {
                self.buf[n - k] = self.buf[k];
            }
        }
        // Real cepstrum -> causal minimum-phase filter. Interpolate coefficients
        // over the next hop instead of delaying the input for overlap-add.
        self.ifft
            .process_with_scratch(&mut self.buf, &mut self.scratch);
        for (i, v) in self.buf.iter_mut().enumerate() {
            *v = C::new(
                v.re / nf
                    * if i == 0 || i == h {
                        1.
                    } else if i < h {
                        2.
                    } else {
                        0.
                    },
                0.,
            );
        }
        self.fft
            .process_with_scratch(&mut self.buf, &mut self.scratch);
        for v in &mut self.buf {
            *v = C::from_polar(v.re.min(0.).exp(), v.im);
        }
        self.ifft
            .process_with_scratch(&mut self.buf, &mut self.scratch);
        for i in 0..self.hop {
            let taper = 0.5 + 0.5 * (PI * i as f32 / self.hop as f32).cos();
            self.delta[i] = (self.buf[i].re / nf * taper - self.kernel[i]) / self.hop as f32;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const PARAMS: [f32; 2] = [15., 50.];
    fn noise(n: usize) -> Vec<f32> {
        let mut s = 42u32;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s as i32 as f32 / 2147483648.) * 0.016
            })
            .collect()
    }
    fn rms(x: &[f32]) -> f32 {
        db(x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32)
    }
    #[test]
    fn latency() {
        for rate in [44100, 48000, 96000, 192000] {
            let mut e = Engine::new(rate as f32);
            let mut a = noise(rate);
            e.process(&mut [&mut a], PARAMS);
            let mut onset = vec![0.; 512];
            onset[0] = 1.;
            e.process(&mut [&mut onset], PARAMS);
            assert!(onset[0] > 0.01 && onset[1..].iter().all(|s| s.abs() < onset[0]));
            let mut gap = vec![0.; rate / 10];
            e.process(&mut [&mut gap], PARAMS);
            let mut x = vec![0.; 512];
            x[0] = 1.;
            e.process(&mut [&mut x], PARAMS);
            let peak = x
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .unwrap()
                .0;
            eprintln!("rate {rate}, first sample {}, peak {peak}", x[0]);
            assert_eq!(peak, 0);
            assert_eq!(x[0], 1.);
            e.reset();
            let mut y = [0.5];
            e.process(&mut [&mut y], PARAMS);
            assert_eq!(y, [0.5]);
        }
    }
    #[test]
    fn background() {
        let mut e = Engine::new(48000.);
        let mut a = noise(144000);
        let before = rms(&a[96000..]);
        e.process(&mut [&mut a], PARAMS);
        let after = rms(&a[96000..]);
        eprintln!("background {before} -> {after}");
        assert!(after < before - 7.);
    }
    fn bands(x: &[f32]) -> (f32, f32) {
        let mut sum = 0.;
        for (k, _) in [(180., 0.10), (360., 0.05), (900., 0.025)] {
            let mut z = C::default();
            for (i, &s) in x.iter().enumerate() {
                z += C::from_polar(s, TAU * k * i as f32 / 48000.);
            }
            sum += 2. * z.norm_sqr() / (x.len() as f32).powi(2);
        }
        (
            db(sum),
            db(x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32 - sum),
        )
    }
    #[test]
    fn mixed_signal() {
        let mut e = Engine::new(48000.);
        let mut a = noise(144000);
        for (i, s) in a[96000..].iter_mut().enumerate() {
            for (k, v) in [(180., 0.10), (360., 0.05), (900., 0.025)] {
                *s += v * (TAU * k * i as f32 / 48000.).sin();
            }
        }
        let before = bands(&a[120000..]);
        e.process(&mut [&mut a], PARAMS);
        let after = bands(&a[120000..]);
        eprintln!("harmonics and residual {before:?} -> {after:?}");
        assert!((before.0 - after.0).abs() < 2.);
        assert!(after.1 < before.1 - 3.);
    }
    #[test]
    fn blocks_and_bypass() {
        let data = noise(48000);
        let mut e = Engine::new(48000.);
        let mut a = data.clone();
        e.process(&mut [&mut a], [0., 50.]);
        assert_eq!(a, data);
        e.reset();
        e.process(&mut [&mut a], PARAMS);
        for size in [1, 32, 64, 127, 512, 2048] {
            let mut l = data.clone();
            let mut r = l.clone();
            e.reset();
            let start = std::time::Instant::now();
            for (x, y) in l.chunks_mut(size).zip(r.chunks_mut(size)) {
                e.process(&mut [x, y], PARAMS);
            }
            eprintln!("stereo 1s at {size} samples {:?}", start.elapsed());
            assert_eq!(l, a);
            assert_eq!(l, r);
        }
    }
}
