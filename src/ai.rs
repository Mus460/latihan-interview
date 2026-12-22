use crate::App;
use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

const MODEL: &str = "cx/gpt-5.6-luna";
const LEWATI: &str = "LEWATI";

pub struct Ai {
    http: reqwest::Client,
    url: String,
    kunci: String,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tugas {
    Otomatis,
    Bantu,
    Tanya,
    Nilai,
}

impl Ai {
    /// Alamat dan API key 9router dibaca dari konfigurasi OpenCode, tidak disalin ke mana pun.
    pub fn dari_opencode() -> Result<Self> {
        let rumah = std::env::var("USERPROFILE")?;
        let p = std::path::Path::new(&rumah).join(".config/opencode/opencode.json");
        let isi = std::fs::read_to_string(&p).with_context(|| format!("{} tidak terbaca", p.display()))?;
        let v: Value = serde_json::from_str(&isi).context("opencode.json bukan JSON yang sah")?;
        let s = &v["providers"]["9router"]["settings"];
        let (Some(url), Some(kunci)) = (s["baseURL"].as_str(), s["apiKey"].as_str()) else {
            bail!("provider 9router tidak ada di opencode.json");
        };
        Ok(Self {
            http: reqwest::Client::builder().timeout(Duration::from_secs(60)).build()?,
            url: format!("{}/chat/completions", url.trim_end_matches('/')),
            kunci: kunci.into(),
        })
    }

    async fn alir(&self, sistem: &str, isi: &str, mut tiap: impl FnMut(&str)) -> Result<()> {
        let r = self.http.post(&self.url).bearer_auth(&self.kunci)
            .json(&json!({"model": MODEL, "stream": true, "messages": [
                {"role": "system", "content": sistem}, {"role": "user", "content": isi}]}))
            .send().await.map_err(|e| e.without_url())?;
        if !r.status().is_success() {
            bail!("server AI menjawab {}", r.status());
        }
        let mut aliran = r.bytes_stream();
        let mut buf = Vec::new();
        let mut ada = false;
        while let Some(b) = aliran.next().await {
            buf.extend_from_slice(&b.map_err(|e| e.without_url())?);
            while let Some(i) = buf.iter().position(|c| *c == b'\n') {
                let baris: Vec<u8> = buf.drain(..=i).collect();
                if let Some(d) = potongan(&baris) {
                    ada = true;
                    tiap(&d);
                }
            }
        }
        if !ada {
            bail!("jawaban AI kosong");
        }
        Ok(())
    }
}

fn potongan(baris: &[u8]) -> Option<String> {
    let v: Value = serde_json::from_slice(baris.strip_prefix(b"data:")?).ok()?;
    let s = v["choices"][0]["delta"]["content"].as_str()?;
    (!s.is_empty()).then(|| s.to_string())
}

/// None = belum bisa dipastikan, tunggu potongan berikutnya.
fn dilewati(teks: &str) -> Option<bool> {
    let t = teks.trim_start();
    if t.starts_with(LEWATI) {
        Some(true)
    } else if LEWATI.starts_with(t) {
        None
    } else {
        Some(false)
    }
}

fn sistem(t: Tugas, bahasa: &str) -> String {
    let bhs = match bahasa {
        "en" => "Tulis dalam bahasa Inggris.",
        "id" => "Tulis dalam bahasa Indonesia.",
        _ => "Tulis dalam bahasa yang dipakai pewawancara.",
    };
    let tugas = match t {
        Tugas::Otomatis | Tugas::Bantu => "Kamu membantu kandidat interview kerja. Beri poin jawaban untuk pertanyaan terakhir pewawancara: \
            maksimal 4 poin, tiap poin satu kalimat pendek yang enak diucapkan, inti jawaban di poin pertama. \
            Awali tiap poin dengan \"- \", tanpa judul dan tanpa markdown lain. \
            Pakai hanya fakta dari profil; jangan mengarang pengalaman, angka, atau nama perusahaan. \
            Kalau faktanya tidak ada, tulis tempat kosong seperti [contoh proyekmu]. \
            Transkrip dibuat otomatis, jadi maklumi salah dengar.",
        Tugas::Tanya => "Kamu pewawancara kerja yang ramah tetapi teliti. Ajukan SATU pertanyaan berikutnya sesuai profil dan lowongan. \
            Kalau jawaban terakhir kandidat kurang jelas, tanyakan lanjutannya. Jangan mengulang pertanyaan. \
            Balas hanya kalimat pertanyaannya, maksimal 2 kalimat.",
        Tugas::Nilai => "Kamu pelatih interview. Nilai jawaban Kandidat di transkrip dengan jujur: \
            yang sudah baik, yang lemah beserta contoh kalimat perbaikannya, dan satu hal untuk dilatih berikutnya. \
            Maksimal 8 poin, awali tiap poin dengan \"- \", tanpa markdown lain. \
            Kalau belum ada jawaban Kandidat, katakan begitu saja.",
    };
    let lewat = if t == Tugas::Otomatis {
        " Kalau ucapan terakhir Pewawancara bukan pertanyaan atau permintaan yang perlu dijawab kandidat \
         (misalnya sapaan, basa-basi, atau kalimat yang belum selesai), balas hanya: LEWATI"
    } else {
        ""
    };
    format!("{tugas}{lewat} {bhs}")
}

pub fn jalankan(app: &Arc<App>, t: Tugas) {
    let app = app.clone();
    tokio::spawn(async move {
        app.kirim(json!({"t": "ai", "n": 1}));
        if let Err(e) = kerjakan(&app, t).await {
            app.galat(format!("AI gagal: {e:#}"));
        }
        app.kirim(json!({"t": "ai", "n": -1}));
    });
}

async fn kerjakan(app: &App, t: Tugas) -> Result<()> {
    let (sis, isi, judul) = {
        let d = app.data.lock().unwrap();
        let tanya = d.transkrip.iter().rev().find(|(p, _)| *p != "mic").map(|x| x.1.clone());
        if t == Tugas::Bantu && tanya.is_none() {
            bail!("belum ada pertanyaan. Nyalakan Suara speaker atau tekan Beri pertanyaan");
        }
        let awal = d.transkrip.len().saturating_sub(30);
        let dialog: String = d.transkrip[awal..].iter()
            .map(|(p, x)| format!("{}: {x}\n", if *p == "mic" { "Kandidat" } else { "Pewawancara" }))
            .collect();
        let profil = if d.profil.trim().is_empty() { "(belum diisi)" } else { &d.profil };
        let judul = if t == Tugas::Nilai { "Penilaian latihan".into() } else { tanya.unwrap_or_default() };
        (sistem(t, &d.bahasa), format!("PROFIL DAN LOWONGAN:\n{profil}\n\nTRANSKRIP:\n{dialog}"), judul)
    };
    if t == Tugas::Tanya {
        let mut q = String::new();
        app.ai.alir(&sis, &isi, |d| q.push_str(d)).await?;
        let q = q.trim().to_string();
        app.tambah("latihan", q.clone());
        app.kirim(json!({"t": "ucapkan", "teks": q}));
        return Ok(());
    }
    let id = app.nomor.fetch_add(1, Ordering::Relaxed);
    let (mut teks, mut tampil) = (String::new(), t != Tugas::Otomatis);
    if tampil {
        app.kirim(json!({"t": "jawab", "id": id, "judul": judul, "teks": ""}));
    }
    let mulai = std::time::Instant::now();
    let hasil = app.ai.alir(&sis, &isi, |d| {
        if teks.is_empty() {
            println!("[ai] mulai menjawab setelah {:.1} dtk", mulai.elapsed().as_secs_f32());
        }
        teks.push_str(d);
        tampil = tampil || dilewati(&teks) == Some(false);
        if tampil {
            app.kirim(json!({"t": "jawab", "id": id, "judul": judul, "teks": teks}));
        }
    }).await;
    if tampil {
        app.kirim(json!({"t": "selesai", "id": id}));
    }
    hasil
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lewati_dikenali_walau_terpotong() {
        assert_eq!(dilewati("LEW"), None);
        assert_eq!(dilewati(" LEWATI\n"), Some(true));
        assert_eq!(dilewati("- Saya"), Some(false));
    }

    #[test]
    fn baris_sse() {
        assert_eq!(potongan(b"data: {\"choices\":[{\"delta\":{\"content\":\"hai\"}}]}\n").as_deref(), Some("hai"));
        assert_eq!(potongan(b"data: [DONE]\n"), None);
        assert_eq!(potongan(b"data: {\"choices\":[]}\n"), None);
    }
}
