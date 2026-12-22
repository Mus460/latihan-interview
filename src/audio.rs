use crate::{ai, App, Sumber};
use anyhow::{anyhow, bail, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, SampleFormat};
use serde_json::json;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadContext,
    WhisperVadContextParams, WhisperVadParams,
};

const HZ: usize = 16_000;
const JEDA: usize = HZ * 9 / 10; // hening 0,9 dtk = kalimat selesai
const JENDELA: usize = HZ * 3;
const MAKS: usize = HZ * 20;
const TEPI: usize = HZ / 5;

/// Campur semua kanal lalu turunkan ke 16 kHz dengan merata-ratakan sampel.
struct Turun {
    kanal: usize,
    langkah: f64,
    posisi: f64,
    jumlah: f32,
    n: f32,
}

impl Turun {
    fn baru(kanal: usize, hz: u32) -> Self {
        Self { kanal, langkah: HZ as f64 / hz as f64, posisi: 0.0, jumlah: 0.0, n: 0.0 }
    }
    fn proses(&mut self, masuk: &[f32], keluar: &mut Vec<f32>) {
        for f in masuk.chunks_exact(self.kanal) {
            self.jumlah += f.iter().sum::<f32>() / self.kanal as f32;
            self.n += 1.0;
            self.posisi += self.langkah;
            if self.posisi >= 1.0 {
                let v = self.jumlah / self.n;
                while self.posisi >= 1.0 {
                    keluar.push(v);
                    self.posisi -= 1.0;
                }
                (self.jumlah, self.n) = (0.0, 0.0);
            }
        }
    }
}

/// Mengumpulkan suara dan memotongnya per ucapan.
#[derive(Default)]
struct Pemotong {
    buf: Vec<f32>,
    ucapan: Option<(usize, usize)>, // awal dan akhir ucapan di buf
}

impl Pemotong {
    /// `deteksi` mengembalikan awal dan akhir ucapan di potongan yang diberikan.
    fn langkah(
        &mut self,
        tutup: bool,
        mut deteksi: impl FnMut(&[f32]) -> Result<Option<(usize, usize)>>,
    ) -> Result<Option<Vec<f32>>> {
        let dasar = self.buf.len().saturating_sub(JENDELA);
        if let Some((a, b)) = deteksi(&self.buf[dasar..])? {
            let awal = self.ucapan.map_or(dasar + a, |u| u.0);
            self.ucapan = Some((awal, dasar + b));
        }
        let n = self.buf.len();
        let Some((a, b)) = self.ucapan else {
            self.buf.drain(..dasar);
            return Ok(None);
        };
        if !(tutup || n >= b + JEDA || n >= MAKS) {
            return Ok(None);
        }
        let akhir = (b + TEPI).min(n);
        let potongan = self.buf[a.saturating_sub(TEPI)..akhir].to_vec();
        self.buf.drain(..akhir);
        self.ucapan = None;
        Ok(Some(potongan))
    }
}

pub fn rekam(app: &Arc<App>, s: Sumber, henti: &AtomicBool) -> Result<()> {
    let host = cpal::default_host();
    // Di Windows, membuka perangkat output sebagai input = merekam apa yang diputar (loopback).
    let (dev, cfg) = match s {
        Sumber::Speaker => {
            let d = host.default_output_device().context("speaker/headphone tidak ditemukan")?;
            let c = d.default_output_config()?;
            (d, c)
        }
        Sumber::Mic => {
            let d = host.default_input_device().context("mikrofon tidak ditemukan")?;
            let c = d.default_input_config()?;
            (d, c)
        }
    };
    if cfg.sample_format() != SampleFormat::F32 {
        bail!("format suara {} belum didukung", cfg.sample_format());
    }
    let mentah = Arc::new(Mutex::new(Vec::<f32>::new()));
    let rusak = Arc::new(Mutex::new(None::<String>));
    let (m, r) = (mentah.clone(), rusak.clone());
    let stream = dev.build_input_stream::<f32, _, _>(
        cfg.clone().into(),
        move |d, _| m.lock().unwrap().extend_from_slice(d),
        move |e| match e.kind() {
            ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {}
            _ => *r.lock().unwrap() = Some(e.to_string()),
        },
        Some(Duration::from_secs(5)),
    )?;
    stream.play()?;
    let nama = dev.description().map(|d| d.name().to_string()).unwrap_or_default();
    app.kirim(json!({"t": "perangkat", "sumber": s.nama(), "nama": nama}));

    let mut vp = WhisperVadContextParams::new();
    vp.set_n_threads(1);
    let vad_path = app.dir.join("models/ggml-silero-v5.1.2.bin");
    let mut vad = WhisperVadContext::new(vad_path.to_str().context("jalur model")?, vp)
        .map_err(|e| anyhow!("model deteksi suara gagal dimuat: {e}"))?;
    let mut turun = Turun::baru(cfg.channels() as usize, cfg.sample_rate());
    let mut p = Pemotong::default();
    let mut stream = Some(stream);
    let mut waktu = Instant::now();
    loop {
        for _ in 0..8 {
            if henti.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let tutup = henti.load(Ordering::SeqCst);
        if tutup {
            stream = None; // lepas perangkat dulu, baru proses sisa suara
        }
        let baru = std::mem::take(&mut *mentah.lock().unwrap());
        let lama = waktu.elapsed();
        waktu = Instant::now();
        let awal = p.buf.len();
        if baru.is_empty() || app.bisu.load(Ordering::SeqCst) {
            // Loopback tidak mengirim apa pun saat hening; isi supaya jeda tetap terhitung.
            p.buf.resize(awal + (lama.as_secs_f32() * HZ as f32) as usize, 0.0);
        } else {
            turun.proses(&baru, &mut p.buf);
        }
        let puncak = p.buf[awal..].iter().fold(0f32, |m, v| m.max(v.abs()));
        app.kirim(json!({"t": "level", "sumber": s.nama(), "v": if tutup { 0.0 } else { puncak }}));
        let hasil = p.langkah(tutup, |x| {
            let seg = vad
                .segments_from_samples(WhisperVadParams::new(), x)
                .map_err(|e| anyhow!("deteksi suara gagal: {e}"))?;
            let cs = |t: f32| ((t * HZ as f32 / 100.0) as usize).min(x.len());
            let v: Vec<_> = seg.collect();
            Ok(v.first().zip(v.last()).map(|(a, b)| (cs(a.start), cs(b.end))))
        })?;
        if let Some(h) = hasil {
            app.antrean.send((s, h))?;
        }
        if tutup {
            drop(stream);
            return Ok(());
        }
        if let Some(e) = rusak.lock().unwrap().take() {
            bail!("{e}. Nyalakan lagi tombolnya setelah perangkat tersambung.");
        }
    }
}

pub fn muat_model(dir: &Path) -> Result<WhisperContext> {
    whisper_rs::install_logging_hooks();
    let p = dir.join("models/ggml-small-q5_1.bin");
    WhisperContext::new_with_params(&p, WhisperContextParameters::default())
        .map_err(|e| anyhow!("model {} gagal dimuat: {e}", p.display()))
}

fn ke_teks(model: &WhisperContext, suara: &[f32], bahasa: &str) -> Result<String> {
    let mut st = model.create_state()?;
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some(bahasa));
    p.set_n_threads(4);
    // Encoder bawaan selalu memproses 30 dtk; batasi sesuai panjang ucapan (50 bingkai/dtk + cadangan).
    p.set_audio_ctx((suara.len() / 320 + 128).clamp(512, 1500) as i32);
    p.set_no_context(true);
    p.set_suppress_nst(true);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_timestamps(false);
    let mut x = suara.to_vec();
    x.resize(x.len().max(HZ * 11 / 10), 0.0); // Whisper menolak suara di bawah 1 detik
    st.full(p, &x)?;
    let teks: String = st
        .as_iter()
        .filter(|s| s.no_speech_probability() < 0.7)
        .filter_map(|s| s.to_str_lossy().ok().map(|t| t.into_owned()))
        .collect();
    Ok(teks.trim().to_string())
}

pub fn transkripsi(app: &Arc<App>, model: WhisperContext, rx: mpsc::Receiver<(Sumber, Vec<f32>)>) {
    for (s, suara) in rx {
        let bahasa = app.data.lock().unwrap().bahasa.clone();
        app.kirim(json!({"t": "proses", "nyala": true}));
        let mulai = Instant::now();
        match ke_teks(&model, &suara, &bahasa) {
            Ok(t) if t.chars().any(char::is_alphanumeric) => {
                println!("[{}] {:.1} dtk suara, {:.1} dtk proses", s.nama(), suara.len() as f32 / HZ as f32, mulai.elapsed().as_secs_f32());
                app.tambah(s.nama(), t);
                if s == Sumber::Speaker {
                    ai::jalankan(app, ai::Tugas::Otomatis);
                }
            }
            Ok(_) => {}
            Err(e) => app.galat(format!("Transkripsi gagal: {e:#}")),
        }
        app.kirim(json!({"t": "proses", "nyala": false}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turun_ke_16k_dari_berbagai_laju() {
        for (kanal, hz) in [(2, 48_000), (2, 44_100), (1, 16_000), (1, 8_000)] {
            let mut t = Turun::baru(kanal, hz);
            let mut k = vec![];
            // dikirim terpotong-potong, seperti dari kartu suara
            for c in vec![0.5; hz as usize * kanal].chunks(480 * kanal) {
                t.proses(c, &mut k);
            }
            assert!((k.len() as i32 - 16_000).abs() <= 1, "{hz}: {}", k.len());
            assert!(k.iter().all(|v| (v - 0.5).abs() < 1e-4));
        }
    }

    fn ada_suara(x: &[f32]) -> Result<Option<(usize, usize)>> {
        let a = x.iter().position(|v| *v > 0.0);
        Ok(a.map(|a| (a, x.iter().rposition(|v| *v > 0.0).unwrap() + 1)))
    }

    #[test]
    fn potong_setelah_jeda_dan_saat_dimatikan() {
        let mut p = Pemotong::default();
        let mut hasil = vec![];
        let mut isi = |p: &mut Pemotong, v: f32, dtk: usize| {
            for _ in 0..dtk * 2 {
                p.buf.resize(p.buf.len() + HZ / 2, v);
                hasil.extend(p.langkah(false, ada_suara).unwrap());
            }
        };
        isi(&mut p, 0.0, 10);
        assert!(p.buf.len() <= JENDELA, "hening tidak boleh menumpuk");
        isi(&mut p, 1.0, 5); // lebih panjang dari jendela deteksi
        isi(&mut p, 0.0, 2);
        isi(&mut p, 1.0, 1);
        assert_eq!(hasil.len(), 1);
        assert_eq!(hasil[0].iter().filter(|v| **v > 0.0).count(), 5 * HZ);
        let sisa = p.langkah(true, ada_suara).unwrap().expect("sisa ucapan ikut diproses");
        assert_eq!(sisa.iter().filter(|v| **v > 0.0).count(), HZ);
        assert!(p.langkah(true, ada_suara).unwrap().is_none());
    }

    #[test]
    fn bicara_tanpa_henti_tetap_dipotong() {
        let mut p = Pemotong::default();
        let mut total = 0;
        for _ in 0..90 {
            p.buf.resize(p.buf.len() + HZ / 2, 1.0);
            total += p.langkah(false, ada_suara).unwrap().map_or(0, |x| x.len());
        }
        assert_eq!(total, 40 * HZ);
    }
}
