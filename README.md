# MotionStudio

Editor motion graphics Android (`com.motionstudio`): inti Rust + UI Jetpack Compose.

## Struktur
- `rust/crates/motion-core` - model proyek (tanpa dependensi)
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
