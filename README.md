# MotionStudio

Editor motion graphics Android (`com.motionstudio`): inti Rust + UI Jetpack Compose.

## Struktur
- `rust/crates/motion-core` - layer, keyframe, easing, evaluasi scene, undo/redo, JSON (feature `serde`)
- `rust/crates/motion-render` - renderer (wgpu menyusul di Tahap 3)
- `rust/crates/motion-export` - jadwal frame (encoder menyusul)
- `rust/crates/motion-ffi` - lapisan UniFFI 0.32
- `android/` - aplikasi Compose
- `docs/reference/` - mockup acuan

## Prasyarat
Rust 1.89+, JDK 17+, Android SDK `platforms;android-37.1`, NDK `28.2.13676358`,
`cargo install cargo-ndk --version "^4"`,
`rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`.

## Verifikasi Tahap 1
    cd rust && cargo fmt --all --check && cargo clippy --all-targets -- -D warnings && cargo test
    cd ../android && ./gradlew assembleDebug lintDebug
    cd .. && ./scripts/check-theme-isolation.sh

Workflow `.github/workflows/verify.yml` menjalankan semuanya di GitHub Actions dan
mengunggah APK debug.

`rust/Cargo.lock` belum ada; dibuat saat build pertama, lalu sebaiknya di-commit.

## Acuan desain per layar
| Gambar | Layar |
| --- | --- |
| projects-hub.jpg | Hub (kerangka dibuat di Tahap 1) |
| editor.jpg | Editor, timeline, toolbar layer |
| effects.jpg | Panel efek |
| graph-editor.jpg | Graph editor |
| export.jpg | Export sheet |

## Tahap 2: motion-core
- Koordinat: piksel kanvas, asal di kiri atas; sudut searah jarum jam; waktu dalam ms.
- `evaluate_scene(project, time_ms)` murni; dipakai bersama preview dan export.
- Parenting mewariskan transform (bukan opacity); group disusun tersendiri (precomp).
- Mask memotong layer yang menjadi induknya.
- Oscillate dan Swing dihitung di core; efek lain diteruskan ke renderer.
- Semua edit lewat `History::apply`; command yang gagal tidak mengubah proyek.
- Berkas proyek: `{"format_version": 1, "project": {...}}`.

## Tahap 3: motion-render
- `plan` (CPU) mengubah scene menjadi segitiga; `gpu` (wgpu, feature default) menggambarnya.
- Shape, transform dengan anchor point, opacity, group, mask, dan 10 blend mode.
  `Mask`/`Exclude` memotong semua yang ada di bawahnya, termasuk background.
- Efek: Oscillate dan Swing (di core), Gaussian Blur, Exposure/Gamma, Tiles, Glow (GPU).
  Efek lain, serta layer teks/gambar/video, belum digambar.
- Pencampuran warna di ruang sRGB. Warna kanvas hanya berasal dari proyek.
- Tes GPU (`tests/gpu.rs`) dijalankan CI dengan Vulkan software.

## Tahap 4: UI Material 3 Expressive
- Settings: tema System/Light/Dark, Dynamic Color, gerak expressive.
- Sheet New Project: rasio, resolusi, FPS, durasi, background.
- Editor: preview, transport, daftar layer, menu tambah bentuk, floating toolbar
  (split, trim, duplikat, hapus), undo/redo, simpan proyek sebagai JSON.
- Logika edit ada di `motion-core` (`editor.rs`), sesi dibagikan lewat `EditorSession`.
- Belum ada: timeline multi-track, graph editor, inspector, penyimpanan otomatis,
  buka file proyek, serta export video/GIF/PNG.

## Tahap 5: proyek tersimpan dan timeline
- Proyek disimpan otomatis setelah setiap edit (`filesDir/projects`, penulisan atomik),
  tampil di hub, bisa dihapus dan diimpor dari JSON. Demo tidak disimpan.
- Timeline multi-track dengan playhead di tengah: geser untuk scrub, pinch untuk zoom,
  ketuk untuk memilih klip, geser ujung klip terpilih untuk trim dan tengahnya untuk
  pindah. Kunci layer, urutan layer, dan penanda keyframe.
- Riwayat undo tidak disimpan.

## Tahap 6: manipulasi preview dan inspector
- Di preview: ketuk untuk memilih, geser untuk memindah, dua jari untuk skala dan putar.
- Inspector: posisi, skala, rotasi, opacity, skew, anchor (dengan keyframe), blend,
  warna, dan efek (Gaussian Blur, Exposure Gamma, Tiles, Glow, Oscillate, Swing).
- Satu gesture atau satu tarikan slider adalah satu langkah undo.
- Belum ada saat itu: graph editor dan zoom tampilan preview.

## Tahap 7: graph editor
- Di tab Move, tombol Graph muncul pada properti yang punya minimal dua keyframe.
- Kurva yang diedit adalah segmen antar keyframe tempat playhead berada.
- Geser dua handle Bezier, atau pilih preset (Linear, Step, Ease, Overshoot, Spring).
- Spring punya slider stiffness dan damping; kurva bisa disalin dan ditempel.
- Belum ada saat itu: export dan zoom tampilan preview.

## Tahap 8: export
- MP4 (H.264 lewat MediaCodec), GIF (encoder di motion-export), dan PNG sequence (ZIP).
- Resolusi 480p, 720p, atau 1080p menurut sisi terpendek; ada progres dan tombol batal.
- GIF dibatasi 25 fps. MP4 tidak punya alpha, jadi area transparan menjadi hitam.
- Export berjalan selama aplikasi hidup; belum memakai foreground service.
- Belum ada: audio dan zoom tampilan preview.

### Kecepatan export
- MP4: GPU menggambar langsung ke input encoder; kalau perangkat tidak mendukung,
  otomatis kembali ke jalur salin piksel. Pesan selesai menyebut durasinya.
- Untuk kecepatan penuh pakai APK release (`motionstudio-release-apk` di CI); masih
  ditandatangani dengan kunci debug, jadi hanya untuk pengujian.

