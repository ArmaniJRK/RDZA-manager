# RDZA v0.1.5 — prerelease

## Polski

### Zawartość
- COLA 0.3.0 — menedżer pakietów i aplikacji dla Rust.
- OdRdza — rozwój natywnego manifestu, planowania i wykonywania zadań budowania.
- Mlotek 0.1.0 — natywny bootstrap Rust, CLI i backend kompilacji.
- Binarki przygotowane dla Androida ARM64 (Android 30).

### Testy
- COLA: 139 testów zaliczonych.
- Mlotek bootstrap: 9 testów zaliczonych.

### Ograniczenia
- OdRdza nie ma jeszcze kompletnej obsługi zewnętrznych zależności, `--extern`, build scripts i proc macros.
- COLA nadal korzysta z Cargo podczas kompilacji.
- Mlotek nie obsługuje jeszcze kompletnego pakowania APK/AAB. Dołączony plik jest bootstrapem silnika.

To wydanie prerelease i nie należy traktować go jako stabilnego wydania produkcyjnego.

## English

### Contents
- COLA 0.3.0 — Rust package and application manager.
- OdRdza — ongoing implementation of the native manifest, build planning and execution.
- Mlotek 0.1.0 — native Rust bootstrap, CLI and compilation backend.
- Binaries built for Android ARM64 (Android 30).

### Tests
- COLA: 139 tests passed.
- Mlotek bootstrap: 9 tests passed.

### Limitations
- OdRdza does not yet provide complete external dependency resolution, `--extern` integration, build scripts or proc-macro support.
- COLA still uses Cargo for compilation.
- Mlotek does not yet provide complete APK/AAB packaging. The included file is the engine bootstrap.

This is a prerelease and should not be considered a stable production release.
