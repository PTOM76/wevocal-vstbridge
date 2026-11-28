//! VST を 1 つ読み込み、音を 1 秒通して、結果を 1 行で出す（動く VST を増やすための洗い出し）。
//! cargo run --release --example survey -- <.dll か .vst3>
use vstbridge::loader::{Loaded, Loader};
use vstbridge::vst3_process::Vst3Plugin;

const N: usize = 128;
const BLOCKS: usize = 48000 / N;

/** 440 Hz の正弦波（振幅 0.3、RMS 約 0.212） */
fn input(b: usize) -> Vec<f32> {
    (0..N).map(|i| ((b * N + i) as f32 * 2.0 * std::f32::consts::PI * 440.0 / 48000.0).sin() * 0.3).collect()
}

/** 1 秒通して、出力の RMS の平均。NaN か inf が出たら Err */
fn run(mut process: impl FnMut(&[Vec<f32>]) -> Result<Vec<Vec<f32>>, String>, ins: usize) -> Result<f64, String> {
    let mut e = 0.0;
    for b in 0..BLOCKS {
        let x = input(b);
        let chans: Vec<Vec<f32>> = (0..ins.max(1)).map(|_| x.clone()).collect();
        let o = process(&chans).map_err(|e| format!("process: {e}"))?;
        if o.iter().any(|c| c.iter().any(|s| !s.is_finite())) {
            return Err("process: NaN か inf".into());
        }
        let c = &o[0];
        e += (c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / c.len().max(1) as f64).sqrt();
    }
    Ok(e / BLOCKS as f64)
}

fn survey(dll: &[u8]) -> Result<(String, f64), String> {
    if vstbridge::vst3::is_vst3(dll) {
        let mut p = Vst3Plugin::open(dll, 48000.0).map_err(|e| format!("open: {}", e.0))?;
        let ins = p.inputs;
        let name = format!("VST3 {}", p.name);
        return Ok((name, run(|x| p.process(x, N).map_err(|e| e.0), ins)?));
    }
    match Loader::load(dll).map_err(|e| format!("load: {}", e.0))? {
        Loaded::X64(mut v) => {
            let name = format!("x64 {}", v.name().unwrap_or_default());
            let ins = v.num_inputs as usize;
            Ok((name, run(|x| v.process(x, N).map_err(|e| e.0), ins)?))
        }
        Loaded::X86(mut v) => {
            let name = format!("x86 {}", v.name().unwrap_or_default());
            let ins = v.num_inputs as usize;
            Ok((name, run(|x| v.process(x, N).map_err(|e| e.0), ins)?))
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("path");
    let dll = std::fs::read(&path).expect("read");
    let t = std::time::Instant::now();
    let file = std::path::Path::new(&path).file_name().unwrap().to_string_lossy().to_string();
    match survey(&dll) {
        Ok((name, r)) => println!("OK\t{file}\t{name}\trms {r:.4}（入力 0.2121）\t{} ms", t.elapsed().as_millis()),
        Err(e) => println!("NG\t{file}\t{e}\t{} ms", t.elapsed().as_millis()),
    }
}
