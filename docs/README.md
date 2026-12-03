# HumanForge Documentation Index

Dokumen perencanaan dan kontrak teknis untuk aplikasi desktop **HumanForge** (Low-Poly Stylized 3D Human Generator berbasis Rust + Bevy).

## Urutan Membaca untuk Eksekutor Kode (DeepSeek 4.1)

1. **[ARCHITECTURE.md](./ARCHITECTURE.md)** — Arsitektur workspace 7 crate, kontrak data `CharacterParams`, rig humanoid 26 tulang, kurva umur 2–85 tahun, sistem Hybrid Smooth Low-Poly, UV baking logo custom, dan pipeline export `.glb` / `.fbx` / `.blend`.
2. **[UI_DESIGN_SYSTEM.md](./UI_DESIGN_SYSTEM.md)** — Sistem desain "Dark Studio Pro", token tema bergaya CSS (`theme.json`), spesifikasi lengkap custom widgets (`hf_stepper` dengan tombol `▲`/`▼`, `hf_slider`, `hf_dropdown`, `hf_asset_card_grid`, `hf_color_swatch`, `hf_decal_canvas`), serta layout studio 4-area.
3. **[CONVENTIONS.md](./CONVENTIONS.md)** — Versi crate yang di-*pin* (`bevy 0.15`, `bevy_egui 0.33`, `egui 0.31`, `glam 0.29`), cheat sheet API Bevy 0.15, aturan anti-panic, dan syarat lulus automated test.
4. **[PHASE_PROMPTS.md](./PHASE_PROMPTS.md)** — Kumpulan prompt eksekusi siap pakai dari **Fase 0 hingga Fase 6** lengkap dengan *Verification Gate* di setiap fase.
