//! Latihan Interview: dengarkan suara speaker/mikrofon (hanya saat tombolnya menyala),
//! ubah jadi teks di laptop, lalu tampilkan poin jawaban dari AI di halaman lokal.
mod ai;
mod audio;

use anyhow::{Context, Result};
use axum::{
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use tokio::sync::broadcast;

const PORT: u16 = 7788;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sumber {
    Speaker,
    Mic,
}

impl Sumber {
    pub fn nama(self) -> &'static str {
        match self {
            Sumber::Speaker => "speaker",
            Sumber::Mic => "mic",
        }
    }
}

#[derive(Default)]
pub struct Data {
    /// (peran, teks); peran: "speaker", "mic", atau "latihan" (pertanyaan dari AI).
    pub transkrip: Vec<(&'static str, String)>,
    pub profil: String,
    pub bahasa: String,
}

pub struct App {
    pub data: Mutex<Data>,
    /// Tanda berhenti untuk tiap perekam yang sedang hidup: [speaker, mic].
    perekam: Mutex<[Option<Arc<AtomicBool>>; 2]>,
    /// Benar selama AI membacakan pertanyaan, supaya suaranya tidak ikut direkam.
    pub bisu: AtomicBool,
    pub kejadian: broadcast::Sender<String>,
    pub antrean: mpsc::Sender<(Sumber, Vec<f32>)>,
    pub ai: ai::Ai,
    pub nomor: AtomicU64,
    pub dir: PathBuf,
}

impl App {
    pub fn kirim(&self, v: Value) {
        let _ = self.kejadian.send(v.to_string()); // gagal hanya bila tidak ada halaman terbuka
    }

    pub fn galat(&self, pesan: impl std::fmt::Display) {
        eprintln!("{pesan}");
        self.kirim(json!({"t": "galat", "pesan": pesan.to_string()}));
    }

    pub fn tambah(&self, peran: &'static str, teks: String) {
        self.kirim(json!({"t": "ucapan", "peran": peran, "teks": teks}));
        self.data.lock().unwrap().transkrip.push((peran, teks));
    }

    fn atur_perekam(self: &Arc<Self>, s: Sumber, nyala: bool) {
        let mut p = self.perekam.lock().unwrap();
        let slot = &mut p[s as usize];
        if nyala == slot.is_some() {
            return;
        }
        if nyala {
            let henti = Arc::new(AtomicBool::new(false));
            *slot = Some(henti.clone());
            let app = self.clone();
            std::thread::spawn(move || {
                if let Err(e) = audio::rekam(&app, s, &henti) {
                    app.galat(format!("Perekam {} berhenti: {e:#}", s.nama()));
                }
                // Matikan tombol bila perekam berhenti sendiri, bukan bila sudah diganti yang baru.
                let mut p = app.perekam.lock().unwrap();
                if p[s as usize].as_ref().is_some_and(|x| Arc::ptr_eq(x, &henti)) {
                    p[s as usize] = None;
                    app.kirim(json!({"t": "sumber", "sumber": s.nama(), "nyala": false}));
                }
            });
        } else if let Some(h) = slot.take() {
            h.store(true, Ordering::SeqCst);
        }
        self.kirim(json!({"t": "sumber", "sumber": s.nama(), "nyala": nyala}));
    }

    fn keadaan(&self) -> Value {
        let p = self.perekam.lock().unwrap();
        let d = self.data.lock().unwrap();
        json!({"t": "awal", "speaker": p[0].is_some(), "mic": p[1].is_some(),
               "profil": d.profil, "bahasa": d.bahasa, "transkrip": d.transkrip})
    }

    fn perintah(self: &Arc<Self>, v: &Value) -> Result<()> {
        match v["t"].as_str().unwrap_or("") {
            "sumber" => {
                let s = match v["sumber"].as_str() {
                    Some("speaker") => Sumber::Speaker,
                    Some("mic") => Sumber::Mic,
                    _ => return Ok(()),
                };
                self.atur_perekam(s, v["nyala"].as_bool().unwrap_or(false));
            }
            "bisu" => self.bisu.store(v["nyala"].as_bool().unwrap_or(false), Ordering::SeqCst),
            "bahasa" => {
                if let Some(b @ ("id" | "en" | "auto")) = v["bahasa"].as_str() {
                    self.data.lock().unwrap().bahasa = b.into();
                }
            }
            "profil" => {
                let teks: String = v["teks"].as_str().unwrap_or("").chars().take(20_000).collect();
                std::fs::write(self.dir.join("profil.json"), json!({"profil": teks}).to_string())
                    .context("CV tidak tersimpan")?;
                self.data.lock().unwrap().profil = teks;
                self.kirim(json!({"t": "tersimpan"}));
            }
            "bantu" => ai::jalankan(self, ai::Tugas::Bantu),
            "tanya" => ai::jalankan(self, ai::Tugas::Tanya),
            "nilai" => ai::jalankan(self, ai::Tugas::Nilai),
            "hapus" => {
                self.data.lock().unwrap().transkrip.clear();
                self.kirim(json!({"t": "hapus"}));
            }
            _ => {}
        }
        Ok(())
    }
}

/// Situs lain di browser tidak boleh ikut membaca transkrip atau menyalakan mikrofon.
fn asal_sah(h: &HeaderMap) -> bool {
    h.get(header::ORIGIN).and_then(|o| o.to_str().ok()).is_some_and(|o| {
        o == format!("http://127.0.0.1:{PORT}") || o == format!("http://localhost:{PORT}")
    })
}

async fn ws(State(app): State<Arc<App>>, h: HeaderMap, up: WebSocketUpgrade) -> Response {
    if !asal_sah(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    up.on_upgrade(move |s| layani(app, s))
}

async fn layani(app: Arc<App>, sock: WebSocket) {
    let (mut keluar, mut masuk) = sock.split();
    let mut rx = app.kejadian.subscribe();
    if keluar.send(Message::Text(app.keadaan().to_string().into())).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            k = rx.recv() => match k {
                Ok(k) => if keluar.send(Message::Text(k.into())).await.is_err() { break },
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => break,
            },
            m = masuk.next() => match m {
                Some(Ok(Message::Text(t))) => {
                    if let Ok(v) = serde_json::from_str(&t) {
                        if let Err(e) = app.perintah(&v) { app.galat(format!("{e:#}")); }
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                _ => {}
            }
        }
    }
    app.bisu.store(false, Ordering::SeqCst);
    // Halaman terakhir ditutup: jangan terus merekam tanpa terlihat.
    drop(rx);
    if app.kejadian.receiver_count() == 0 {
        app.atur_perekam(Sumber::Speaker, false);
        app.atur_perekam(Sumber::Mic, false);
    }
}

fn folder() -> PathBuf {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from));
    exe.filter(|d| d.join("models").is_dir()).unwrap_or_else(|| PathBuf::from("."))
}

fn buka_halaman() {
    if std::env::args().any(|a| a == "--tanpa-browser") {
        return;
    }
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", &format!("http://127.0.0.1:{PORT}")])
        .spawn();
}

#[tokio::main]
async fn main() -> Result<()> {
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", PORT)).await {
        Ok(l) => l,
        Err(e) => {
            println!("Port {PORT} sudah dipakai ({e}). Mungkin aplikasinya sudah berjalan; membuka halamannya.");
            buka_halaman();
            return Ok(());
        }
    };
    let dir = folder();
    let profil = std::fs::read_to_string(dir.join("profil.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v["profil"].as_str().map(String::from))
        .unwrap_or_default();
    let (antrean, rx) = mpsc::channel();
    let app = Arc::new(App {
        data: Mutex::new(Data { profil, bahasa: "id".into(), ..Default::default() }),
        perekam: Mutex::new([None, None]),
        bisu: AtomicBool::new(false),
        kejadian: broadcast::channel(1024).0,
        antrean,
        ai: ai::Ai::dari_opencode()?,
        nomor: AtomicU64::new(1),
        dir,
    });
    println!("Memuat model suara...");
    let model = audio::muat_model(&app.dir)?;
    let (a, rt) = (app.clone(), tokio::runtime::Handle::current());
    std::thread::spawn(move || {
        let _rt = rt.enter();
        audio::transkripsi(&a, model, rx)
    });
    println!("Siap: http://127.0.0.1:{PORT}  (tutup jendela ini untuk berhenti)");
    buka_halaman();
    let r = Router::new()
        .route("/", get(|| async { Html(include_str!("index.html")) }))
        .route("/ws", get(ws))
        .with_state(app);
    axum::serve(listener, r).await?;
    Ok(())
}
