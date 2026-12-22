# Latihan UAS Requirements Engineering: SI-RME Puskesmas

Cara pakai: tutup jawabannya, jawab dengan suara, lalu cocokkan. Dahulukan bagian 1, 2, dan 4.

## 1. Pembukaan (sekitar satu menit)

> SRS kami sudah punya 34 kebutuhan fungsional, tetapi belum menjawab kejadian nyata seperti panggilan yang tidak terdengar atau stok obat yang kurang. Jadi kami memeriksa 29 kandidat kebutuhan dari regulasi terhadap SRS, ditambah enam pengalaman anggota kelompok sebagai pasien. Hasilnya 17 usulan fungsional, 3 usulan mutu, dan 1 kewajiban organisasi. Setiap usulan kami hubungkan ke tujuan, agen, use case, dan uji penerimaan. Batasannya, kami belum observasi lapangan atau mewawancarai tenaga kesehatan, jadi hasilnya masih usulan yang perlu divalidasi.

## 2. Angka yang harus hafal

| Hal | Angka |
|---|---|
| Kandidat yang diaudit | 29 = 16 KF + 9 KNF + 4 KP |
| Status audit | 14 tercakup, 7 sebagian, 6 belum, 2 luar lingkup |
| SRS v1.1 | 34 fungsional, 15 nonfungsional, 4 aturan bisnis, 3 TBD |
| Usulan baru | REQ-35 sampai 51 (17), NFR-16 sampai 18 (3), KP-05 (1) |
| Sumber tambahan | 6 pengalaman (P), 7 asumsi (A) |
| Use case baru | 8 (UC-18 sampai UC-25) |
| Target usulan | layar 2 detik, portal 10 detik, notifikasi KLB 1 menit, terbaca dari 5 meter |
| Lingkup | rawat jalan: poli umum, gigi, KIA |

## 3. Pertanyaan yang mungkin muncul

### Metode

**Kenapa hasil audit "tercakup" bukan berarti puskesmas sudah patuh?**
Yang diukur cakupan dokumen SRS. Kepatuhan fasilitas dan keberhasilan aplikasi harus dibuktikan terpisah.

**Dua kandidat apa yang di luar lingkup, dan kenapa?**
KF-09 telemedisin dan KNF-03 ketersediaan untuk gawat darurat. Rilis 1.0 hanya rawat jalan (A-1).

**Kenapa 6 pengalaman pribadi boleh jadi sumber?**
Untuk menemukan masalah, bukan untuk membuktikan seberapa sering terjadi. Karena itu tetap perlu validasi lapangan.

**Pola kalimat apa yang dipakai untuk kebutuhan?**
Pola EARS:
- "Ketika ..." dipicu kejadian: REQ-35
- "Selama ..." berlaku pada keadaan tertentu: REQ-36
- "Jika ... maka ..." untuk kondisi yang tidak diinginkan: REQ-38, REQ-46
- "Sistem harus ..." berlaku selalu: REQ-44

**Beda kebutuhan fungsional dan nonfungsional? Beri contoh.**
Fungsional adalah perilaku: REQ-35 menampilkan nomor dan poli. Nonfungsional adalah mutu atau batasannya: NFR-17 melarang nama, NIK, dan diagnosis tampil di layar.

**Kenapa KP-05 bukan REQ?**
Registrasi sistem ke Kementerian Kesehatan adalah kewajiban organisasi. Buktinya dokumen registrasi, bukan fungsi perangkat lunak.

### Model tujuan dan agen

**Apa itu GORE dan apa arti AND di sini?**
GORE menurunkan kebutuhan dari tujuan. AND berarti semua cabang harus terpenuhi: G0 butuh G1 sampai G5.

**Sebutkan G1 sampai G5.**
G1 pendaftaran dan giliran, G2 pemeriksaan, G3 obat, G4 pelaporan dan integrasi, G5 kerahasiaan dan audit.

**Apa itu hambatan? Beri contoh penanganannya.**
Keadaan yang bisa menggagalkan tujuan. O2 stok tidak cukup menghalangi G3.2. REQ-47 mencegahnya di ruang dokter, REQ-46 menanganinya bila baru ketahuan di farmasi.

**Beda tujuan dan tujuan lunak?**
Tujuan lunak tidak punya batas terpenuhi yang tegas, misalnya "waktu tunggu singkat" dan "keselamatan pasien".

**Cara membaca diagram i\*?**
Dari pihak yang membutuhkan, ke hal yang dibutuhkan, ke pihak yang menyediakan. Persegi = sumber daya atau informasi, segi enam = tugas, kotak membulat = tujuan, elips = tujuan lunak. Contoh: Apoteker bergantung pada Dokter untuk e-resep.

### Use case, aktivitas, dan kelas

**Beda include dan extend di diagram kalian?**
Include selalu dipanggil alur utama: UC-05 meng-include UC-21 tanda tangan. Extend hanya pada kondisi tertentu: UC-22 meng-extend proses resep saat stok kurang.

**Kenapa Pasien dan Kunjungan dipisah?**
Nomor rekam medis pasien tetap, sedangkan kunjungan dan antrean selalu baru. Riwayat lama jadi tidak tertimpa.

**Kenapa Resep ke ItemResep memakai komposisi?**
Item resep tidak punya arti tanpa resepnya. Satu resep berisi satu atau lebih item.

**Kapan stok berkurang?**
Saat apoteker mengonfirmasi penyerahan (REQ-16), bukan saat dokter menyimpan resep.

### Skenario

**Dua poli sama-sama memanggil A-07. Bagaimana pasien tahu?**
REQ-35 menampilkan nomor beserta nama poli, dan suara juga menyebut poli (NFR-16).

**Stok tiga, resep lima?**
Transaksi ditahan, stok tetap tiga, resep berstatus "Perlu Tinjauan Dokter". Penyerahan sebagian belum diputuskan (TBD-6).

**Apoteker klik dua kali. Stok 12, serah 5?**
Stok akhir 7. ID transaksi yang sama dikenali sebagai pengulangan. Mekanisme teknisnya belum ditentukan.

**Data terkirim ke SATUSEHAT, tetapi balasannya hilang?**
Statusnya belum pasti, jadi jangan langsung kirim ulang. Cari bukti penerimaan dulu. REQ-24 (ulang tiap 15 menit) untuk kegagalan yang sudah terkonfirmasi.

**Pasien tidak punya NIK?**
Tetap didaftarkan dengan penanda "identitas belum lengkap" (REQ-39). Penanda bertahan sampai NIK diisi.

**Pasien menolak persetujuan data?**
Penolakan untuk satu tujuan tidak otomatis membatalkan pendaftaran atau layanan. Yang dicegah adalah pembukaan data yang memang butuh persetujuan.

**Apakah notifikasi KLB berarti KLB sudah ditetapkan?**
Tidak. Itu tanda internal bahwa ada kasus yang perlu diperiksa. Penetapan tetap oleh instansi berwenang.

**Alergi sudah diperingatkan di dokter. Kenapa apoteker mengonfirmasi lagi?**
Dua titik yang berbeda. Penyerahan adalah kesempatan terakhir mencegah salah obat (P-3, REQ-48).

**Telusuri satu kebutuhan dari awal sampai akhir.**
P-4 resep bolak-balik → REQ-46 dan 47 → tujuan G3.1 dan G3.2 → agen Apoteker, Dokter, SI-RME → UC-22 → diuji skenario D1.

## 4. Titik lemah dokumen yang bisa diserang

Ini temuan dari membaca teks dan diagram. Kalau ditanya, akui lalu sebut perbaikannya.

1. **Siapa yang menandai pasien tidak hadir?** Ada tiga versi: dokter (UC-18 langkah 3a), petugas (teks bagian 9), dan SI-RME (Gambar 9.1).
   *Perbaikan:* pilih satu. UC-18 bilang sama dengan UC-05, jadi paling mudah menyamakan ke dokter.
2. **Kelas Persetujuan kurang lengkap.** REQ-40 meminta status dan tujuan, tetapi atributnya hanya jenis, waktu, dan petugas.
   *Perbaikan:* tambah atribut status dan tujuan.
3. **Persetujuan wajib atau bersyarat?** REQ-40 berbunyi "jika diperlukan", tetapi UC-20 memakai include dan kelasnya 1..*.
   *Perbaikan:* pakai extend dan 0..*, atau jelaskan bahwa keputusan selalu dicatat.
4. **Rujukan tidak ada di Gambar 9.2.** Teks di bawahnya menyebut dokter menentukan rujukan.
   *Perbaikan:* tambah keputusan "Perlu rujukan?" dan REQ-42.
5. **Lansia yang mendaftar online terlewat dari prioritas.** Di Gambar 9.1, jalur online langsung ke check-in dan melewati REQ-50.
   *Perbaikan:* tandai prioritas juga saat check-in.
6. **REQ-06 dan REQ-33 tidak punya agen** di tabel 7.2. REQ-33 sendiri muncul di Gambar 10.1.
   *Perbaikan:* lengkapi tabelnya.
7. **Agen REQ-19 sampai 21 berbeda.** Tabel 7.2 menulis SI-RME, Gambar 6.3 menulis Dokter.
   *Perbaikan:* dokter membuat rujukan, sistem mencetaknya; tulis pembagian itu.
8. **Batas waktu REQ-35 dan REQ-36 hanya ada di uji penerimaan,** bukan di kalimat kebutuhannya. REQ-43 menuliskannya langsung.
   *Perbaikan:* masukkan 2 dan 10 detik ke kalimat kebutuhan setelah divalidasi.
9. **Entri perawat wajib punya diagnosis?** Di diagram kelas, setiap EntriRekamMedis punya Diagnosis 1..*, padahal perawat juga membuat entri.
   *Perbaikan:* 0..*, dengan aturan diagnosis primer wajib untuk entri dokter.
10. **Akun portal tidak terhubung ke Pasien.** REQ-51 menonaktifkan akun pasien, tetapi kelas Pengguna tidak berelasi dengan Pasien.
    *Perbaikan:* tambah relasi Pasien 1 ke Pengguna 0..1.

## 5. Kalau tidak tahu jawabannya

> Bagian itu belum kami tentukan di dokumen. Yang perlu memutuskan adalah [pihaknya], dan cara kami memvalidasinya [caranya].

| Kode | Belum diputuskan | Yang memutuskan |
|---|---|---|
| TBD-4 | PIN atau sertifikat elektronik | Kepala Puskesmas, Dinas Kesehatan |
| TBD-5 | Daftar kode dan alur lapor KLB | Dinas Kesehatan |
| TBD-6 | Penyerahan obat sebagian | Apoteker penanggung jawab |
| V-3 | Resource FHIR yang wajib dikirim | Kelompok, dari dokumentasi SATUSEHAT |
